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
constexpr int midiOutBytes = 4096;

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

void KnobParameter::describeAs (const juce::String& portName, ControlRange portRange)
{
    const juce::ScopedLock scopedLock (labelLock);
    label = portName;
    portValues = portRange;
}

void KnobParameter::describeAsUnused()
{
    describeAs ("Knob " + juce::String (number) + " (unused)", {});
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

PatchPlayerProcessor::PatchPlayerProcessor (Kind kindToUse)
    : AudioProcessor (hostBuses()), pluginKind (kindToUse)
{
    for (int index = 0; index < knobCount; ++index)
    {
        auto parameter = std::make_unique<KnobParameter> (index);
        knobs.push_back (parameter.get());
        addParameter (parameter.release());
    }
    midiOut.ensureSize (midiOutBytes);
    watcher.onReload ([this] (const juce::File& file) { openFile (file); });
    replacePatch (starterYaml (pluginKind), {}, {});
}

PatchPlayerProcessor::~PatchPlayerProcessor()
{
    watcher.stopWatching();
}

bool PatchPlayerProcessor::openFile (const juce::File& file)
{
    // Follow the file even if it fails, so that correcting it loads it.
    watcher.watchFile (file);
    juce::MemoryBlock contents;
    Bindings bindings;
    {
        const std::scoped_lock lock (mutex);
        if (! file.existsAsFile() || ! file.loadFileAsData (contents))
        {
            setError ("Cannot read " + file.getFullPathName());
            return false;
        }
        // A different patch starts afresh; a new version of this one keeps its bindings.
        if (file == patchFile)
            bindings = currentBindings();
    }
    return replacePatch (contents.toString(), file, bindings);
}

bool PatchPlayerProcessor::reload()
{
    const auto file = watcher.watchedFile();
    return file != juce::File() && openFile (file);
}

void PatchPlayerProcessor::setAutoReload (bool shouldReload)
{
    watcher.setEnabled (shouldReload);
}

bool PatchPlayerProcessor::isAutoReload() const
{
    return watcher.isEnabled();
}

bool PatchPlayerProcessor::saveCopyAndOpen (const juce::File& file)
{
    juce::String yaml;
    Bindings bindings;
    {
        const std::scoped_lock lock (mutex);
        if (! file.replaceWithText (patchYaml, false, false, "\n"))
        {
            setError ("Cannot write " + file.getFullPathName());
            return false;
        }
        yaml = patchYaml;
        bindings = currentBindings();
    }
    watcher.watchFile (file);
    return replacePatch (yaml, file, bindings);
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

std::vector<PatchPlayerProcessor::KnobDefault> PatchPlayerProcessor::applyBindings (LivePatch& next,
                                                                                    const Bindings& saved) const
{
    std::set<int> usedKnobs;
    for (const auto& port : next.controlInputs)
        if (const auto found = saved.controlInputs.find (port.name); found != saved.controlInputs.end())
            if (const auto source = ControlSource::fromCode (found->second); source.kind == ControlSource::Kind::knob)
                usedKnobs.insert (source.number);

    std::vector<KnobDefault> newKnobs;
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

std::optional<std::vector<PatchPlayerProcessor::KnobDefault>> PatchPlayerProcessor::exchangePatch (
    const juce::String& yaml, const juce::File& file, const Bindings& bindings)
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
    auto newKnobs = applyBindings (*next, bindings);
    {
        const juce::SpinLock::ScopedLockType swapLock (patchLock);
        patch.swap (next);
    }
    // `next` now holds the old patch and is freed here, off the audio callback.
    patchYaml = yaml;
    patchFile = file;
    lastError.clear();
    describeKnobs();
    ++version;
    return newKnobs;
}

bool PatchPlayerProcessor::replacePatch (const juce::String& yaml, const juce::File& file, const Bindings& bindings)
{
    const auto newKnobs = exchangePatch (yaml, file, bindings);
    if (! newKnobs.has_value())
        return false;
    for (const auto& newKnob : *newKnobs)
        knob (newKnob.knob).setValueNotifyingHost (newKnob.value);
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
            knob (source.number).describeAs (port->name, port->range);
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
    const std::scoped_lock lock (mutex);
    preparedRate = sampleRate;
    preparedBlock = juce::jmax (1, samplesPerBlock);
    // From the text that plays now: the file on disk may be half edited. The host
    // is not told of a change, as it could answer by preparing again.
    const auto yaml = patchYaml;
    const auto error = lastError;
    if (exchangePatch (yaml, patchFile, currentBindings()))
    {
        lastError = error; // the file is still as it was
        setLatencySamples (patch->latencySamples());
    }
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
    patch->render (host, buffer.getNumSamples(), midi, midiOut, values, midiState);
    midi.clear();
    midi.addEvents (midiOut, 0, -1, 0);
}

juce::AudioProcessorEditor* PatchPlayerProcessor::createEditor()
{
    return createPatchPlayerEditor (*this);
}

const juce::String PatchPlayerProcessor::getName() const
{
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

    Bindings bindings;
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
    // Before the patch, so that it starts at these values and only controls the
    // saved patch did not have go to their defaults.
    for (auto* parameter : knobs)
        if (const auto found = knobValues.find (parameter->paramID); found != knobValues.end())
            parameter->setValueNotifyingHost (juce::jlimit (0.0f, 1.0f, found->second));

    const auto path = state[fileKey].toString();
    const auto file = juce::File::isAbsolutePath (path) ? juce::File (path) : juce::File();
    const auto savedYaml = state[yamlKey].toString();
    setAutoReload (state.getProperty (autoReloadKey, true));
    if (file == juce::File())
        watcher.stopWatching();
    else
        watcher.watchFile (file);

    // The file is what the user edits, so it wins; the saved text covers a file
    // that is gone or broken.
    if (file.existsAsFile() && replacePatch (file.loadFileAsString(), file, bindings))
        return;
    const auto fileError = file.existsAsFile() ? errorText() : juce::String();
    if (! replacePatch (savedYaml, file, bindings) || file == juce::File())
        return;
    const std::scoped_lock lock (mutex);
    setError (file.existsAsFile()
                  ? fileError
                  : "Playing the copy saved with the project: " + file.getFullPathName() + " is missing.");
}
} // namespace patch_player
