#include "StudioPlayer.h"

#include <array>
#include <map>

#include "ScriptProblem.h"

namespace studio_host
{
namespace
{
constexpr double startTempo = 120.0; // the scheduler's
constexpr int noteChannel = 1;
constexpr double levelGlideSeconds = 0.01; // as a knob's
constexpr double settleSeconds = 2.0 * levelGlideSeconds;
// Every output the scheduler can give one block, each with a note message and what MidiBuffer keeps beside it.
constexpr std::size_t midiBytes = 2 * note_scheduler::capacity * 9;
constexpr std::size_t keyBytes = 4096;
constexpr int longestKey = 3;
constexpr int notesPerWord = 64;
constexpr std::size_t mostDropped = 2048 * 9; // every key let go at once
std::size_t wordOf (const juce::MidiMessage& note) { return static_cast<std::size_t> ((note.getChannel() - 1) * 2 + note.getNoteNumber() / notesPerWord); }
std::size_t numberOf (const juce::MidiMessage& note) { return static_cast<std::size_t> ((note.getChannel() - 1) * 128 + note.getNoteNumber()); }
std::uint64_t bitOf (const juce::MidiMessage& note) { return std::uint64_t { 1 } << note.getNoteNumber() % notesPerWord; }
constexpr std::size_t mostControls = 1024; // of one track, over all versions of its patch
constexpr std::uint32_t noTrack = UINT32_MAX;
const juce::String controlTarget = "Control", noteTarget = "Note", muteTarget = "Mute", valueTarget = "Value", tempoTarget = "Tempo"; // as Rust names them
constexpr const char* scriptShaping = "Script"; // as well

bool isIn (const juce::var& list, const juce::var& wanted)
{
    const auto text = juce::JSON::toString (wanted, true);
    for (int index = 0; index < list.size(); ++index)
        if (juce::JSON::toString (list[index], true) == text)
            return true;
    return false;
}

/// The MIDI message in a number that the scheduler gave.
juce::MidiMessage messageOf (std::uint32_t number)
{
    const juce::uint8 bytes[] { static_cast<juce::uint8> (number >> 16), static_cast<juce::uint8> (number >> 8), static_cast<juce::uint8> (number) };
    return { bytes, juce::MidiMessage::getMessageLengthFromFirstByte (bytes[0]) };
}

void startNote (juce::MidiBuffer& midi, std::uint32_t note, float velocity, int frame) noexcept
{
    // Even the softest note is one: MIDI takes a velocity of 0 for a note's end.
    const auto byte = juce::jmax (juce::uint8 { 1 }, juce::MidiMessage::floatValueToMidiByte (velocity));
    midi.addEvent (juce::MidiMessage::noteOn (noteChannel, static_cast<int> (note), byte), frame);
}
} // namespace

struct StudioPlayer::Track
{
    Track (const StudioDescription::Track& described, double sampleRate)
        : name (described.name), patch (described.patch), describedLevel (described.level), level (described.level), processor (patch_player::PatchPlayerProcessor::Kind::instrument)
    {
        controls.reserve (mostControls); // it never moves, as the audio thread reads it
        midi.ensureSize (midiBytes + keyBytes + mostDropped);
        processor.setAutoReload (false); // the studio's own watcher sees to it
        makeReady (sampleRate);
    }

    /// Loads the patch for a sample rate.
    void makeReady (double sampleRate)
    {
        rate = sampleRate;
        processor.setRateAndBufferSizeDetails (rate, longestPart);
        processor.prepareToPlay (rate, longestPart);
        if (! isReady)
            processor.openFile (patch); // for the first time, or as it did not suit the last rate
        isReady = processor.errorText().isEmpty();
        audio.setSize (juce::jmax (processor.getTotalNumInputChannels(), processor.getTotalNumOutputChannels()), longestPart);
        gain.reset (rate, levelGlideSeconds);
        gain.setCurrentAndTargetValue (level);
    }

    /// Where each control is, by its name.
    std::vector<std::pair<juce::String, float>> values() const
    {
        std::vector<std::pair<juce::String, float>> all;
        const auto inputs = processor.surface().controlInputs;
        for (std::size_t input = 0; input < inputs.size(); ++input)
            all.emplace_back (inputs[input].name, processor.controlInputValue (input));
        return all;
    }

    /// Moves the controls that something has moved to where they were. Only while nothing plays it.
    void moveBack (const std::vector<std::pair<juce::String, float>>& before)
    {
        if (! isReady)
            return;
        for (std::size_t control = 0; control < controls.size(); ++control)
        {
            // One that is only bound or scheduled so far has the patch's own default, which may be a new one.
            if (! isMoved[control])
                continue;
            const auto& name = controls[control];
            const auto found = std::find_if (before.begin(), before.end(), [&] (const auto& one) { return one.first == name; });
            // So has one that was gone, or that cannot be where it was any more.
            isMoved[control] = found != before.end() && processor.controlError (name, found->second).isEmpty();
            if (isMoved[control])
                processor.setControlAt (name, found->second, 0);
        }
        // A patch glides to a value, from its default now. It gets there before it is heard.
        for (auto left = static_cast<int> (rate * settleSeconds); left > 0; left -= longestPart)
        {
            midi.clear();
            audio.clear();
            processor.processBlock (audio, midi);
        }
        midi.clear();
    }

