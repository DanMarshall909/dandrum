#pragma once

#include <array>
#include <atomic>
#include <memory>
#include <mutex>
#include <optional>
#include <utility>
#include <vector>

#include <juce_audio_utils/juce_audio_utils.h>

#include "PatchPlayerProcessor.h"
#include "StudioBindings.h"
#include "StudioDescription.h"

namespace studio_host
{
/// Something a studio wants to happen on a beat counted from Play.
struct PlannedEvent
{
    enum class Kind { note, change };
    Kind kind;
    juce::String track;
    double beat;
    double length;        // in beats; above 0 for a note, and 0 for a change that is no ramp
    int note;
    juce::String control; // of a change, as the track's patch names it
    float value;          // a velocity above 0 and up to 1, or the value the control moves to
};

/// Something that a track did, as a render lists it.
struct PlayedEvent
{
    const char* kind;
    juce::String track;
    int frame;                  // of its block
    int note;
    juce::String control;       // empty for a note
    std::optional<float> value; // a velocity, or where the control moves to
    int rampFrames;
};

/// Plays the tracks of a studio: each one's patch, what is scheduled for it on its exact frame, and the live track's
/// keys, mixed by their levels. The calls are for any thread but the audio callback's.
class StudioPlayer final : public juce::AudioIODeviceCallback
{
public:
    explicit StudioPlayer (const StudioDescription& studio);
    ~StudioPlayer() override;

    /// Why a patch could not be loaded, or nothing. The studio is not to be played then.
    juce::String error() const;

    bool play();
    /// Fades out over half a second and then silences every track.
    bool stop();
    bool setTempo (double beatsPerMinute);
    /// Takes back what waits on a track, or on all with an empty name, from a beat on.
    bool takeBack (const juce::String& track, double fromBeat);
    /// Plans events, and answers for each one that was refused why it was.
    juce::StringArray schedule (const std::vector<PlannedEvent>& events);
    /// Why the level was refused, or nothing.
    juce::String setLevel (const juce::String& track, float level);
    float level (const juce::String& track) const;
    /// Moves a control of a track's patch in the next block, as a knob does. Gives why it was refused, or nothing.
    juce::String setControl (const juce::String& track, const juce::String& control, float value);
    /// What each control of a track's patch is at, by its name.
    std::vector<std::pair<juce::String, float>> controlValues (const juce::String& track) const;
    juce::StringArray trackNames() const;
    double beatsPerMinute() const;
    note_scheduler::Status status() const;
    /// How many blocks have been played. What is asked for is done once two more have been.
    std::uint64_t blocksPlayed() const noexcept { return blocks.load(); }
    double beatsIn (double seconds) const;

    /// Gives the live track a message from a MIDI input, to be heard in the next block.
    void playKey (const juce::MidiMessage& message);

    /// Told of everything that is played, on the thread that renders. For a render, as it may take its time.
    struct Listener
    {
        virtual ~Listener() = default;
        virtual void trackPlayed (std::size_t track, const juce::AudioBuffer<float>& audio) = 0; // after its level
        virtual void eventHappened (const PlayedEvent& event) = 0;
    };
    /// Call it while nothing is rendered.
    void setListener (Listener* toTell) { listener = toTell; }

    void prepare (double sampleRate);
    void render (juce::AudioBuffer<float>& output) noexcept;

    void audioDeviceIOCallbackWithContext (const float* const* inputs, int inputCount, float* const* outputs, int outputCount,
                                           int frames, const juce::AudioIODeviceCallbackContext& context) override;
    void audioDeviceAboutToStart (juce::AudioIODevice* device) override;
    void audioDeviceStopped() override {}

    static constexpr int outputChannels = 2;
    /// Longer blocks are played in parts of this length.
    static constexpr int longestPart = 1024;

private:
    struct Track;
    using Scheduler = std::unique_ptr<NoteScheduler, decltype (&note_scheduler_destroy)>;

    int indexOf (const juce::String& track) const;
    juce::String unknownTrack (const juce::String& track) const;
    juce::String toSchedulerEvent (const PlannedEvent& planned, note_scheduler::Event& event);
    void renderPart (juce::AudioBuffer<float>& output, int start, int frames) noexcept;
    void give (const note_scheduler::Output& event) noexcept;
    void applyMoves() noexcept;
    void report (const note_scheduler::Output& event, int start) const;

    std::vector<std::unique_ptr<Track>> tracks;
    int liveTrack = -1;
    mutable std::mutex controlMutex; // the scheduler is called from one thread at a time
    Scheduler scheduler;
    double rate = 0.0, tempo = 0.0;
    std::vector<float> levels;
    std::atomic<std::uint64_t> blocks { 0 };
    /// A control that is moved now and not on a beat.
    struct Move
    {
        std::size_t track;
        std::uint32_t control; // its number, as in the scheduler's events
        float value;
    };
    static constexpr int mostMoves = 1024; // that wait for one block
    juce::AbstractFifo waitingMoves { mostMoves };
    std::array<Move, mostMoves> moves {};
    juce::MidiMessageCollector keys;
    juce::MidiBuffer keyMidi;
    Listener* listener = nullptr;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (StudioPlayer)
};
} // namespace studio_host
