#include "GrooveboxEngine.h"

#include "RustText.h"

namespace groovebox
{
namespace
{
constexpr auto maxEvents = static_cast<std::size_t> (maxMidiEvents);
constexpr double beatHz = 1320.0;
constexpr double barHz = 1980.0;
constexpr float clickVolume = 0.35f;
constexpr double clickDecaySeconds = 0.012;
constexpr float inaudible = 1.0e-4f;

const juce::String stateFolderSuffix = ".plugins";

// The keys that `Chain`, `Plugin` and `Assignment` in project.rs give their JSON.
const juce::Identifier pluginsKey { "plugins" };
const juce::Identifier assignmentsKey { "assignments" };
const juce::Identifier nameKey { "name" };
const juce::Identifier formatKey { "format" };
const juce::Identifier fileKey { "file" };
const juce::Identifier idKey { "id" };
const juce::Identifier bypassedKey { "bypassed" };
const juce::Identifier stateKey { "state" };
const juce::Identifier knobKey { "knob" };
const juce::Identifier pluginKey { "plugin" };
const juce::Identifier parameterKey { "parameter" };

juce::String stateFileName (int track, std::size_t plugin)
{
    return "track-" + juce::String (track + 1) + "-plugin-" + juce::String (plugin + 1) + ".state";
}

juce::String placeOf (int track, const ChainSlot& slot)
{
    return "Track " + juce::String (track + 1) + ", " + slot.entry.name + ": ";
}

int messageLength (std::uint8_t status)
{
    const auto kind = status & 0xf0;
    return kind == 0xc0 || kind == 0xd0 ? 2 : 3;
}

juce::var object (std::initializer_list<std::pair<const juce::Identifier&, juce::var>> properties)
{
    auto* result = new juce::DynamicObject();
    for (const auto& [name, value] : properties)
        result->setProperty (name, value);
    return result;
}
} // namespace

GrooveboxEngine::GrooveboxEngine (PluginLibrary& libraryToUse)
    : library (libraryToUse), sequencer (groovebox_sequencer_new())
{
    input.reserve (maxEvents);
    events.reserve (maxEvents);
    for (auto& midi : trackMidi)
        midi.ensureSize (midiBytes);
    prepare (rate, block);
    juce::StringArray warnings;
    contents ({}, saved, warnings);
}

GrooveboxEngine::~GrooveboxEngine() = default;

void GrooveboxEngine::command (Op op, int index, double value)
{
    const juce::ScopedLock lock (sequencerLock);
    groovebox_sequencer_command (sequencer.get(), op, index, value);
}

View GrooveboxEngine::view() const
{
    View result;
    const juce::ScopedLock lock (sequencerLock);
    groovebox_sequencer_view (sequencer.get(), &result);
    return result;
}

void GrooveboxEngine::prepare (double sampleRate, int blockSize)
{
    rate = sampleRate;
    block = blockSize;
    trackAudio.setSize (stereo, blockSize);
    for (auto& chain : chains)
        chain.prepare (sampleRate, blockSize, *this);
}

float GrooveboxEngine::takeLevel (int track)
{
    return levels[static_cast<std::size_t> (track)].exchange (0.0f);
}

juce::Optional<juce::AudioPlayHead::PositionInfo> GrooveboxEngine::getPosition() const
{
    PositionInfo info;
    info.setBpm (position.tempo);
    info.setPpqPosition (position.beats);
    info.setTimeInSeconds (position.beats * 60.0 / position.tempo);
    info.setTimeInSamples (juce::roundToInt (position.beats * 60.0 / position.tempo * rate));
    info.setTimeSignature (TimeSignature { 4, 4 });
    info.setIsPlaying (position.isPlaying);
    return info;
}

void GrooveboxEngine::process (juce::AudioBuffer<float>& audio, const juce::MidiBuffer& midiIn,
                               juce::MidiBuffer& midiOut)
{
    audio.clear();
    if (silenceExternal.exchange (false))
        releaseAll ([&midiOut] (const juce::MidiMessage& message) { midiOut.addEvent (message, 0); });
    // A device may ask for more than it said it would.
    for (int start = 0; start < audio.getNumSamples(); start += block)
    {
        const auto frames = juce::jmin (block, audio.getNumSamples() - start);
        input.clear();
        for (auto next = midiIn.findNextSamplePosition (start); next != midiIn.cend(); ++next)
        {
            const auto message = *next;
            if (message.samplePosition >= start + frames)
                break;
            if (message.numBytes > 3 || input.size() == maxEvents)
                continue;
            MidiInput item { static_cast<std::uint32_t> (message.samplePosition - start), {} };
            std::copy_n (message.data, message.numBytes, item.bytes);
            input.push_back (item);
        }
        juce::AudioBuffer<float> part (audio.getArrayOfWritePointers(), stereo, start, frames);
        processPart (part, midiOut, start);
    }
}

void GrooveboxEngine::processPart (juce::AudioBuffer<float>& audio, juce::MidiBuffer& midiOut, int offset)
{
    const auto frames = audio.getNumSamples();
    {
        View now;
        const Event* first = nullptr;
        const juce::ScopedLock lock (sequencerLock);
        groovebox_sequencer_view (sequencer.get(), &now);
        position = { now.tempo, now.beats, now.isPlaying };
        std::copy_n (now.volumes, trackCount, wantedGains.begin());
        const auto count = groovebox_sequencer_process (sequencer.get(), static_cast<std::uint32_t> (frames), rate,
                                                        input.data(), input.size(), &first);
        events.assign (first, first + juce::jmin (count, maxEvents));
    }
    for (auto& midi : trackMidi)
        midi.clear();
    auto clickStart = 0;
    for (const auto& event : events)
    {
        const auto frame = static_cast<int> (event.frame);
        if (event.track == clickTrack)
        {
            juce::AudioBuffer<float> before (audio.getArrayOfWritePointers(), stereo, clickStart, frame - clickStart);
            addClick (before);
            clickStart = frame;
            clickPhase = 0.0;
            clickStep = juce::MathConstants<double>::twoPi * (event.bytes[0] != 0 ? barHz : beatHz) / rate;
            clickLevel = clickVolume;
            continue;
        }
        const auto length = messageLength (event.bytes[0]);
        midiOut.addEvent (event.bytes, length, frame + offset);
        if (event.knob != noKnob && chains[event.track].setKnob (event.knob, event.bytes[2]))
            continue;
        // A track's plugins are its own, so its channel only matters outside.
        const std::uint8_t message[] { static_cast<std::uint8_t> (event.bytes[0] & 0xf0), event.bytes[1],
                                       event.bytes[2] };
        trackMidi[event.track].addEvent (message, length, frame);
    }
    juce::AudioBuffer<float> rest (audio.getArrayOfWritePointers(), stereo, clickStart, frames - clickStart);
    addClick (rest);

    for (std::size_t track = 0; track < chains.size(); ++track)
    {
        juce::AudioBuffer<float> sound (trackAudio.getArrayOfWritePointers(), stereo, frames);
        sound.clear();
        chains[track].process (sound, trackMidi[track]);
        const auto gain = wantedGains[track];
        for (int channel = 0; channel < stereo; ++channel)
            audio.addFromWithRamp (channel, 0, sound.getReadPointer (channel), frames, gains[track], gain);
        gains[track] = gain;
        const auto level = sound.getMagnitude (0, frames) * gain;
        if (level > levels[track].load())
            levels[track] = level;
    }
}

void GrooveboxEngine::addClick (juce::AudioBuffer<float>& audio)
{
    const auto decay = static_cast<float> (std::exp (-1.0 / (clickDecaySeconds * rate)));
    for (int frame = 0; frame < audio.getNumSamples() && clickLevel > inaudible; ++frame)
    {
        const auto sample = clickLevel * static_cast<float> (std::sin (clickPhase));
        for (int channel = 0; channel < stereo; ++channel)
            audio.addSample (channel, frame, sample);
        clickPhase += clickStep;
        clickLevel *= decay;
    }
}

// ---- Projects ----

juce::Result GrooveboxEngine::contents (const juce::String& stateFolder, Contents& result,
                                       juce::StringArray& warnings) const
{
    result = {};
    juce::Array<juce::var> chainList;
    for (int track = 0; track < trackCount; ++track)
    {
        juce::Array<juce::var> plugins, assignments;
        const auto& slots = chain (track).slots();
        for (std::size_t index = 0; index < slots.size(); ++index)
        {
            auto& slot = *slots[index];
            if (! slot.updateState())
                warnings.add (placeOf (track, slot) + "it did not give its settings, so the last ones are kept");
            const auto& state = slot.keptState;
            juce::var path;
            if (! state.isEmpty())
            {
                path = stateFolder + "/" + stateFileName (track, index);
                result.states.emplace_back (stateFileName (track, index), state);
            }
            plugins.add (object ({ { nameKey, slot.entry.name },
                                   { formatKey, slot.entry.format },
                                   { fileKey, slot.entry.file },
                                   { idKey, slot.entry.id },
                                   { bypassedKey, slot.isBypassed.load() },
                                   { stateKey, path } }));
        }
        for (int knob = 0; knob < knobCount; ++knob)
            if (const auto assignment = chain (track).assignment (knob))
                assignments.add (object ({ { knobKey, knob + 1 },
                                           { pluginKey, static_cast<int> (assignment->first) + 1 },
                                           { parameterKey, assignment->second } }));
        chainList.add (object ({ { pluginsKey, plugins }, { assignmentsKey, assignments } }));
    }
    SequencerHandle copy;
    {
        const juce::ScopedLock lock (sequencerLock);
        copy.reset (groovebox_sequencer_copy (sequencer.get()));
    }
    RustText error;
    const auto chainsText = juce::JSON::toString (chainList);
    const auto write = [&]
    { return RustText (groovebox_project_save (copy.get(), chainsText.toRawUTF8(), error.out())).toString(); };
    result.yaml = write();
    if (result.yaml.isEmpty())
        return juce::Result::fail (error.toString());
    for (const auto op : { Op::selectTrack, Op::selectPattern, Op::setClick, Op::followArrangement })
        groovebox_sequencer_command (copy.get(), op, 0, 0.0);
    result.work = write();
    return juce::Result::ok();
}

bool GrooveboxEngine::hasUnsavedChanges() const
{
    Contents now;
    juce::StringArray warnings;
    const auto folder = openFile == juce::File() ? juce::String()
                                                 : openFile.getFileNameWithoutExtension() + stateFolderSuffix;
    // A plugin that cannot give its settings may have new ones.
    return contents (folder, now, warnings).failed() || ! warnings.isEmpty() || ! (now == saved);
}

juce::Result GrooveboxEngine::save (const juce::File& file, juce::StringArray& warnings)
{
    const auto folder = file.getSiblingFile (file.getFileNameWithoutExtension() + stateFolderSuffix);
    Contents now;
    if (const auto result = contents (folder.getFileName(), now, warnings); result.failed())
        return result;
    const auto failure = juce::Result::fail ("Cannot write " + file.getFullPathName());
    // Beside the project, to find a full or protected disk before anything changes.
    const juce::TemporaryFile written (file);
    if (! written.getFile().replaceWithText (now.yaml, false, false, "\n"))
        return failure;
    // The states first, so that the project never names a file that is not there.
    for (const auto& [name, state] : now.states)
        if (folder.createDirectory().failed()
            || ! folder.getChildFile (name).replaceWithData (state.getData(), state.getSize()))
            return juce::Result::fail ("Cannot write " + folder.getChildFile (name).getFullPathName());
    if (! written.overwriteTargetFileWithTemporary())
        return failure;
    // Files that only this app makes, for plugins that are gone.
    for (int track = 0; track < trackCount; ++track)
        for (std::size_t plugin = 0; plugin < static_cast<std::size_t> (maxPlugins); ++plugin)
        {
            const auto name = stateFileName (track, plugin);
            if (std::none_of (now.states.begin(), now.states.end(), [&] (const auto& s) { return s.first == name; }))
                folder.getChildFile (name).deleteFile();
        }
    openFile = file;
    saved = std::move (now);
    return juce::Result::ok();
}

juce::File GrooveboxEngine::withExtension (const juce::File& typed)
{
    // Added, not replaced: "song.v2" is not "song".
    return typed.hasFileExtension (fileExtension) ? typed : typed.getSiblingFile (typed.getFileName() + fileExtension);
}

juce::Result GrooveboxEngine::open (const juce::File& file, juce::StringArray& warnings)
{
    juce::MemoryBlock data;
    if (! file.existsAsFile() || ! file.loadFileAsData (data))
        return juce::Result::fail ("Cannot read " + file.getFullPathName());
    RustText json, error;
    SequencerHandle next (groovebox_project_open (data.toString().toRawUTF8(), json.out(), error.out()));
    if (next == nullptr)
        return juce::Result::fail (file.getFileName() + ": " + error.toString());

    const auto chainsJson = juce::JSON::parse (json.toString());
    std::array<PluginChain::Slots, trackCount> slots;
    for (int track = 0; track < trackCount; ++track)
    {
        const auto plugins = chainsJson[track][pluginsKey];
        for (int index = 0; index < plugins.size(); ++index)
        {
            const auto& plugin = plugins[index];
            const auto slot = library.load (PluginEntry { plugin[nameKey].toString(), plugin[formatKey].toString(),
                                                          plugin[fileKey].toString(), plugin[idKey].toString() });
            slot->isBypassed = static_cast<bool> (plugin[bypassedKey]);
            const auto place = placeOf (track, *slot);
            if (slot->instance == nullptr)
                warnings.add (place + slot->error);
            if (const auto path = plugin[stateKey].toString(); path.isNotEmpty())
            {
                juce::MemoryBlock state;
                if (! file.getSiblingFile (path).loadFileAsData (state))
                    warnings.add (place + "its settings are missing: " + path);
                else
                    slot->loadState (std::move (state));
            }
            slots[static_cast<std::size_t> (track)].push_back (slot);
        }
    }
    replaceProject (std::move (next), std::move (slots), chainsJson, file);
    return juce::Result::ok();
}

void GrooveboxEngine::newProject()
{
    replaceProject (SequencerHandle (groovebox_sequencer_new()), {}, {}, {});
}

void GrooveboxEngine::replaceProject (SequencerHandle next, std::array<PluginChain::Slots, trackCount> slots,
                                      const juce::var& chainsJson, const juce::File& file)
{
    {
        const juce::ScopedLock lock (sequencerLock);
        std::swap (sequencer, next);
    }
    silenceExternal = true;
    for (int track = 0; track < trackCount; ++track)
    {
        chain (track).replaceAll (std::move (slots[static_cast<std::size_t> (track)]));
        // JUCE cannot index a value that is not a list, as in a new project.
        const auto assignments = chainsJson.isArray() ? chainsJson[track][assignmentsKey] : juce::var();
        for (int index = 0; index < assignments.size(); ++index)
            chain (track).assign (static_cast<int> (assignments[index][knobKey]) - 1,
                                  static_cast<std::size_t> (static_cast<int> (assignments[index][pluginKey]) - 1),
                                  assignments[index][parameterKey].toString());
    }
    openFile = file;
    juce::StringArray warnings;
    contents (file == juce::File() ? juce::String() : file.getFileNameWithoutExtension() + stateFolderSuffix, saved,
              warnings);
}
} // namespace groovebox