    /// Takes over what the track had before its patch was made anew: its names for the controls, and where they were.
    void goOnFrom (const Track& old)
    {
        controls = old.controls;
        for (std::size_t control = 0; control < controls.size(); ++control)
            isMoved[control] = old.isMoved[control].load();
        lastValues = old.isReady ? old.values() : old.lastValues;
        moveBack (lastValues);
    }

    /// Moves a control that `controls` has. From the audio thread.
    void move (std::uint32_t control, float value, int frame, int rampFrames = 0) noexcept
    {
        isMoved[control] = true;
        processor.setControlAt (controls[control], value, frame, rampFrames);
    }

    juce::String error() const
    {
        const auto reason = processor.errorText();
        return reason.isEmpty() ? reason : "The patch of track \"" + name + "\" cannot be played: " + reason;
    }

    /// The number a control has in the scheduler's events. Call it with the control mutex held.
    std::uint32_t numberOf (const juce::String& control)
    {
        const auto found = std::find (controls.begin(), controls.end(), control);
        if (found == controls.end() && controls.size() < mostControls)
            return controls.push_back (control), static_cast<std::uint32_t> (controls.size() - 1);
        return static_cast<std::uint32_t> (found - controls.begin());
    }

    const juce::String name;
    const juce::File patch;
    double rate = 0.0;
    bool isReady = false; // or else silent
    std::vector<std::pair<juce::String, float>> lastValues; // of when it was ready
    float describedLevel; // in `studio.yaml`
    std::vector<double> planned; // the beats of events that may wait
    std::atomic<float> level;
    std::atomic<bool> isMuted { false };
    patch_player::PatchPlayerProcessor processor;
    std::vector<juce::String> controls; // the scheduler's queue hands a new name over to the audio thread
    std::array<std::atomic<bool>, mostControls> isMoved {}; // by a page, a knob or the script, for each of them

