#include "StudioPlayer.h"

namespace studio_host
{
namespace
{
constexpr double startRate = 48000.0;
constexpr double startTempo = 120.0; // the scheduler's
constexpr int noteChannel = 1;
constexpr double levelGlideSeconds = 0.01; // as a knob's
// Every output the scheduler can give one block, each with a note message and what MidiBuffer keeps beside it.
constexpr std::size_t midiBytes = 2 * note_scheduler::capacity * 9;
constexpr std::size_t keyBytes = 4096;
constexpr std::size_t mostControls = 1024; // of one track, over all versions of its patch
} // namespace

struct StudioPlayer::Track
{
    Track (const StudioDescription::Track& described)
        : name (described.name), patch (described.patch), describedLevel (described.level), level (described.level), processor (patch_player::PatchPlayerProcessor::Kind::instrument)
    {
        controls.reserve (mostControls); // it never moves, as the audio thread reads it
        midi.ensureSize (midiBytes + keyBytes);
        processor.setAutoReload (false); // the studio's own watcher sees to it
        processor.openFile (described.patch);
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
    float describedLevel; // in `studio.yaml`
    std::vector<double> planned; // the beats of events that may wait
    std::atomic<float> level;
    patch_player::PatchPlayerProcessor processor;
    std::vector<juce::String> controls; // the scheduler's queue hands a new name over to the audio thread

    // Audio thread only.
    juce::SmoothedValue<float> gain;
    juce::AudioBuffer<float> audio;
    juce::MidiBuffer midi;
};

StudioPlayer::StudioPlayer (const StudioDescription& studio)
    : scheduler (nullptr, &note_scheduler_destroy), levels (static_cast<std::size_t> (longestPart))
{
    auto first = std::make_unique<Tracks>();
    for (const auto& track : studio.tracks)
    {
        first->slots.push_back (std::make_shared<Track> (track));
        if (track.name == studio.live)
            first->live = static_cast<int> (first->slots.size()) - 1;
    }
    exchange (std::move (first));
    keyMidi.ensureSize (keyBytes);
    keys.ensureStorageAllocated (keyBytes);
    prepare (startRate);
}

StudioPlayer::~StudioPlayer() = default;

void StudioPlayer::exchange (std::unique_ptr<Tracks> next)
{
    // One that the callback may have taken up since is newer than the one it says it plays, so it is kept.
    const auto used = std::find_if (sets.begin(), sets.end(), [this] (const auto& set) { return set.get() == inUse.load(); });
    if (used != sets.end())
        sets.erase (sets.begin(), used);
    sets.push_back (std::move (next));
    newest = sets.back().get();
}

juce::String StudioPlayer::prepareTrack (Track& track) const
{
    auto& processor = track.processor;
    processor.setRateAndBufferSizeDetails (rate, longestPart);
    processor.prepareToPlay (rate, longestPart);
    track.audio.setSize (juce::jmax (processor.getTotalNumInputChannels(), processor.getTotalNumOutputChannels()), longestPart);
    track.gain.reset (rate, levelGlideSeconds);
    track.gain.setCurrentAndTargetValue (track.level);
    return track.error();
}

StudioPlayer::Changed StudioPlayer::setTracks (const StudioDescription& studio)
{
    const std::scoped_lock lock (controlMutex);
    Changed changed;
    auto next = std::make_unique<Tracks>();
    next->slots.resize (current().slots.size());
    for (const auto& described : studio.tracks)
    {
        const auto index = indexOf (described.name);
        auto track = index < 0 ? nullptr : current().slots[static_cast<std::size_t> (index)];
        if (track == nullptr || track->patch != described.patch)
        {
            const auto old = std::exchange (track, std::make_shared<Track> (described));
            if (old != nullptr)
            {
                track->controls = old->controls; // what is scheduled names them by their numbers
                track->planned = old->planned;
            }
            if (changed.error = prepareTrack (*track); changed.error.isNotEmpty())
                return changed;
        }
        if (index < 0)
            next->slots.push_back (track);
        else
            next->slots[static_cast<std::size_t> (index)] = track;
        if (described.name == studio.live)
            next->live = index < 0 ? static_cast<int> (next->slots.size()) - 1 : index;
    }
    // Nothing is refused from here on.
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
    const std::scoped_lock lock (controlMutex);
    const auto index = indexOf (name);
    if (index < 0)
        return unknownTrack (name);
    const auto& old = current().slots[static_cast<std::size_t> (index)];
    const auto track = std::make_shared<Track> (StudioDescription::Track { old->name, old->patch, old->describedLevel });
    track->level = old->level.load();
    track->planned = old->planned;
    track->controls = old->controls;
    if (const auto error = prepareTrack (*track); error.isNotEmpty())
        return error;
    for (const auto& [control, value] : controlValues (name))
        if (std::find (old->controls.begin(), old->controls.end(), control) != old->controls.end() && track->processor.controlError (control, value).isEmpty())
            track->processor.setControlAt (control, value, 0); // nothing plays it yet
    auto next = std::make_unique<Tracks> (current());
    next->slots[static_cast<std::size_t> (index)] = track;
    exchange (std::move (next));
    return {};
}

juce::String StudioPlayer::error() const
{
    const std::scoped_lock lock (controlMutex);
    for (const auto& track : current().slots)
        if (track != nullptr && track->error().isNotEmpty())
            return track->error();
    return {};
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
    if (! juce::exactlyEqual (rate, sampleRate))
    {
        scheduler.reset (note_scheduler_create (sampleRate));
        if (tempo > 0.0)
            note_scheduler_set_tempo (scheduler.get(), tempo);
    }
    rate = sampleRate;
    keys.reset (sampleRate);
    for (const auto& track : current().slots)
        if (track != nullptr)
            prepareTrack (*track);
}

bool StudioPlayer::play()
{
    const std::scoped_lock lock (controlMutex);
    return note_scheduler_play (scheduler.get());
}

bool StudioPlayer::stop()
{
    const std::scoped_lock lock (controlMutex);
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

juce::String StudioPlayer::toSchedulerEvent (const PlannedEvent& planned, note_scheduler::Event& event)
{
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
        else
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
        if (const auto& track = playing->slots[move.track]; track != nullptr)
            track->processor.setControlAt (track->controls[move.control], move.value, 0);
    });
}

std::vector<std::pair<juce::String, float>> StudioPlayer::controlValues (const juce::String& name) const
{
    const std::scoped_lock lock (controlMutex);
    std::vector<std::pair<juce::String, float>> values;
    const auto index = indexOf (name);
    if (index < 0)
        return values;
    const auto& processor = current().slots[static_cast<std::size_t> (index)]->processor;
    const auto inputs = processor.surface().controlInputs;
    for (std::size_t input = 0; input < inputs.size(); ++input)
        values.emplace_back (inputs[input].name, processor.controlInputValue (input));
    return values;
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
    keys.addMessageToQueue (message);
}

void StudioPlayer::give (const note_scheduler::Output& event) noexcept
{
    using Kind = note_scheduler::OutputKind;
    if (event.kind == Kind::fadeOver)
    {
        for (const auto& track : playing->slots)
            if (track != nullptr)
                track->processor.reset(); // at the start of its next block; the rest of this one is silent
        return;
    }
    if (playing->slots[event.track] == nullptr)
        return; // it was removed
    auto& track = *playing->slots[event.track];
    const auto frame = static_cast<int> (event.frame);
    switch (event.kind)
    {
        case Kind::noteStart:
            // Even the softest note is one: MIDI takes a velocity of 0 for a note's end.
            track.midi.addEvent (juce::MidiMessage::noteOn (noteChannel, static_cast<int> (event.number),
                                                            juce::jmax (juce::uint8 { 1 }, juce::MidiMessage::floatValueToMidiByte (event.value))),
                                 frame);
            break;
        case Kind::noteEnd:
            track.midi.addEvent (juce::MidiMessage::noteOff (noteChannel, static_cast<int> (event.number)), frame);
            break;
        case Kind::change:
            track.processor.setControlAt (track.controls[event.number], event.value, frame, static_cast<int> (event.rampFrames));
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
    if (event.kind == Kind::fadeOver || playing->slots[event.track] == nullptr)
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
    playing = newest.load();
    inUse = playing;
    output.clear();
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
    std::size_t count = 0;
    const auto* events = note_scheduler_render (scheduler.get(), levels.data(), static_cast<std::uint32_t> (frames), &count);
    for (std::size_t index = 0; index < count; ++index)
    {
        give (events[index]);
        if (listener != nullptr)
            report (events[index], start);
    }
    keyMidi.clear();
    keys.removeNextBlockOfMessages (keyMidi, frames);
    if (playing->live >= 0)
        playing->slots[static_cast<std::size_t> (playing->live)]->midi.addEvents (keyMidi, 0, frames, 0);

    for (std::size_t index = 0; index < playing->slots.size(); ++index)
    {
        const auto& track = playing->slots[index];
        if (track == nullptr)
            continue;
        juce::AudioBuffer<float> audio (track->audio.getArrayOfWritePointers(), track->audio.getNumChannels(), frames);
        audio.clear();
        track->processor.processBlock (audio, track->midi);
        track->gain.setTargetValue (track->level);
        for (int frame = 0; frame < frames; ++frame)
        {
            const auto gain = track->gain.getNextValue() * levels[static_cast<std::size_t> (frame)];
            for (int channel = 0; channel < juce::jmin (outputChannels, output.getNumChannels()); ++channel)
            {
                const auto sample = audio.getSample (channel, frame) * gain;
                audio.setSample (channel, frame, sample);
                output.addSample (channel, start + frame, sample);
            }
        }
        if (listener != nullptr)
            listener->trackPlayed (index, audio);
    }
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
} // namespace studio_host
