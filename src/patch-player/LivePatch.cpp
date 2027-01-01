#include "LivePatch.h"

#include "ScriptProblem.h"

#include <algorithm>
#include <cmath>

namespace patch_player
{
namespace
{
constexpr int statusMask = 0xf0;
constexpr int noteOffStatus = 0x80;
constexpr int noteOnStatus = 0x90;
constexpr int controllerStatus = 0xb0;
constexpr int pressureStatus = 0xd0;
constexpr int pitchBendStatus = 0xe0;
constexpr int allSoundOffController = 120;
constexpr int allNotesOffController = 123;
constexpr int midiEventBytes = 16; // at most, for a three-byte message in a MidiBuffer
constexpr float controllerMaximum = 127.0f;
constexpr float pitchBendCentre = 8192.0f;
constexpr float pitchBendMaximum = 16383.0f;
constexpr const char* mainOutputName = "master";
constexpr const char* leftOutputName = "left";
constexpr const char* rightOutputName = "right";
constexpr const char* sidechainInputName = "sidechain";

juce::String text (DandrumKernelStringView view)
{
    return juce::String::fromUTF8 (view.data, static_cast<int> (view.size));
}
} // namespace

float MidiState::valueOf (ControlSource source) const noexcept
{
    switch (source.kind)
    {
        case ControlSource::Kind::controller: return controllers[static_cast<std::size_t> (source.number)];
        case ControlSource::Kind::pitchBend: return pitchBend;
        case ControlSource::Kind::pressure: return pressure;
        case ControlSource::Kind::portDefault:
        case ControlSource::Kind::knob: break;
    }
    return unset;
}

ControlSource MidiState::apply (const juce::uint8* data, int size) noexcept
{
    const auto status = size > 0 ? data[0] & statusMask : 0;
    if (status == controllerStatus && size >= 3)
    {
        const auto number = data[1] & 0x7f;
        controllers[static_cast<std::size_t> (number)] = static_cast<float> (data[2] & 0x7f) / controllerMaximum;
        return ControlSource::controller (number);
    }
    if (status == pressureStatus && size >= 2)
    {
        pressure = static_cast<float> (data[1] & 0x7f) / controllerMaximum;
        return { ControlSource::Kind::pressure, 0 };
    }
    if (status == pitchBendStatus && size >= 3)
    {
        // The centre of the wheel, 8192 of 16383, is exactly half.
        const auto wheel = static_cast<float> ((data[1] & 0x7f) | ((data[2] & 0x7f) << 7));
        pitchBend = wheel <= pitchBendCentre
                        ? 0.5f * wheel / pitchBendCentre
                        : 0.5f + 0.5f * (wheel - pitchBendCentre) / (pitchBendMaximum - pitchBendCentre);
        return { ControlSource::Kind::pitchBend, 0 };
    }
    return {};
}

void ControlMotion::moveOn (float from, float to) noexcept
{
    rampFrames = rampDone = 0;
    glide.setCurrentAndTargetValue (from);
    glide.setTargetValue (to);
}

void ControlMotion::jumpTo (float value) noexcept { moveOn (value, value); }

void ControlMotion::glideTo (float value) noexcept
{
    endRamp();
    glide.setTargetValue (value);
}

void ControlMotion::endRamp() noexcept
{
    if (isRamping())
        moveOn (now(), line());
}

void ControlMotion::rampTo (float value, int frames) noexcept
{
    before = now();
    rampStart = isRamping() ? line() : glide.getTargetValue();
    offLine.setCurrentAndTargetValue (juce::exactlyEqual (before, rampStart) ? 0.0f : 1.0f);
    offLine.setTargetValue (0.0f);
    rampEnd = value;
    rampFrames = frames;
    rampDone = 0;
}

float ControlMotion::line() const noexcept
{
    const auto part = static_cast<double> (rampDone) / static_cast<double> (rampFrames);
    return static_cast<float> (rampStart + (static_cast<double> (rampEnd) - rampStart) * part);
}

float ControlMotion::now() const noexcept
{
    if (! isRamping())
        return glide.getCurrentValue();
    const auto onLine = line();
    return onLine + offLine.getCurrentValue() * (before - onLine);
}

float ControlMotion::next() noexcept
{
    if (! isRamping())
        return glide.getNextValue();
    const auto value = now();
    const auto rest = offLine.getNextValue();
    if (++rampDone == rampFrames)
        moveOn (rampEnd + rest * (before - rampEnd), rampEnd);
    return value;
}

LivePatch::LivePatch (Kernel instrument, int blockSizeToUse)
    : kernel (std::move (instrument)), blockSize (blockSizeToUse)
{
    controlEvents.reserve (controlEventCapacity);
    latency = static_cast<int> (dandrum_kernel_total_latency_samples (kernel.get()));
}

std::unique_ptr<LivePatch> LivePatch::create (const juce::String& yaml, const juce::File& baseDirectory,
                                              double sampleRate, int blockSize, juce::String& error)
{
    const std::unique_ptr<DandrumPatch, decltype (&dandrum_patch_destroy)> document (
        dandrum_patch_open (reinterpret_cast<const std::uint8_t*> (yaml.toRawUTF8()), yaml.getNumBytesAsUTF8(),
                            baseDirectory.getFullPathName().toRawUTF8()),
        &dandrum_patch_destroy);
    Kernel kernel (dandrum_patch_prepare (document.get(), static_cast<std::uint32_t> (std::lround (sampleRate)),
                                          static_cast<std::uint32_t> (juce::jmax (1, blockSize))),
                   &dandrum_kernel_destroy);
    if (kernel == nullptr)
    {
        error = text (dandrum_patch_error (document.get()));
        return nullptr;
    }

    std::unique_ptr<LivePatch> patch (new LivePatch (std::move (kernel), juce::jmax (1, blockSize)));
    patch->patchName = text (dandrum_patch_name (document.get()));
    const auto portCount = dandrum_patch_port_count (document.get());
    for (std::size_t index = 0; index < portCount; ++index)
    {
        DandrumPatchPort port {};
        if (dandrum_patch_port (document.get(), index, &port))
            patch->addPort (port, sampleRate);
    }
    if (patch->outputOrder.empty())
    {
        error = "This patch has no audio or control output under `ports`.";
        return nullptr;
    }
    patch->connectBuffers();
    patch->chooseDefaultAudioRoutes();
    error.clear();
    return patch;
}

bool LivePatch::addPort (const DandrumPatchPort& port, double sampleRate)
{
    if (port.signalType == dandrumSignalEvent)
        return false;

    const auto isInput = port.direction == dandrumDirectionInput;
    const auto isAudio = port.signalType == dandrumSignalAudio;
    const auto channels = static_cast<int> (port.channelCount);
    if (isInput && isAudio)
    {
        auto& input = audioInputs.emplace_back();
        input.name = text (port.name);
        input.buffer.setSize (channels, blockSize);
        inputOrder.push_back ({ true, audioInputs.size() - 1 });
    }
    else if (isInput)
    {
        auto& control = controlInputs.emplace_back();
        control.name = text (port.name);
        control.defaultValue = static_cast<float> (port.defaultValue);
        // A port may leave either end of its range open: then 0 to 1 is used,
        // widened to hold the default.
        auto& [minimum, maximum] = control.range;
        minimum = port.hasMin ? static_cast<float> (port.minValue) : juce::jmin (0.0f, control.defaultValue);
        maximum = port.hasMax ? static_cast<float> (port.maxValue) : juce::jmax (1.0f, control.defaultValue);
        if (maximum <= minimum)
            maximum = minimum + 1.0f;
        control.current = control.defaultValue;
        control.motion.prepare (sampleRate);
        control.samples.resize (static_cast<std::size_t> (blockSize));
        control.channels.assign (port.channelCount, control.samples.data());
        inputOrder.push_back ({ false, controlInputs.size() - 1 });
    }
    else if (isAudio)
    {
        auto& output = audioOutputs.emplace_back();
        output.name = text (port.name);
        output.buffer.setSize (channels, blockSize);
        outputOrder.push_back ({ true, audioOutputs.size() - 1 });
    }
    else
    {
        auto& output = controlOutputs.emplace_back();
        output.name = text (port.name);
        output.buffer.setSize (channels, blockSize);
        outputOrder.push_back ({ false, controlOutputs.size() - 1 });
    }
    return true;
}

void LivePatch::connectBuffers()
{
    const auto capacity = static_cast<std::size_t> (blockSize);
    for (const auto& port : inputOrder)
    {
        const auto busIndex = inputViews.size();
        if (port.isAudio)
        {
            const auto& buffer = audioInputs[port.index].buffer;
            inputViews.push_back ({ nullptr, buffer.getArrayOfReadPointers(),
                                    static_cast<std::size_t> (buffer.getNumChannels()), capacity, busIndex });
        }
        else
        {
            const auto& channels = controlInputs[port.index].channels;
            inputViews.push_back ({ nullptr, channels.data(), channels.size(), capacity, busIndex });
        }
    }
    for (const auto& port : outputOrder)
    {
        auto& buffer = port.isAudio ? audioOutputs[port.index].buffer : controlOutputs[port.index].buffer;
        outputViews.push_back ({ nullptr, buffer.getArrayOfWritePointers(),
                                 static_cast<std::size_t> (buffer.getNumChannels()), capacity, outputViews.size() });
    }
}

void LivePatch::chooseDefaultAudioRoutes()
{
    auto trackTaken = false;
    for (auto& input : audioInputs)
    {
        const auto isSidechain = trackTaken || input.name.equalsIgnoreCase (sidechainInputName);
        input.source = static_cast<int> (isSidechain ? AudioSource::sidechain : AudioSource::track);
        trackTaken = trackTaken || ! isSidechain;
    }

    const auto hasMain = std::any_of (audioOutputs.begin(), audioOutputs.end(),
                                      [] (const auto& output) { return output.name == mainOutputName; });
    auto mainTaken = false;
    auto nextAux = static_cast<int> (AudioTarget::firstAux);
    for (auto& output : audioOutputs)
    {
        const auto isMono = output.buffer.getNumChannels() == 1;
        auto target = AudioTarget::none;
        if (! hasMain && isMono && output.name.equalsIgnoreCase (leftOutputName))
            target = AudioTarget::mainLeft;
        else if (! hasMain && isMono && output.name.equalsIgnoreCase (rightOutputName))
            target = AudioTarget::mainRight;
        else if (hasMain ? output.name == mainOutputName : ! mainTaken)
            target = AudioTarget::main;
        else if (nextAux < static_cast<int> (AudioTarget::count))
            target = static_cast<AudioTarget> (nextAux++);
        mainTaken = mainTaken || (target != AudioTarget::none && target < AudioTarget::firstAux);
        output.target = static_cast<int> (target);
    }
}

const LivePatch::ControlInput* LivePatch::findControl (const juce::String& controlName) const noexcept
{
    const auto found = std::find_if (controlInputs.begin(), controlInputs.end(),
                                     [&] (const auto& control) { return control.name == controlName; });
    return found == controlInputs.end() ? nullptr : &*found;
}

bool LivePatch::setControlAt (const juce::String& controlName, float value, int frame, int rampFrames) noexcept
{
    const auto* control = findControl (controlName);
    return control != nullptr && control->range.contains (value) && rampFrames >= 0
           && addControlEvent ({ ControlEvent::Kind::change, control, value, frame, rampFrames });
}

bool LivePatch::endRampAt (const juce::String& controlName, int frame) noexcept
{
    const auto* control = findControl (controlName);
    return control != nullptr && addControlEvent ({ ControlEvent::Kind::rampEnd, control, 0.0f, frame, 0 });
}

bool LivePatch::addControlEvent (const ControlEvent& added) noexcept
{
    if (added.frame < 0 || controlEvents.size() == static_cast<std::size_t> (controlEventCapacity))
        return false;
    const auto later = std::upper_bound (controlEvents.begin(), controlEvents.end(), added.frame,
                                         [] (int wanted, const auto& event) { return wanted < event.frame; });
    controlEvents.insert (later, added);
    return true;
}

void LivePatch::forgetControlEventsBefore (int frame) noexcept
{
    const auto isOver = [frame] (const auto& event) { return event.frame < frame; };
    controlEvents.erase (controlEvents.begin(),
                         std::partition_point (controlEvents.begin(), controlEvents.end(), isOver));
    for (auto& event : controlEvents)
        event.frame -= frame;
}

void LivePatch::reset() noexcept
{
    dandrum_kernel_reset (kernel.get());
    heldNotes.fill (false);
}

juce::String LivePatch::takeScriptProblem() const
{
    return scriptProblem ([this] (char* text, std::size_t size) { return dandrum_kernel_take_script_problem (kernel.get(), text, size); });
}

void LivePatch::render (HostAudio& host, int frames, const juce::MidiBuffer& midiIn, juce::MidiBuffer& midiOut,
                        const KnobValues& knobs, MidiState& midiState) noexcept
{
    for (int start = 0; start < frames; start += blockSize)
        renderChunk (host, start, juce::jmin (blockSize, frames - start), midiIn, midiOut, knobs, midiState);
    forgetControlEventsBefore (frames);
}

void LivePatch::renderChunk (HostAudio& host, int start, int frames, const juce::MidiBuffer& midiIn,
                             juce::MidiBuffer& midiOut, const KnobValues& knobs, MidiState& midiState) noexcept
{
    for (auto& input : audioInputs)
        readInput (input, host, start, frames);
    for (auto& control : controlInputs)
        fillControl (control, start, frames, midiIn, knobs, midiState);
    started = true;

    for (const auto metadata : midiIn)
    {
        const auto offset = metadata.samplePosition - start;
        if (offset < 0 || offset >= frames)
            continue;
        midiState.apply (metadata.data, metadata.numBytes);
        sendNotes (metadata.data, metadata.numBytes, static_cast<std::size_t> (offset));
    }

    for (auto& output : host.outputs)
        output.clear (start, frames);

    const auto wanted = static_cast<std::size_t> (frames);
    if (dandrum_kernel_render (kernel.get(), inputViews.data(), inputViews.size(), outputViews.data(),
                               outputViews.size(), wanted)
        != wanted)
        return;

    for (const auto& output : audioOutputs)
        addOutput (output, host, start, frames);
    for (auto& output : controlOutputs)
    {
        for (int end = juce::jmin (controllerInterval, frames);; end = juce::jmin (end + controllerInterval, frames))
        {
            sendController (output, output.buffer.getSample (0, end - 1), start + end - 1, midiOut);
            if (end == frames)
                break;
        }
        output.current.store (output.buffer.getSample (0, frames - 1), std::memory_order_relaxed);
    }
}

void LivePatch::sendNotes (const juce::uint8* data, int size, std::size_t offset) noexcept
{
    if (size < 3)
        return;
    const auto status = data[0] & statusMask;
    const auto number = static_cast<juce::uint8> (data[1] & 0x7f);
    const auto value = static_cast<juce::uint8> (data[2] & 0x7f);
    if (status == noteOnStatus && value > 0)
    {
        heldNotes[number] = dandrum_kernel_note_on_at (kernel.get(), number, value, offset) || heldNotes[number];
    }
    else if (status == noteOffStatus || status == noteOnStatus)
    {
        if (dandrum_kernel_note_off_at (kernel.get(), number, offset))
            heldNotes[number] = false;
    }
    else if (status == controllerStatus && number == allSoundOffController)
    {
        reset();
    }
    else if (status == controllerStatus && number == allNotesOffController)
    {
        for (std::size_t note = 0; note < heldNotes.size(); ++note)
            if (heldNotes[note]
                && dandrum_kernel_note_off_at (kernel.get(), static_cast<juce::uint8> (note), offset))
                heldNotes[note] = false;
    }
}

void LivePatch::fillControl (ControlInput& control, int start, int frames, const juce::MidiBuffer& midiIn,
                             const KnobValues& knobs, const MidiState& midiState) noexcept
{
    const auto source = ControlSource::fromCode (control.source.load (std::memory_order_relaxed));
    const auto valueFor = [&] (float normalised)
    {
        return normalised < 0.0f ? control.defaultValue : control.range.fromNormalised (normalised);
    };
    const auto initial = valueFor (source.kind == ControlSource::Kind::knob
                                       ? knobs[static_cast<std::size_t> (source.number)]
                                       : midiState.valueOf (source));
    // A patch starts at its settings instead of gliding to them.
    if (! started)
        control.motion.jumpTo (initial);
    // A source that rests leaves the control where a change put it.
    else if (! juce::exactlyEqual (initial, control.sourceValue))
        control.motion.glideTo (initial);
    control.sourceValue = initial;

    auto position = 0;
    const auto fillTo = [&] (int end)
    {
        for (; position < end; ++position)
            control.samples[static_cast<std::size_t> (position)] = control.motion.next();
    };
    auto event = std::partition_point (controlEvents.begin(), controlEvents.end(),
                                       [start] (const auto& candidate) { return candidate.frame < start; });
    const auto applyEventsBefore = [&] (int end)
    {
        for (; event != controlEvents.end() && event->frame - start < end; ++event)
        {
            if (event->control != &control)
                continue;
            fillTo (event->frame - start);
            if (event->kind == ControlEvent::Kind::rampEnd)
                control.motion.endRamp();
            else if (event->rampFrames > 0)
                control.motion.rampTo (event->value, event->rampFrames);
            else
                control.motion.glideTo (event->value);
        }
    };
    if (source.kind != ControlSource::Kind::knob && source.kind != ControlSource::Kind::portDefault)
    {
        MidiState local;
        for (const auto metadata : midiIn)
        {
            const auto offset = metadata.samplePosition - start;
            if (offset < 0 || offset >= frames || local.apply (metadata.data, metadata.numBytes) != source)
                continue;
            applyEventsBefore (offset);
            fillTo (offset);
            control.sourceValue = valueFor (local.valueOf (source));
            control.motion.glideTo (control.sourceValue);
        }
    }
    applyEventsBefore (frames);
    fillTo (frames);
    control.current.store (control.samples[static_cast<std::size_t> (frames - 1)], std::memory_order_relaxed);
}

void LivePatch::readInput (AudioInput& input, const HostAudio& host, int start, int frames) noexcept
{
    const auto& source = host.inputs[static_cast<std::size_t> (input.source.load (std::memory_order_relaxed))];
    const auto sourceChannels = source.getNumChannels();
    auto& buffer = input.buffer;
    buffer.clear (0, frames);
    if (sourceChannels == 0)
        return;
    if (buffer.getNumChannels() == 1)
    {
        const auto gain = 1.0f / static_cast<float> (sourceChannels);
        for (int channel = 0; channel < sourceChannels; ++channel)
            buffer.addFrom (0, 0, source, channel, start, frames, gain);
        return;
    }
    // A mono host channel feeds both sides of a stereo input.
    for (int channel = 0; channel < juce::jmin (2, buffer.getNumChannels()); ++channel)
        buffer.copyFrom (channel, 0, source, juce::jmin (channel, sourceChannels - 1), start, frames);
}

void LivePatch::addOutput (const AudioOutput& output, HostAudio& host, int start, int frames) noexcept
{
    const auto target = static_cast<AudioTarget> (output.target.load (std::memory_order_relaxed));
    if (target == AudioTarget::none)
        return;
    const auto bus = target < AudioTarget::firstAux
                         ? 0
                         : static_cast<int> (target) - static_cast<int> (AudioTarget::firstAux) + 1;
    auto& destination = host.outputs[static_cast<std::size_t> (bus)];
    const auto hostChannels = destination.getNumChannels();
    const auto channels = output.buffer.getNumChannels();
    if (hostChannels == 0)
        return;
    if (target == AudioTarget::mainLeft || target == AudioTarget::mainRight)
    {
        const auto side = target == AudioTarget::mainLeft ? 0 : 1;
        const auto gain = hostChannels == 1 ? 0.5f : 1.0f;
        destination.addFrom (juce::jmin (side, hostChannels - 1), start, output.buffer, 0, 0, frames, gain);
    }
    else if (channels == 1)
    {
        for (int channel = 0; channel < hostChannels; ++channel)
            destination.addFrom (channel, start, output.buffer, 0, 0, frames);
    }
    else if (hostChannels == 1)
    {
        for (int channel = 0; channel < 2; ++channel)
            destination.addFrom (0, start, output.buffer, channel, 0, frames, 0.5f);
    }
    else
    {
        for (int channel = 0; channel < juce::jmin (channels, hostChannels); ++channel)
            destination.addFrom (channel, start, output.buffer, channel, 0, frames);
    }
}

void LivePatch::sendController (ControlOutput& output, float value, int frame, juce::MidiBuffer& midiOut) noexcept
{
    const auto controller = output.controller.load (std::memory_order_relaxed);
    if (controller == noController)
    {
        output.lastSent = -1;
        return;
    }
    const auto scaled = juce::roundToInt (juce::jlimit (0.0f, 1.0f, value) * controllerMaximum);
    if (scaled == output.lastSent || midiOut.data.size() + midiEventBytes > midiOutBytes)
        return;
    output.lastSent = scaled;
    const juce::uint8 message[] { controllerStatus, static_cast<juce::uint8> (controller),
                                  static_cast<juce::uint8> (scaled) };
    midiOut.addEvent (message, 3, frame);
}
} // namespace patch_player