    // Audio thread only.
    juce::SmoothedValue<float> gain;
    juce::AudioBuffer<float> audio;
    juce::MidiBuffer midi;
};

StudioPlayer::StudioPlayer (const StudioDescription& studio, double sampleRate)
    : scheduler (note_scheduler_create (sampleRate), &note_scheduler_destroy), rate (sampleRate), levels (static_cast<std::size_t> (longestPart))
{
    auto first = std::make_unique<Tracks>();
    for (const auto& track : studio.tracks)
    {
        first->slots.push_back (std::make_shared<Track> (track, rate));
        if (track.name == studio.live)
            first->live = static_cast<int> (first->slots.size()) - 1;
    }
    auto* set = first.get();
    exchange (std::move (first));
    keySlots.fill (noSlot);
    keyMidi.ensureSize (keyBytes + mostDropped);
    keys.ensureStorageAllocated (keyBytes);
    keys.reset (rate);
    wrongBinding = makeShapes (*set, studio.bindings, studio.folder); // nothing plays it yet
    if (const auto wrong = bind (*set, studio.bindings); wrongBinding.isEmpty())
        wrongBinding = wrong;
    bindings = studio.bindings;
}

StudioPlayer::~StudioPlayer() = default;

void StudioPlayer::exchange (std::unique_ptr<Tracks> next)
{
    // One that the callback may have taken up since is newer than the one it says it plays, so it is kept.
    const auto used = std::find_if (sets.begin(), sets.end(), [this] (const auto& set) { return set.get() == inUse.load(); });
    if (used != sets.end() || ! canRender)
        sets.erase (sets.begin(), used);
    sets.push_back (std::move (next));
    newest = sets.back().get();
}

std::unique_ptr<StudioPlayer::Tracks> StudioPlayer::copyOfCurrent() const
{
    auto copy = std::make_unique<Tracks> (current());
    if (inUse.load() == &current())
        copy->toEnd.clear();
    return copy;
}

juce::String StudioPlayer::makeShape (Tracks::Shape& shape) const
{
    const auto name = shape.file.getFileName();
    if (! shape.file.existsAsFile())
        return "the script " + name + " is not there.";
    shape.source = shape.file.loadFileAsString();
    for (const auto& known : current().shapes)
        if (known.script != nullptr && known.file == shape.file && known.use == shape.use && known.source == shape.source)
            return shape.script = known.script, juce::String();
    juce::String refusal;
    const auto refused = [&] (char* text, std::size_t size) {
        text[0] = 0;
        shape.script = { dandrum_script_create (name.toRawUTF8(), shape.source.toRawUTF8(), text, size),
                         [] (DandrumScript* script) { if (script != nullptr) dandrum_script_destroy (script); } };
        return std::strlen (text);
    };
    refusal = patch_player::scriptProblem (refused);
    return refusal.isEmpty() ? refusal : "the script " + name + " cannot run: " + refusal;
}

juce::String StudioPlayer::makeShapes (Tracks& set, const juce::var& next, const juce::File& folder) const
{
    juce::String wrong;
    for (int index = 0; index < next.size(); ++index)
    {
        const auto& parts = next[index]["through"];
        for (int part = 0; part < parts.size(); ++part)
            if (const auto& file = parts[part][scriptShaping]; file.isString())
            {
                auto& shape = set.shapes.emplace_back();
                shape.file = folder.getChildFile (file.toString());
                shape.use = juce::JSON::toString (next[index], true) + juce::String (part);
                if (const auto refusal = makeShape (shape); wrong.isEmpty())
                    wrong = refusal;
            }
    }
    return wrong;
}

bool StudioPlayer::isScript (const juce::File& file) const
{
    const std::scoped_lock lock (controlMutex);
    const auto& shapes = current().shapes;
    return std::any_of (shapes.begin(), shapes.end(), [&] (const auto& shape) { return shape.file == file; });
}

juce::String StudioPlayer::reloadScript (const juce::File& file)
{
    const std::scoped_lock lock (controlMutex);
    auto next = copyOfCurrent();
    for (auto& shape : next->shapes)
        if (shape.file == file)
            if (const auto refusal = makeShape (shape); refusal.isNotEmpty())
                return refusal;
    exchange (std::move (next));
    return {};
}

juce::StringArray StudioPlayer::silentTracks() const
{
    const std::scoped_lock lock (controlMutex);
    juce::StringArray silent;
    for (const auto& track : current().slots)
        if (track != nullptr && ! track->isReady)
            silent.add (track->error() + " It is silent at the sound card's " + juce::String (rate) + " Hz.");
    return silent;
}

juce::StringArray StudioPlayer::takeProblems() const
{
    const std::scoped_lock lock (controlMutex);
    juce::StringArray problems;
    for (const auto& track : current().slots)
        if (track != nullptr)
            if (const auto problem = track->processor.takeScriptProblem(); problem.isNotEmpty())
                problems.add ("Track \"" + track->name + "\": " + problem);
    for (const auto& shape : current().shapes)
        if (shape.script != nullptr)
            problems.add (patch_player::scriptProblem ([&] (char* text, std::size_t size) { return dandrum_script_take_problem (shape.script.get(), text, size); }));
    problems.removeEmptyStrings();
    return problems;
}

juce::String StudioPlayer::bind (Tracks& set, const juce::var& next)
{
    juce::String wrong;
    const auto slotOf = [&set] (const juce::var& target) {
        const auto found = std::find_if (set.slots.begin(), set.slots.end(), [&] (const auto& track) { return track != nullptr && track->name == target["track"].toString(); });
        return found == set.slots.end() ? noTrack : static_cast<std::uint32_t> (found - set.slots.begin());
    };
    std::vector<BindingPlace> places;
    for (int index = 0; index < next.size(); ++index)
    {
        const auto& target = next[index]["target"];
        const auto kind = target["kind"].toString();
        BindingPlace place { slotOf (target), 0, 0.0f, 1.0f };
        if (kind == controlTarget)
        {
            auto& track = *set.slots[place.track];
            const auto control = target["control"].toString();
            const auto surface = track.processor.surface();
            const auto found = std::find_if (surface.controlInputs.begin(), surface.controlInputs.end(), [&] (const auto& input) { return input.name == control; });
            if (found != surface.controlInputs.end())
                place = { place.track, track.numberOf (control), found->range.minimum, found->range.maximum };
            else
            {
                if (wrong.isEmpty())
                    wrong = "binding " + juce::String (index + 1) + " is to a control of track \"" + track.name + "\". " + track.processor.controlError (control, 0.0f);
                place.track = noTrack;
            }
        }
        else if (kind == noteTarget)
            place.number = static_cast<std::uint32_t> (static_cast<int> (target["note"]));
        else if (kind == valueTarget)
        {
            const auto name = target["name"].toString();
            const auto known = std::find (valueNames.begin(), valueNames.end(), name);
            place.number = static_cast<std::uint32_t> (known - valueNames.begin());
            if (known == valueNames.end())
                valueNames.push_back (name);
        }
        else if (kind == tempoTarget)
        {
            place.minimum = static_cast<float> (note_scheduler::minimumTempo);
            place.maximum = static_cast<float> (note_scheduler::maximumTempo);
        }
        places.push_back (place);
    }
    const auto* old = current().bindings.get();
    const auto list = next.isArray() ? juce::JSON::toString (next, true) : juce::String ("[]");
    set.bindings = { studio_bindings_create (list.toRawUTF8(), places.data(), places.size(), old), &studio_bindings_destroy };
    return wrong;
}

StudioPlayer::Changed StudioPlayer::setTracks (const StudioDescription& studio)
{
    // The patches are loaded first, as that may take long and nothing that plays waits for it.
    const auto isNew = [this] (const auto& described) {
        const auto index = indexOf (described.name);
        return index < 0 || current().slots[static_cast<std::size_t> (index)]->patch != described.patch;
    };
    std::map<juce::String, std::shared_ptr<Track>> made;
    double madeFor;
    {
        const std::scoped_lock lock (controlMutex);
        madeFor = rate;
        for (const auto& described : studio.tracks)
            if (isNew (described))
                made[described.name] = nullptr;
    }
    for (const auto& described : studio.tracks)
        if (const auto found = made.find (described.name); found != made.end())
            found->second = std::make_shared<Track> (described, madeFor);

    const std::scoped_lock lock (controlMutex);
    Changed changed;
    auto next = std::make_unique<Tracks>();
    next->toEnd = copyOfCurrent()->toEnd;
    next->slots.resize (current().slots.size());
    for (const auto& described : studio.tracks)
    {
        const auto index = indexOf (described.name);
        auto track = index < 0 ? nullptr : current().slots[static_cast<std::size_t> (index)];
        if (const auto found = made.find (described.name); found != made.end())
        {
            const auto old = std::exchange (track, found->second);
            if (! juce::exactlyEqual (track->rate, rate))
                track->makeReady (rate); // another sound card has come meanwhile
            if (old != nullptr)
            {
                track->isMuted = old->isMuted.load();
                track->controls = old->controls; // what is scheduled names them by their numbers
                track->planned = old->planned;
            }
            if (changed.error = track->error(); changed.error.isNotEmpty())
                return changed;
        }
        if (index < 0)
            next->slots.push_back (track);
        else
            next->slots[static_cast<std::size_t> (index)] = track;
        if (described.name == studio.live)
            next->live = index < 0 ? static_cast<int> (next->slots.size()) - 1 : index;
    }
    auto wrong = makeShapes (*next, studio.bindings, studio.folder);
    if (wrong.isEmpty())
        wrong = bind (*next, studio.bindings);
    if (wrong.isNotEmpty())
    {
        changed.error = StudioDescription::file + juce::String (": ") + wrong;
        return changed;
    }
    // Nothing is refused from here on.
    wrongBinding.clear();
    // What a binding that is gone had muted or started, no pad could end any more.
    for (int index = 0; index < bindings.size(); ++index)
    {
        const auto& target = bindings[index]["target"];
        const auto slot = indexOf (target["track"].toString());
        if (slot < 0 || isIn (studio.bindings, bindings[index]))
            continue;
        if (target["kind"] == muteTarget)
        {
            // The track may be a new one in the place of the one that plays.
            for (const auto* set : { &current(), static_cast<const Tracks*> (next.get()) })
                if (const auto& track = set->slots[static_cast<std::size_t> (slot)]; track != nullptr)
                    track->isMuted = false;
        }
        else if (target["kind"] == noteTarget)
        {
            const auto& range = bindings[index]["source"]["Keys"];
            const auto more = range.isArray() ? static_cast<int> (range[1]) - static_cast<int> (range[0]) : 0;
            for (int note = target["note"]; note <= juce::jmin (127, static_cast<int> (target["note"]) + more); ++note)
                next->toEnd.push_back ({ static_cast<std::size_t> (slot), note });
        }
    }
    bindings = studio.bindings;
    for (const auto& described : studio.tracks)
        for (const auto& track : next->slots)
            if (track != nullptr && track->name == described.name && ! juce::exactlyEqual (track->describedLevel, described.level))
                track->level = track->describedLevel = described.level;
    const auto beat = status().position;
    for (std::size_t index = 0; index < current().slots.size(); ++index)
        if (const auto& old = current().slots[index]; old != nullptr && next->slots[index] == nullptr)
        {
            const auto dropped = std::count_if (old->planned.begin(), old->planned.end(), [beat] (double at) { return at > beat; });
            changed.removed.push_back ({ old->name, static_cast<int> (dropped) });
            note_scheduler_clear (scheduler.get(), static_cast<std::uint32_t> (index), 0.0);
        }
    exchange (std::move (next));
    return changed;
}

juce::String StudioPlayer::reloadPatch (const juce::String& name)
{
    const auto describe = [&]() -> std::optional<std::pair<StudioDescription::Track, double>> {
        const std::scoped_lock lock (controlMutex);
        const auto index = indexOf (name);
        if (index < 0)
            return std::nullopt;
        const auto& track = *current().slots[static_cast<std::size_t> (index)];
        return std::pair { StudioDescription::Track { track.name, track.patch, track.describedLevel }, rate };
    };
    const auto described = describe();
    if (! described.has_value())
        return unknownTrack (name);
    // Without the mutex, as loading may take long and nothing that plays waits for it.
    const auto track = std::make_shared<Track> (described->first, described->second);

    const std::scoped_lock lock (controlMutex);
    const auto index = indexOf (name);
    if (index < 0)
        return unknownTrack (name);
    if (! juce::exactlyEqual (track->rate, rate))
        track->makeReady (rate); // another sound card has come meanwhile
    if (const auto error = track->error(); error.isNotEmpty())
        return error;
    const auto& old = current().slots[static_cast<std::size_t> (index)];
    track->level = old->level.load();
    track->gain.setCurrentAndTargetValue (track->level);
    track->isMuted = old->isMuted.load();
    track->planned = old->planned;
    track->goOnFrom (*old);
    auto next = copyOfCurrent();
    next->slots[static_cast<std::size_t> (index)] = track;
    wrongBinding = bind (*next, bindings);
    exchange (std::move (next));
    return {};
}

juce::String StudioPlayer::error() const
{
    const std::scoped_lock lock (controlMutex);
    for (const auto& track : current().slots)
        if (track != nullptr && track->error().isNotEmpty())
            return track->error();
    return wrongBinding.isEmpty() ? wrongBinding : StudioDescription::file + juce::String (": ") + wrongBinding;
}

juce::String StudioPlayer::bindingError() const
{
    const std::scoped_lock lock (controlMutex);
    return wrongBinding;
}

int StudioPlayer::indexOf (const juce::String& name) const
{
    const auto& slots = current().slots;
    const auto found = std::find_if (slots.begin(), slots.end(), [&] (const auto& track) { return track != nullptr && track->name == name; });
    return found == slots.end() ? -1 : static_cast<int> (found - slots.begin());
}

juce::String StudioPlayer::unknownTrack (const juce::String& name) const
{
    return "There is no track \"" + name + "\". The tracks are: " + trackNames().joinIntoString (", ") + ".";
}

void StudioPlayer::prepare (double sampleRate)
{
    const std::scoped_lock lock (controlMutex);
    canRender = true;
    keys.reset (sampleRate);
    if (juce::exactlyEqual (rate, sampleRate))
        return; // all is ready, and goes on
    note_scheduler_set_sample_rate (scheduler.get(), sampleRate);
    rate = sampleRate;
    for (const auto& track : current().slots)
        if (track != nullptr)
        {
            if (track->isReady)
                track->lastValues = track->values();
            track->makeReady (rate);
            track->moveBack (track->lastValues);
        }
}

bool StudioPlayer::play()
{
    const std::scoped_lock lock (controlMutex);
    return note_scheduler_play (scheduler.get());
}

bool StudioPlayer::stop()
{
    const std::scoped_lock lock (controlMutex);
    for (const auto& track : current().slots)
        if (track != nullptr)
            track->planned.clear();
    return note_scheduler_stop (scheduler.get());
}

bool StudioPlayer::setTempo (double beatsPerMinute)
{
    const std::scoped_lock lock (controlMutex);
    if (! note_scheduler_set_tempo (scheduler.get(), beatsPerMinute))
        return false;
    tempo = beatsPerMinute;
    return true;
}

bool StudioPlayer::takeBack (const juce::String& track, double fromBeat)
{
    const std::scoped_lock lock (controlMutex);
    const auto index = indexOf (track);
    if (index < 0 && track.isNotEmpty())
        return false;
    for (std::size_t slot = 0; slot < current().slots.size(); ++slot)
        if (const auto& planned = current().slots[slot]; planned != nullptr && (index < 0 || slot == static_cast<std::size_t> (index)))
            planned->planned.erase (std::remove_if (planned->planned.begin(), planned->planned.end(), [&] (double at) { return at >= fromBeat; }),
                                    planned->planned.end());
    return note_scheduler_clear (scheduler.get(), index < 0 ? note_scheduler::allTracks : static_cast<std::uint32_t> (index), fromBeat);
}

double StudioPlayer::beatsPerMinute() const
{
    const std::scoped_lock lock (controlMutex);
    return tempo > 0.0 ? tempo : startTempo;
}

double StudioPlayer::beatsIn (double seconds) const
{
    return seconds * beatsPerMinute() / 60.0;
}

note_scheduler::Status StudioPlayer::status() const
{
    const std::scoped_lock lock (controlMutex);
    return note_scheduler_status (scheduler.get());
}

std::uint32_t StudioPlayer::numberOfMidi (const PlannedEvent& planned)
{
    const std::scoped_lock lock (outputNamesMutex);
    auto found = std::find (outputNames.begin(), outputNames.end(), planned.track);
    if (found == outputNames.end())
    {
        if (outputNames.size() == mostOutputs - 1) // the last number would make one that stands for none
            return note_scheduler::allTracks;
        found = outputNames.insert (found, planned.track);
    }
    const auto& [status, first, second] = planned.bytes;
    return static_cast<std::uint32_t> (found - outputNames.begin()) << 24 | juce::ByteOrder::makeInt (second, first, status, 0);
}

void StudioPlayer::sendMidi (std::uint32_t number, int frame) noexcept
{
    const auto space = waitingMidi.write (1);
    if (space.blockSize1 + space.blockSize2 > 0)
        dueMidi[static_cast<std::size_t> (space.blockSize1 > 0 ? space.startIndex1 : space.startIndex2)] = { number, blockBegan + frame * 1000.0 / rate };
}

std::vector<SentMidi> StudioPlayer::takeMidi()
{
    std::vector<SentMidi> taken;
    if (waitingMidi.getNumReady() == 0)
        return taken;
    const std::scoped_lock lock (outputNamesMutex);
    waitingMidi.read (waitingMidi.getNumReady()).forEach ([&] (int index) {
        const auto& [number, time] = dueMidi[static_cast<std::size_t> (index)];
        taken.push_back ({ outputNames[number >> 24], messageOf (number), time });
    });
    return taken;
}

juce::String StudioPlayer::toSchedulerEvent (const PlannedEvent& planned, note_scheduler::Event& event)
{
    if (planned.kind == PlannedEvent::Kind::midi)
    {
        event = { note_scheduler::EventKind::change, midiTrack, planned.beat, 0.0, numberOfMidi (planned), 0.0f };
        return event.number == note_scheduler::allTracks ? juce::String ("Too many MIDI outputs are named.") : juce::String();
    }
    const auto index = indexOf (planned.track);
    if (index < 0)
        return unknownTrack (planned.track);
    event = { note_scheduler::EventKind::note, static_cast<std::uint32_t> (index), planned.beat, planned.length,
              static_cast<std::uint32_t> (planned.note), planned.value };
    if (planned.kind == PlannedEvent::Kind::change)
    {
        auto& track = *current().slots[static_cast<std::size_t> (index)];
        if (const auto reason = track.processor.controlError (planned.control, planned.value); reason.isNotEmpty())
            return "Track \"" + track.name + "\": " + reason;
        event.kind = note_scheduler::EventKind::change;
        event.number = track.numberOf (planned.control);
    }
    return {};
}

juce::StringArray StudioPlayer::schedule (const std::vector<PlannedEvent>& events)
{
    const std::scoped_lock lock (controlMutex);
    juce::StringArray refused;
    for (const auto& planned : events)
    {
        note_scheduler::Event event;
        auto reason = toSchedulerEvent (planned, event);
        if (reason.isEmpty() && note_scheduler_schedule (scheduler.get(), &event, 1) == 0)
            reason = "An event at beat " + juce::String (planned.beat) + " was refused. A beat is 0 or later, a note is 0 to 127 "
                     "with a velocity above 0 and up to 1 and a length above 0, and no more than "
                     + juce::String (note_scheduler::capacity) + " events wait or sound at once.";
        if (reason.isNotEmpty())
            refused.add (reason);
        else if (event.track != midiTrack)
            current().slots[event.track]->planned.push_back (planned.beat);
    }
    // What has been played is no longer planned.
    const auto beat = note_scheduler_status (scheduler.get()).position;
    for (const auto& track : current().slots)
        if (track != nullptr)
            track->planned.erase (std::remove_if (track->planned.begin(), track->planned.end(), [beat] (double at) { return at < beat; }), track->planned.end());
    return refused;
}

juce::String StudioPlayer::setLevel (const juce::String& name, float level)
{
    const std::scoped_lock lock (controlMutex);
    const auto index = indexOf (name);
    if (index < 0)
        return unknownTrack (name);
    if (! (level >= 0.0f && level <= 1.0f))
        return "A track's level is from 0 to 1, not " + juce::String (level) + ".";
    current().slots[static_cast<std::size_t> (index)]->level = level;
    return {};
}

float StudioPlayer::level (const juce::String& name) const
{
    const std::scoped_lock lock (controlMutex);
    const auto index = indexOf (name);
    return index < 0 ? 0.0f : current().slots[static_cast<std::size_t> (index)]->level.load();
}

bool StudioPlayer::isMuted (const juce::String& name) const
{
    const std::scoped_lock lock (controlMutex);
    const auto index = indexOf (name);
    return index >= 0 && current().slots[static_cast<std::size_t> (index)]->isMuted;
}

std::vector<StudioPlayer::Bound> StudioPlayer::takeBound()
{
    const std::scoped_lock lock (controlMutex);
    std::vector<Bound> taken;
    const auto waiting = waitingBound.read (waitingBound.getNumReady());
    waiting.forEach ([&] (int at) {
        const auto& action = bound[static_cast<std::size_t> (at)];
        taken.push_back ({ action.kind, action.kind == BindingActionKind::value ? valueNames[action.number] : juce::String(), action.value });
    });
    return taken;
}

juce::String StudioPlayer::setControl (const juce::String& name, const juce::String& control, float value)
{
    const std::scoped_lock lock (controlMutex); // one thread at a time adds to what waits
    const auto index = indexOf (name);
    if (index < 0)
        return unknownTrack (name);
    auto& track = *current().slots[static_cast<std::size_t> (index)];
    if (const auto reason = track.processor.controlError (control, value); reason.isNotEmpty())
        return "Track \"" + track.name + "\": " + reason;
    const auto space = waitingMoves.write (1);
    if (space.blockSize1 + space.blockSize2 == 0)
        return "Too many controls were moved at once.";
    moves[static_cast<std::size_t> (space.blockSize1 > 0 ? space.startIndex1 : space.startIndex2)]
        = { static_cast<std::size_t> (index), track.numberOf (control), value };
    return {};
}

void StudioPlayer::applyMoves() noexcept
{
    const auto waiting = waitingMoves.read (waitingMoves.getNumReady());
    waiting.forEach ([this] (int at) {
        const auto& move = moves[static_cast<std::size_t> (at)];
        // A track or a control that came with a set of tracks the next block plays is none yet.
        if (auto* track = move.track < playing->slots.size() ? playing->slots[move.track].get() : nullptr; track != nullptr && move.control < track->controls.size())
        {
            track->move (static_cast<std::uint32_t> (move.control), move.value, 0);
            note_scheduler_take_over (scheduler.get(), static_cast<std::uint32_t> (move.track), static_cast<std::uint32_t> (move.control), note_scheduler::allFrames);
        }
    });
}

std::vector<std::pair<juce::String, float>> StudioPlayer::controlValues (const juce::String& name) const
{
    const std::scoped_lock lock (controlMutex);
    const auto index = indexOf (name);
    return index < 0 ? std::vector<std::pair<juce::String, float>>() : current().slots[static_cast<std::size_t> (index)]->values();
}

juce::StringArray StudioPlayer::trackNames() const
{
    const std::scoped_lock lock (controlMutex);
    juce::StringArray names;
    for (const auto& track : current().slots)
        if (track != nullptr)
            names.add (track->name);
    return names;
}

void StudioPlayer::playKey (const juce::MidiMessage& message)
{
    if (message.getRawDataSize() > longestKey)
        return; // it is for the script alone
    // A key is down before its message is there, and up only after, so that the callback never takes one for dropped.
    if (message.isNoteOn())
        keysDown[wordOf (message)] |= bitOf (message);
    keys.addMessageToQueue (message);
    if (message.isNoteOff())
        keysDown[wordOf (message)] &= ~bitOf (message);
}

void StudioPlayer::takeKeys (int frames) noexcept
{
    Keys down, started {};
    std::copy (keysDown.begin(), keysDown.end(), down.begin());
    keyMidi.clear();
    keys.removeNextBlockOfMessages (keyMidi, frames);
    for (const auto taken : keyMidi)
        if (const auto message = taken.getMessage(); message.isNoteOnOrOff())
        {
            auto& played = keysPlayed[wordOf (message)];
            played = message.isNoteOn() ? played | bitOf (message) : played & ~bitOf (message);
            if (message.isNoteOn())
                started[wordOf (message)] |= bitOf (message);
        }
    for (std::size_t word = 0; word < keysPlayed.size(); ++word)
        if (const auto dropped = keysPlayed[word] & ~down[word] & ~started[word]; dropped != 0)
        {
            for (int bit = 0; bit < notesPerWord; ++bit)
                if ((dropped >> bit & 1) != 0)
                    keyMidi.addEvent (juce::MidiMessage::noteOff (static_cast<int> (word) / 2 + 1, static_cast<int> (word) % 2 * notesPerWord + bit), 0);
            keysPlayed[word] &= ~dropped;
        }
}

void StudioPlayer::give (const note_scheduler::Output& event, int start) noexcept
{
    using Kind = note_scheduler::OutputKind;
    if (event.kind == Kind::fadeOver)
    {
        isFadeOver = true;
        return;
    }
    if (event.track == midiTrack)
        return sendMidi (event.number, start + static_cast<int> (event.frame));
    if (event.track >= playing->slots.size() || playing->slots[event.track] == nullptr)
        return; // it was removed, or comes with the next block
    auto& track = *playing->slots[event.track];
    if ((event.kind == Kind::change || event.kind == Kind::rampEnd) && event.number >= track.controls.size())
        return; // as does this control
    const auto frame = static_cast<int> (event.frame);
    switch (event.kind)
    {
        case Kind::noteStart:
            startNote (track.midi, event.number, event.value, frame);
            break;
        case Kind::noteEnd:
            track.midi.addEvent (juce::MidiMessage::noteOff (noteChannel, static_cast<int> (event.number)), frame);
            break;
        case Kind::change:
            track.move (event.number, event.value, frame, static_cast<int> (event.rampFrames));
            break;
        case Kind::rampEnd:
            track.processor.endRampAt (track.controls[event.number], frame);
            break;
        case Kind::fadeOver:
            break;
    }
}

void StudioPlayer::report (const note_scheduler::Output& event, int start) const
{
    using Kind = note_scheduler::OutputKind;
    if (event.kind == Kind::fadeOver)
        return;
    if (event.track == midiTrack)
    {
        const auto message = messageOf (event.number);
        juce::Array<juce::var> bytes;
        for (int index = 0; index < message.getRawDataSize(); ++index)
            bytes.add (message.getRawData()[index]);
        const std::scoped_lock lock (outputNamesMutex);
        return listener->eventHappened ({ "midi", outputNames[event.number >> 24], start + static_cast<int> (event.frame), 0, {}, {}, 0, bytes });
    }
    if (event.track >= playing->slots.size() || playing->slots[event.track] == nullptr)
        return;
    const auto& track = *playing->slots[event.track];
    const auto isNote = event.kind == Kind::noteStart || event.kind == Kind::noteEnd;
    const auto isMove = event.kind == Kind::change;
    listener->eventHappened ({ event.kind == Kind::noteStart ? "note" : event.kind == Kind::noteEnd ? "noteEnd" : isMove ? "change" : "rampEnd",
                               track.name, start + static_cast<int> (event.frame), isNote ? static_cast<int> (event.number) : 0,
                               isNote ? juce::String() : track.controls[event.number],
                               event.kind == Kind::noteStart || isMove ? std::optional<float> (event.value) : std::nullopt,
                               isMove ? static_cast<int> (event.rampFrames) : 0 });
}

void StudioPlayer::render (juce::AudioBuffer<float>& output) noexcept
{
    blockBegan = juce::Time::getMillisecondCounterHiRes();
    const auto* before = std::exchange (playing, newest.load());
    inUse = playing;
    output.clear();
    isNewSet = before != playing;
    for (int start = 0; start < output.getNumSamples(); start += longestPart)
        renderPart (output, start, juce::jmin (longestPart, output.getNumSamples() - start));
    ++blocks;
}

void StudioPlayer::renderPart (juce::AudioBuffer<float>& output, int start, int frames) noexcept
{
    for (const auto& track : playing->slots)
        if (track != nullptr)
            track->midi.clear();
    applyMoves();
    if (isNewSet)
        note_scheduler_repeat_ramps (scheduler.get()); // for a track whose patch has been made anew
    std::size_t count = 0;
    const auto* events = note_scheduler_render (scheduler.get(), levels.data(), static_cast<std::uint32_t> (frames), &count);
    for (std::size_t index = 0; index < count; ++index)
    {
        give (events[index], start);
        if (listener != nullptr)
            report (events[index], start);
    }
    if (std::exchange (isNewSet, false))
        for (const auto& [track, note] : playing->toEnd)
            if (playing->slots[track] != nullptr)
                playing->slots[track]->midi.addEvent (juce::MidiMessage::noteOff (noteChannel, note), 0);
    playKeysAndBindings (frames);
    for (std::size_t index = 0; index < playing->slots.size(); ++index)
        if (playing->slots[index] != nullptr)
            mix (index, output, start, frames);
    // Only now, as a patch does it at the start of a block, and this one has the end of the fade in it.
    if (std::exchange (isFadeOver, false))
        for (const auto& track : playing->slots)
            if (track != nullptr)
                track->processor.reset();
}

void StudioPlayer::playKeysAndBindings (int frames) noexcept
{
    takeKeys (frames);
    std::size_t heard = 0;
    const auto canBeBound = [&] (const auto& message) { return message.numBytes <= 3 && heard < keysHeard.size(); };
    for (const auto message : keyMidi)
        if (canBeBound (message))
        {
            auto& key = keysHeard[heard++] = { static_cast<std::uint32_t> (message.samplePosition), {}, false };
            std::copy_n (message.data, message.numBytes, key.bytes);
        }
    const auto clock = note_scheduler_clock (scheduler.get());
    actions = studio_bindings_render (playing->bindings.get(), keysHeard.data(), heard, { static_cast<std::uint32_t> (frames), clock.beat, clock.beatsPerFrame },
                                      [] (void* set, std::uint32_t script, float* value) {
                                          const auto& shape = static_cast<const Tracks*> (set)->shapes[script];
                                          return shape.script != nullptr && dandrum_script_shape (shape.script.get(), value);
                                      },
                                      const_cast<Tracks*> (playing), &actionCount);
    for (std::size_t index = 0; index < actionCount; ++index)
        carryOut (actions[index]);
    const auto sendTo = [this] (int slot, const auto& message) {
        if (slot >= 0 && playing->slots[static_cast<std::size_t> (slot)] != nullptr)
            playing->slots[static_cast<std::size_t> (slot)]->midi.addEvent (message.data, message.numBytes, message.samplePosition);
    };
    heard = 0;
    for (const auto metadata : keyMidi)
    {
        const auto isBound = canBeBound (metadata) && keysHeard[heard++].isBound;
        const auto message = metadata.getMessage();
        auto to = isBound ? noSlot : playing->live;
        if (message.isNoteOnOrOff())
        {
            // A note ends where it began, also when another track is the live one by then, or a binding has the key.
            auto& began = keySlots[numberOf (message)];
            if (const auto before = std::exchange (began, message.isNoteOn() ? static_cast<std::int16_t> (to) : noSlot); before != noSlot)
            {
                if (message.isNoteOff())
                    to = before;
                else if (before != to)
                {
                    const auto end = juce::MidiMessage::noteOff (message.getChannel(), message.getNoteNumber());
                    sendTo (before, juce::MidiMessageMetadata { end.getRawData(), end.getRawDataSize(), metadata.samplePosition });
                }
            }
        }
        sendTo (to, metadata);
    }
}

void StudioPlayer::carryOut (const BindingAction& action) noexcept
{
    using Kind = BindingActionKind;
    const auto frame = static_cast<int> (action.frame);
    auto* track = action.track < playing->slots.size() ? playing->slots[action.track].get() : nullptr;
    switch (action.kind)
    {
        case Kind::control:
            if (track != nullptr)
            {
                track->move (action.number, action.value, frame);
                note_scheduler_take_over (scheduler.get(), action.track, action.number, action.frame);
            }
            break;
        case Kind::noteStart:
            if (track != nullptr)
                startNote (track->midi, action.number, action.value, frame);
            break;
        case Kind::noteEnd:
            if (track != nullptr)
                track->midi.addEvent (juce::MidiMessage::noteOff (noteChannel, static_cast<int> (action.number)), frame);
            break;
        case Kind::level:
        case Kind::mute:
            break; // `mix` does it, on its frame
        case Kind::value:
        case Kind::play:
        case Kind::stop:
        case Kind::tempo:
            if (const auto space = waitingBound.write (1); space.blockSize1 + space.blockSize2 > 0)
                bound[static_cast<std::size_t> (space.blockSize1 > 0 ? space.startIndex1 : space.startIndex2)] = action;
            break;
    }
}

void StudioPlayer::mix (std::size_t index, juce::AudioBuffer<float>& output, int start, int frames) noexcept
{
    auto& track = *playing->slots[index];
    juce::AudioBuffer<float> audio (track.audio.getArrayOfWritePointers(), track.audio.getNumChannels(), frames);
    audio.clear();
    if (track.isReady)
        track.processor.processBlock (audio, track.midi);
    track.gain.setTargetValue (track.level);
    bool isMuted = track.isMuted;
    std::size_t next = 0;
    for (int frame = 0; frame < frames; ++frame)
    {
        for (; next < actionCount && static_cast<int> (actions[next].frame) <= frame; ++next)
        {
            if (actions[next].track != index)
                continue;
            if (actions[next].kind == BindingActionKind::level)
                track.gain.setTargetValue (track.level = actions[next].value);
            else if (actions[next].kind == BindingActionKind::mute)
                track.isMuted = isMuted = actions[next].value > 0.0f;
        }
        const auto gain = isMuted ? 0.0f : levels[static_cast<std::size_t> (frame)];
        const auto level = track.gain.getNextValue();
        for (int channel = 0; channel < juce::jmin (outputChannels, output.getNumChannels()); ++channel)
        {
            const auto sample = audio.getSample (channel, frame) * level * gain;
            audio.setSample (channel, frame, sample);
            output.addSample (channel, start + frame, sample);
        }
    }
    if (listener != nullptr)
        listener->trackPlayed (index, audio);
}

void StudioPlayer::audioDeviceIOCallbackWithContext (const float* const*, int, float* const* outputs, int outputCount, int frames,
                                                     const juce::AudioIODeviceCallbackContext&)
{
    juce::AudioBuffer<float> output (outputs, outputCount, frames);
    render (output);
}

void StudioPlayer::audioDeviceAboutToStart (juce::AudioIODevice* device)
{
    prepare (device->getCurrentSampleRate());
}

void StudioPlayer::audioDeviceStopped()
{
    const std::scoped_lock lock (controlMutex);
    canRender = false;
    sets.back()->toEnd = copyOfCurrent()->toEnd; // what has been ended is not ended again
    inUse = playing = nullptr; // so that what is saved meanwhile is not kept for it
}
} // namespace studio_host
