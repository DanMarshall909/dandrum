#include "PatchPlayerProcessor.h"

#include <limits>
#include <set>

#include "PatchPlayerStarters.h"

namespace patch_player
{
namespace
{
constexpr int parameterVersion = 1;
constexpr int stateVersion = 1;

const juce::Identifier stateTag { "DandrumPatchPlayer" };
const juce::Identifier versionKey { "version" };
const juce::Identifier fileKey { "file" };
const juce::Identifier yamlKey { "yaml" };
const juce::Identifier autoReloadKey { "autoReload" };
const juce::Identifier nameKey { "name" };
const juce::Identifier valueKey { "value" };
const juce::Identifier knobTag { "Knob" };
const juce::Identifier controlInputTag { "ControlInput" };
const juce::Identifier controlOutputTag { "ControlOutput" };
const juce::Identifier audioInputTag { "AudioInput" };
const juce::Identifier audioOutputTag { "AudioOutput" };

juce::String starterYaml (PatchPlayerProcessor::Kind kind)
{
    return kind == PatchPlayerProcessor::Kind::instrument
               ? juce::String::fromUTF8 (PatchPlayerStarters::startersynth_yaml,
                                         PatchPlayerStarters::startersynth_yamlSize)
               : juce::String::fromUTF8 (PatchPlayerStarters::startereffect_yaml,
                                         PatchPlayerStarters::startereffect_yamlSize);
}

int savedOr (const std::map<juce::String, int>& saved, const juce::String& name, int fallback)
{
    const auto found = saved.find (name);
    return found == saved.end() ? fallback : found->second;
}
} // namespace

KnobParameter::KnobParameter (int index)
    : AudioParameterFloat (juce::ParameterID { idFor (index), parameterVersion },
                           "Knob " + juce::String (index + 1), juce::NormalisableRange<float> (0.0f, 1.0f), 0.0f),
      number (index + 1)
{
    describeAsUnused();
}

juce::String KnobParameter::idFor (int index)
{
    return "knob" + juce::String (index + 1).paddedLeft ('0', 2);
}

void KnobParameter::describeAs (const juce::String& portName, ControlRange portRange, float defaultValue)
{
    const juce::ScopedLock scopedLock (labelLock);
    label = portName;
    portValues = portRange;
    portDefault = portRange.toNormalised (defaultValue);
}

void KnobParameter::describeAsUnused()
{
    describeAs ("Knob " + juce::String (number) + " (unused)", {}, 0.0f);
}

float KnobParameter::getDefaultValue() const
{
    const juce::ScopedLock scopedLock (labelLock);
    return portDefault;
}

juce::String KnobParameter::getName (int maximumLength) const
{
    const juce::ScopedLock scopedLock (labelLock);
    return label.substring (0, maximumLength);
}

juce::String KnobParameter::getText (float normalised, int maximumLength) const
{
    const juce::ScopedLock scopedLock (labelLock);
    const auto text = portValues.format (portValues.fromNormalised (normalised));
    return maximumLength > 0 ? text.substring (0, maximumLength) : text;
}

float KnobParameter::getValueForText (const juce::String& text) const
{
    const juce::ScopedLock scopedLock (labelLock);
    return portValues.toNormalised (text.getFloatValue());
}

juce::AudioProcessor::BusesProperties PatchPlayerProcessor::hostBuses()
{
    auto buses = BusesProperties()
                     .withInput ("Input", juce::AudioChannelSet::stereo(), true)
                     .withInput ("Sidechain", juce::AudioChannelSet::stereo(), false)
                     .withOutput ("Output", juce::AudioChannelSet::stereo(), true);
    for (int aux = 1; aux <= auxOutputCount; ++aux)
        buses = buses.withOutput ("Aux " + juce::String (aux), juce::AudioChannelSet::stereo(), false);
    return buses;
}

PatchPlayerProcessor::PatchPlayerProcessor (Kind kindToUse, std::optional<Product> productToPlay)
    : AudioProcessor (hostBuses()), pluginKind (kindToUse), product (std::move (productToPlay))
{
    for (int index = 0; index < knobCount; ++index)
    {
        auto parameter = std::make_unique<KnobParameter> (index);
        knobs.push_back (parameter.get());
        addParameter (parameter.release());
    }
    midiOut.ensureSize (LivePatch::midiOutBytes);
    screenMidi.ensureSize (screenMidiBytes);
    for (auto& watcher : watchers)
        watcher.onReload ([this] (const juce::File& file) { openFile (file); });
    replacePatch (product.has_value() ? product->patchYaml : starterYaml (pluginKind), {}, {});
}

PatchPlayerProcessor::~PatchPlayerProcessor()
{
    for (auto& watcher : watchers)
        watcher.stopWatching();
}

bool PatchPlayerProcessor::openFile (const juce::File& file)
{
    if (isProduct())
        return false;
    juce::MemoryBlock contents;
    LoadedSettings settings;
    {
        const std::scoped_lock lock (mutex);
        // A different patch starts afresh; a new version of this one keeps its
        // bindings, and the file of an unloaded project gets the saved ones.
        if (unloaded.has_value() && unloaded->file == file)
            settings = unloaded->settings;
        else if (file == patchFile)
            settings.bindings = currentBindings();
    }
    // Follow the file before reading it, so that no change is missed.
    auto& follower = file == playingWatcher().watchedFile() ? playingWatcher() : requestedWatcher();
    follower.watchFile (file);
    if (! file.existsAsFile() || ! file.loadFileAsData (contents))
    {
        const std::scoped_lock lock (mutex);
        setError ("Cannot read " + file.getFullPathName());
        return false;
    }
    if (! replacePatch (contents.toString(), file, settings))
    {
        const std::scoped_lock lock (mutex);
        if (file != patchFile)
            setError (file.getFileName() + ": " + lastError);
        return false;
    }
    follow (file);
    return true;
}

void PatchPlayerProcessor::follow (const juce::File& file)
{
    if (requestedWatcher().watchedFile() == file)
        playingIndex = 1 - playingIndex.load();
    requestedWatcher().stopWatching();
}

bool PatchPlayerProcessor::reload()
{
    juce::MemoryBlock projectState;
    juce::File current;
    {
        const std::scoped_lock lock (mutex);
        if (unloaded.has_value())
            projectState = unloaded->data;
        current = patchFile;
    }
    if (! projectState.isEmpty())
    {
        setStateInformation (projectState.getData(), static_cast<int> (projectState.getSize()));
        const std::scoped_lock lock (mutex);
        return ! unloaded.has_value();
    }
    const auto failed = requestedWatcher().watchedFile();
    if (failed == juce::File())
        return current != juce::File() && openFile (current);
    if (openFile (failed))
        return true;
    const auto error = errorText();
    if (current != juce::File() && openFile (current))
    {
        requestedWatcher().watchFile (failed);
        const std::scoped_lock lock (mutex);
        setError (error);
    }
    return false;
}

void PatchPlayerProcessor::setAutoReload (bool shouldReload)
{
    for (auto& watcher : watchers)
        watcher.setEnabled (shouldReload);
}

bool PatchPlayerProcessor::isAutoReload() const
{
    return watchers.front().isEnabled();
}

bool PatchPlayerProcessor::saveCopyAndOpen (const juce::File& file)
{
    if (isProduct())
        return false;
    juce::String yaml;
    LoadedSettings settings;
    {
        const std::scoped_lock lock (mutex);
        if (! file.replaceWithText (patchYaml, false, false, "\n"))
        {
            setError ("Cannot write " + file.getFullPathName());
            return false;
        }
        yaml = patchYaml;
        settings.bindings = currentBindings();
    }
    auto& follower = file == playingWatcher().watchedFile() ? playingWatcher() : requestedWatcher();
    follower.watchFile (file);
    if (! replacePatch (yaml, file, settings))
        return false;
    follow (file);
    return true;
}

PatchPlayerProcessor::Bindings PatchPlayerProcessor::currentBindings() const
{
    Bindings bindings;
    if (patch == nullptr)
        return bindings;
    for (const auto& port : patch->controlInputs)
        bindings.controlInputs[port.name] = port.source.load();
    for (const auto& port : patch->controlOutputs)
        bindings.controlOutputs[port.name] = port.controller.load();
    for (const auto& port : patch->audioInputs)
        bindings.audioInputs[port.name] = port.source.load();
    for (const auto& port : patch->audioOutputs)
        bindings.audioOutputs[port.name] = port.target.load();
    return bindings;
}

std::vector<PatchPlayerProcessor::KnobValue> PatchPlayerProcessor::applyBindings (LivePatch& next,
                                                                                    const Bindings& saved) const
{
    std::set<int> usedKnobs;
    for (const auto& port : next.controlInputs)
        if (const auto found = saved.controlInputs.find (port.name); found != saved.controlInputs.end())
            if (const auto source = ControlSource::fromCode (found->second); source.kind == ControlSource::Kind::knob)
                usedKnobs.insert (source.number);

    std::vector<KnobValue> newKnobs;
    auto nextKnob = 0;
    for (auto& port : next.controlInputs)
    {
        if (const auto found = saved.controlInputs.find (port.name); found != saved.controlInputs.end())
        {
            port.source = ControlSource::fromCode (found->second).toCode();
            continue;
        }
        while (nextKnob < knobCount && usedKnobs.contains (nextKnob))
            ++nextKnob;
        if (nextKnob == knobCount)
            continue; // it stays at its default until it is bound
        port.source = ControlSource::knob (nextKnob).toCode();
        newKnobs.push_back ({ nextKnob, port.range.toNormalised (port.defaultValue) });
        ++nextKnob;
    }
    for (auto& port : next.controlOutputs)
        port.controller = juce::jlimit (noController, controllerCount - 1,
                                        savedOr (saved.controlOutputs, port.name, port.controller.load()));
    for (auto& port : next.audioInputs)
        port.source = juce::jlimit (0, static_cast<int> (AudioSource::count) - 1,
                                    savedOr (saved.audioInputs, port.name, port.source.load()));
    for (auto& port : next.audioOutputs)
        port.target = juce::jlimit (0, static_cast<int> (AudioTarget::count) - 1,
                                    savedOr (saved.audioOutputs, port.name, port.target.load()));
    return newKnobs;
}

std::optional<std::vector<PatchPlayerProcessor::KnobValue>> PatchPlayerProcessor::exchangePatch (
    const juce::String& yaml, const juce::File& file, const LoadedSettings& settings)
{
    const std::scoped_lock lock (mutex);
    const auto directory = file == juce::File() ? juce::File::getSpecialLocation (juce::File::tempDirectory)
                                                : file.getParentDirectory();
    juce::String error;
    auto next = LivePatch::create (yaml, directory, preparedRate, preparedBlock, error);
    if (next == nullptr)
    {
        setError (error);
        return std::nullopt;
    }
    auto knobValues = applyBindings (*next, settings.bindings);
    knobValues.insert (knobValues.begin(), settings.knobs.begin(), settings.knobs.end());
    {
        const juce::SpinLock::ScopedLockType swapLock (patchLock);
        // With the patch, so that neither patch is heard at the other's settings.
        for (const auto& value : knobValues)
            static_cast<juce::AudioProcessorParameter&> (knob (value.knob)).setValue (value.value);
        patch.swap (next);
    }
    // `next` now holds the old patch and is freed here, off the audio callback.
    patchYaml = yaml;
    patchFile = file;
    lastError.clear();
    describeKnobs();
    ++version;
    return knobValues;
}

bool PatchPlayerProcessor::replacePatch (const juce::String& yaml, const juce::File& file, const LoadedSettings& settings)
{
    const auto knobValues = exchangePatch (yaml, file, settings);
    if (! knobValues.has_value())
        return false;
    {
        const std::scoped_lock lock (mutex);
        unloaded.reset();
    }
    for (const auto& value : *knobValues)
        knob (value.knob).setValueNotifyingHost (value.value);
    announceChange();
    return true;
}

void PatchPlayerProcessor::setError (const juce::String& message)
{
    lastError = message;
    ++version;
}

void PatchPlayerProcessor::describeKnobs()
{
    for (auto* parameter : knobs)
        parameter->describeAsUnused();
    // The first port on a knob names it.
    for (auto port = patch->controlInputs.rbegin(); port != patch->controlInputs.rend(); ++port)
    {
        const auto source = ControlSource::fromCode (port->source.load());
        if (source.kind == ControlSource::Kind::knob)
            knob (source.number).describeAs (port->name, port->range, port->defaultValue);
    }
}

void PatchPlayerProcessor::announceChange()
{
    ++version;
    int latency = 0;
    {
        const std::scoped_lock lock (mutex);
        latency = patch == nullptr ? 0 : patch->latencySamples();
    }
    setLatencySamples (latency);
    updateHostDisplay (ChangeDetails().withParameterInfoChanged (true).withNonParameterStateChanged (true));
}

PatchPlayerProcessor::Surface PatchPlayerProcessor::surface() const
{
    const std::scoped_lock lock (mutex);
    Surface result;
    result.file = patchFile;
    if (patch == nullptr)
        return result;
    result.patchName = patch->name();
    for (const auto& port : patch->controlInputs)
        result.controlInputs.push_back (
            { port.name, port.range, ControlSource::fromCode (port.source.load()) });
    for (const auto& port : patch->controlOutputs)
        result.controlOutputs.push_back ({ port.name, port.controller.load() });
    for (const auto& port : patch->audioInputs)
        result.audioInputs.push_back ({ port.name, static_cast<AudioSource> (port.source.load()) });
    for (const auto& port : patch->audioOutputs)
        result.audioOutputs.push_back ({ port.name, static_cast<AudioTarget> (port.target.load()) });
    return result;
}

juce::String PatchPlayerProcessor::errorText() const
{
    const std::scoped_lock lock (mutex);
    return lastError;
}

juce::String PatchPlayerProcessor::takeScriptProblem() const
{
    const std::scoped_lock lock (mutex);
    return patch == nullptr ? juce::String() : patch->takeScriptProblem();
}

template <typename Ports, typename Field>
void PatchPlayerProcessor::setBinding (Ports LivePatch::* ports, const juce::String& name, Field field, int value)
{
    {
        const std::scoped_lock lock (mutex);
        if (patch == nullptr)
            return;
        for (auto& port : (*patch).*ports)
            if (port.name == name)
                port.*field = value;
        describeKnobs();
    }
    announceChange();
}

void PatchPlayerProcessor::bindControlInput (const juce::String& port, ControlSource source)
{
    setBinding (&LivePatch::controlInputs, port, &LivePatch::ControlInput::source, source.toCode());
}

void PatchPlayerProcessor::bindControlOutput (const juce::String& port, int controller)
{
    setBinding (&LivePatch::controlOutputs, port, &LivePatch::ControlOutput::controller, controller);
}

void PatchPlayerProcessor::bindAudioInput (const juce::String& port, AudioSource source)
{
    setBinding (&LivePatch::audioInputs, port, &LivePatch::AudioInput::source, static_cast<int> (source));
}

void PatchPlayerProcessor::bindAudioOutput (const juce::String& port, AudioTarget target)
{
    setBinding (&LivePatch::audioOutputs, port, &LivePatch::AudioOutput::target, static_cast<int> (target));
}

float PatchPlayerProcessor::controlInputValue (std::size_t index) const
{
    const std::scoped_lock lock (mutex);
    return patch != nullptr && index < patch->controlInputs.size() ? patch->controlInputs[index].current.load() : 0.0f;
}

float PatchPlayerProcessor::controlOutputValue (std::size_t index) const
{
    const std::scoped_lock lock (mutex);
    return patch != nullptr && index < patch->controlOutputs.size() ? patch->controlOutputs[index].current.load()
                                                                    : 0.0f;
}

PatchPlayerProcessor::ControllerEvent PatchPlayerProcessor::lastController() const noexcept
{
    const auto packed = controllerEvent.load();
    return { packed >> 8, static_cast<int> (packed & 0xff) };
}

void PatchPlayerProcessor::prepareToPlay (double sampleRate, int samplesPerBlock)
{
    juce::MemoryBlock projectState;
    {
        const std::scoped_lock lock (mutex);
        preparedRate = sampleRate;
        preparedBlock = juce::jmax (1, samplesPerBlock);
        if (unloaded.has_value())
            projectState = unloaded->data;
    }
    // Hosts restore a project before they say at which rate it runs, and a patch
    // may need that rate, for example for an impulse response.
    if (! projectState.isEmpty())
        setStateInformation (projectState.getData(), static_cast<int> (projectState.getSize()));

    int latency = 0;
    {
        const std::scoped_lock lock (mutex);
        // From the text that plays now: the file on disk may be half edited. The
        // host is not told of a change, as it could answer by preparing again.
        // A product whose patch has not loaded has no text that plays: its own patch is tried again, so that
        // the error it shows is that patch's.
        const auto yaml = patch == nullptr && isProduct() ? product->patchYaml : patchYaml;
        const auto error = lastError;
        if (exchangePatch (yaml, patchFile, { currentBindings(), {} }))
            lastError = error; // the file is still as it was
        latency = patch == nullptr ? 0 : patch->latencySamples();
    }
    setLatencySamples (latency);
}

bool PatchPlayerProcessor::isBusesLayoutSupported (const BusesLayout& layouts) const
{
    const auto supported = [] (const juce::AudioChannelSet& channels)
    {
        return channels.isDisabled() || channels == juce::AudioChannelSet::mono()
               || channels == juce::AudioChannelSet::stereo();
    };
    return ! layouts.getMainOutputChannelSet().isDisabled()
           && std::all_of (layouts.inputBuses.begin(), layouts.inputBuses.end(), supported)
           && std::all_of (layouts.outputBuses.begin(), layouts.outputBuses.end(), supported);
}

void PatchPlayerProcessor::processBlock (juce::AudioBuffer<float>& buffer, juce::MidiBuffer& midi)
{
    const juce::ScopedNoDenormals noDenormals;
    for (const auto metadata : midi)
    {
        MidiState message;
        const auto source = message.apply (metadata.data, metadata.numBytes);
        if (source.kind == ControlSource::Kind::controller)
            controllerEvent = (((controllerEvent.load() >> 8) + 1) << 8) | static_cast<std::uint32_t> (source.number);
    }

    const juce::SpinLock::ScopedTryLockType tryLock (patchLock);
    if (! tryLock.isLocked() || patch == nullptr)
    {
        buffer.clear(); // the patch is being exchanged: silence for one block
        midi.clear();
        return;
    }

    if (resetRequested.exchange (false))
        patch->reset();

    LivePatch::HostAudio host;
    for (int bus = 0; bus < getBusCount (true); ++bus)
        host.inputs[static_cast<std::size_t> (static_cast<int> (AudioSource::track) + bus)]
            = getBusBuffer (buffer, true, bus);
    for (int bus = 0; bus < getBusCount (false); ++bus)
        host.outputs[static_cast<std::size_t> (bus)] = getBusBuffer (buffer, false, bus);
    KnobValues values;
    for (std::size_t index = 0; index < values.size(); ++index)
        values[index] = knobs[index]->get();

    midiOut.clear();
    patch->render (host, buffer.getNumSamples(), withScreenNotes (midi), midiOut, values, midiState);
    midi.clear();
    midi.addEvents (midiOut, 0, -1, 0);
}

void PatchPlayerProcessor::playScreenNote (int note, float velocity) noexcept
{
    if (note < 0 || note >= noteCount)
        return;
    auto& wanted = screenNotes[static_cast<std::size_t> (note)];
    // A velocity too small for a MIDI byte still starts the note, at the least velocity MIDI has.
    const auto midiVelocity = velocity > 0.0f ? juce::jmax (juce::uint8 { 1 }, juce::MidiMessage::floatValueToMidiByte (velocity))
                                              : juce::uint8 { 0 };
    wanted = (((wanted.load() >> 8) + 1) << 8) | midiVelocity;
    ++screenChanges; // after the note, so that a callback that sees this count also sees the note
}

/// The host's MIDI, with what the screen has changed since the last block put at the block's start. It allocates
/// only for a block of host MIDI larger than `screenMidiBytes`.
const juce::MidiBuffer& PatchPlayerProcessor::withScreenNotes (const juce::MidiBuffer& hostMidi) noexcept
{
    const auto changes = screenChanges.load();
    if (changes == screenChangesPlayed)
        return hostMidi;
    screenChangesPlayed = changes;
    screenMidi.clear();
    for (int note = 0; note < noteCount; ++note)
    {
        const auto index = static_cast<std::size_t> (note);
        const auto wanted = screenNotes[index].load();
        auto& played = screenNotesPlayed[index];
        if (wanted == played)
            continue;
        if ((played & velocityMask) != 0)
            screenMidi.addEvent (juce::MidiMessage::noteOff (screenChannel, note), 0);
        if (const auto velocity = static_cast<juce::uint8> (wanted & velocityMask); velocity != 0)
            screenMidi.addEvent (juce::MidiMessage::noteOn (screenChannel, note, velocity), 0);
        played = wanted;
    }
    screenMidi.addEvents (hostMidi, 0, -1, 0);
    return screenMidi;
}

juce::String PatchPlayerProcessor::controlError (const juce::String& name, float value) const
{
    const std::scoped_lock lock (mutex);
    if (patch == nullptr)
        return "Cannot set \"" + name + "\": no patch is loaded.";
    if (const auto* control = patch->findControl (name))
    {
        const auto& range = control->range;
        return range.contains (value) ? juce::String()
                                      : "\"" + name + "\" takes " + range.format (range.minimum) + " to "
                                            + range.format (range.maximum) + ", not " + juce::String (value) + ".";
    }
    juce::StringArray names;
    for (const auto& control : patch->controlInputs)
        names.add (control.name);
    return "This patch has no control \"" + name + "\". "
           + (names.isEmpty() ? juce::String ("It has none.") : "It has: " + names.joinIntoString (", ") + ".");
}

bool PatchPlayerProcessor::setControlAt (const juce::String& name, float value, int frame, int rampFrames) noexcept
{
    const juce::SpinLock::ScopedTryLockType tryLock (patchLock);
    return tryLock.isLocked() && patch != nullptr && patch->setControlAt (name, value, frame, rampFrames);
}

bool PatchPlayerProcessor::endRampAt (const juce::String& name, int frame) noexcept
{
    const juce::SpinLock::ScopedTryLockType tryLock (patchLock);
    return tryLock.isLocked() && patch != nullptr && patch->endRampAt (name, frame);
}

juce::AudioProcessorEditor* PatchPlayerProcessor::createEditor()
{
    if (isProduct() && product->screen)
        return product->screen (*this);
    return createPatchPlayerEditor (*this);
}

const juce::String PatchPlayerProcessor::getName() const
{
    if (isProduct())
        return product->title;
    return pluginKind == Kind::instrument ? instrumentName : effectName;
}

double PatchPlayerProcessor::getTailLengthSeconds() const
{
    // A patch may hold any delay or reverb, so its tail is unknown.
    return std::numeric_limits<double>::infinity();
}

void PatchPlayerProcessor::getStateInformation (juce::MemoryBlock& destination)
{
    const std::scoped_lock lock (mutex);
    if (unloaded.has_value())
    {
        destination = unloaded->data;
        return;
    }
    juce::ValueTree state (stateTag);
    state.setProperty (versionKey, stateVersion, nullptr);
    state.setProperty (fileKey, patchFile.getFullPathName(), nullptr);
    state.setProperty (yamlKey, patchYaml, nullptr);
    state.setProperty (autoReloadKey, isAutoReload(), nullptr);
    const auto add = [&] (const juce::Identifier& tag, const juce::String& name, const juce::var& value)
    { state.appendChild (juce::ValueTree (tag, { { nameKey, name }, { valueKey, value } }), nullptr); };
    for (const auto* parameter : knobs)
        add (knobTag, parameter->paramID, parameter->get());
    const auto addAll = [&] (const juce::Identifier& tag, const std::map<juce::String, int>& ports)
    {
        for (const auto& [name, value] : ports)
            add (tag, name, value);
    };
    const auto bindings = currentBindings();
    addAll (controlInputTag, bindings.controlInputs);
    addAll (controlOutputTag, bindings.controlOutputs);
    addAll (audioInputTag, bindings.audioInputs);
    addAll (audioOutputTag, bindings.audioOutputs);
    if (const auto xml = state.createXml())
        copyXmlToBinary (*xml, destination);
}

void PatchPlayerProcessor::setStateInformation (const void* data, int size)
{
    const auto xml = getXmlFromBinary (data, size);
    const auto state = xml == nullptr ? juce::ValueTree() : juce::ValueTree::fromXml (*xml);
    if (! state.hasType (stateTag))
        return;

    LoadedSettings settings;
    auto& bindings = settings.bindings;
    std::map<juce::String, float> knobValues;
    for (const auto& child : state)
    {
        const auto name = child[nameKey].toString();
        if (child.hasType (knobTag))
            knobValues[name] = child[valueKey];
        else if (child.hasType (controlInputTag))
            bindings.controlInputs[name] = child[valueKey];
        else if (child.hasType (controlOutputTag))
            bindings.controlOutputs[name] = child[valueKey];
        else if (child.hasType (audioInputTag))
            bindings.audioInputs[name] = child[valueKey];
        else if (child.hasType (audioOutputTag))
            bindings.audioOutputs[name] = child[valueKey];
    }
    for (int index = 0; index < knobCount; ++index)
        if (const auto found = knobValues.find (KnobParameter::idFor (index)); found != knobValues.end())
            settings.knobs.push_back ({ index, juce::jlimit (0.0f, 1.0f, found->second) });

    if (isProduct())
    {
        // A product's patch is its own: only the settings come from the project.
        replacePatch (product->patchYaml, {}, settings);
        return;
    }

    const auto path = state[fileKey].toString();
    const auto file = juce::File::isAbsolutePath (path) ? juce::File (path) : juce::File();
    const auto savedYaml = state[yamlKey].toString();
    setAutoReload (state.getProperty (autoReloadKey, true));
    requestedWatcher().stopWatching();
    if (file == juce::File())
        playingWatcher().stopWatching();
    else
        playingWatcher().watchFile (file);

    // The file is what the user edits, so it wins; the saved text covers a file
    // that is gone or broken.
    const auto hasFile = file.existsAsFile();
    if (hasFile && replacePatch (file.loadFileAsString(), file, settings))
        return;
    const auto fileError = hasFile ? errorText()
                                   : "Playing the copy saved with the project: " + file.getFullPathName()
                                         + " is missing.";
    const auto loaded = replacePatch (savedYaml, file, settings);
    const std::scoped_lock lock (mutex);
    if (loaded && file != juce::File())
        setError (fileError);
    if (! loaded)
        unloaded = UnloadedState { juce::MemoryBlock (data, static_cast<std::size_t> (size)), file, settings };
}
} // namespace patch_player
