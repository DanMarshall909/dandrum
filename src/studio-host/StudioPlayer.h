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
    enum class Kind { note, change, midi };
    Kind kind;
    juce::String track;   // or the MIDI output that a message is for
    double beat;
    double length;        // in beats; above 0 for a note, and 0 for a change that is no ramp
    int note;
    juce::String control; // of a change, as the track's patch names it
    float value;          // a velocity above 0 and up to 1, or the value the control moves to
    std::array<juce::uint8, 3> bytes {}; // of a MIDI message, which is no longer than this
};

/// A MIDI message on its way to an output.
struct SentMidi
{
    juce::String output;
    juce::MidiMessage message;
    double time; // when it is due, as juce::Time::getMillisecondCounterHiRes() counts
};

/// Something that a track did, as a render lists it.
struct PlayedEvent
{
    const char* kind;
    juce::String track;         // or the output of a MIDI message
    int frame;                  // of its block
    int note;
    juce::String control;       // empty for a note
    std::optional<float> value; // a velocity, or where the control moves to
    int rampFrames;
    juce::var bytes {};         // of a MIDI message
};

/// Plays the tracks of a studio: each one's patch, what is scheduled for it on its exact frame, and the live track's
/// keys, mixed by their levels. The calls are for any thread but the audio callback's.
class StudioPlayer final : public juce::AudioIODeviceCallback
{
public:
    /// Makes the patches ready for a sample rate, as one with samples may be played at no other.
    explicit StudioPlayer (const StudioDescription& studio, double sampleRate = 48000.0);
    ~StudioPlayer() override;

    /// What came of a change to the tracks.
    struct Changed
    {
        juce::String error; // why nothing was changed, or nothing
        struct Removed
        {
            juce::String track;
            int eventsDropped;
        };
        std::vector<Removed> removed;
    };
    /// Plays the tracks of a changed `studio.yaml` from the next block on. One that is still there with the same patch
    /// plays on untouched.
    Changed setTracks (const StudioDescription& studio);
    /// Plays a track's patch as it is in its file now, from the next block on. Its notes and tails are cut; what is
    /// scheduled for it and where its controls were moved to are kept. Gives why it was refused, when the old one plays
    /// on. A binding to a control that it no longer has does nothing; see `bindingError`.
    juce::String reloadPatch (const juce::String& track);

    /// Shapes with an engine script of the bindings as it is in its file now, from the next block on. Gives why it was
    /// refused, when the old one goes on. A file that shapes nothing is none of its business.
    juce::String reloadScript (const juce::File& file);
    bool isScript (const juce::File& file) const;
    /// What went wrong in the engine scripts of patches and bindings since the last call. The sound goes on.
    juce::StringArray takeProblems() const;
    /// Why each track is silent whose patch the sound card's rate does not suit.
    juce::StringArray silentTracks() const;

    /// Which binding is to a control that its track's patch does not have, with those it has, or nothing.
    juce::String bindingError() const;
    /// Why a patch could not be loaded or a binding cannot work, or nothing. The studio is not to be played then.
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
    /// Whether a binding mutes the track now.
    bool isMuted (const juce::String& track) const;
    /// What bindings did that is not the player's own to do: it is the transport's, or the script's to know.
    struct Bound
    {
        BindingActionKind kind; // value, play, stop or tempo
        juce::String name;      // of a value
        float value;
    };
    std::vector<Bound> takeBound();
    /// The planned MIDI messages whose frames have been played since the last call, for one thread to ask for.
    std::vector<SentMidi> takeMidi();
    double beatsPerMinute() const;
    note_scheduler::Status status() const;
    /// How many blocks have been played. What is asked for is done once two more have been.
    std::uint64_t blocksPlayed() const noexcept { return blocks.load(); }
    double beatsIn (double seconds) const;

    /// Gives bindings, or else the live track, a message from a MIDI input, to take effect in the next block.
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

    /// What plays goes on where it was, at another rate if need be. Only while nothing is rendered.
    void prepare (double sampleRate);
    void render (juce::AudioBuffer<float>& output) noexcept;

    void audioDeviceIOCallbackWithContext (const float* const* inputs, int inputCount, float* const* outputs, int outputCount,
                                           int frames, const juce::AudioIODeviceCallbackContext& context) override;
    void audioDeviceAboutToStart (juce::AudioIODevice* device) override;
    void audioDeviceStopped() override;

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
    void give (const note_scheduler::Output& event, int start) noexcept;
    std::uint32_t numberOfMidi (const PlannedEvent& planned);
    void sendMidi (std::uint32_t number, int frame) noexcept;
    void applyMoves() noexcept;
    void takeKeys (int frames) noexcept;
    void playKeysAndBindings (int frames) noexcept;
    void carryOut (const BindingAction& action) noexcept;
    void mix (std::size_t index, juce::AudioBuffer<float>& output, int start, int frames) noexcept;
    void report (const note_scheduler::Output& event, int start) const;

    /// The tracks by the numbers the scheduler knows them by. A number is never given to another track, so that what
    /// still comes for a removed one reaches nothing.
    struct Tracks
    {
        std::vector<std::shared_ptr<Track>> slots; // empty where a track was removed
        int live = -1;
        std::shared_ptr<StudioBindings> bindings;
        struct Shape
        {
            juce::File file;
            juce::String use;                      // the binding it is in and its place there
            juce::String source;
            std::shared_ptr<DandrumScript> script;
        };
        std::vector<Shape> shapes; // the scripts of the bindings, by the numbers those have for them
        struct Held
        {
            std::size_t track;
            int note;
        };
        std::vector<Held> toEnd; // notes that a binding may have started and no longer ends
    };
    /// Makes the bindings ready that a set of tracks plays with. Gives which one cannot work, and lets it do nothing.
    juce::String bind (Tracks& set, const juce::var& next);
    /// Makes the scripts ready that the bindings of a set shape with. One that is as it was goes on with what it
    /// remembers. Gives why one cannot run, or nothing.
    juce::String makeShapes (Tracks& set, const juce::var& next, const juce::File& folder) const;
    juce::String makeShape (Tracks::Shape& shape) const;
    const Tracks& current() const { return *sets.back(); } // with the control mutex held
    /// A copy to change. Notes that the audio callback was given to end, and has ended, are not in it.
    std::unique_ptr<Tracks> copyOfCurrent() const;
    void exchange (std::unique_ptr<Tracks> next);

    mutable std::recursive_mutex controlMutex; // over all but the audio callback's own
    // The newest is the current one. The audio callback takes it up at the start of a block, and those before the one
    // it plays are freed by the next change.
    std::vector<std::unique_ptr<Tracks>> sets;
    std::atomic<const Tracks*> newest { nullptr }, inUse { nullptr };
    const Tracks* playing = nullptr; // audio callback only
    bool isNewSet = false, isFadeOver = false; // as well
    bool canRender = false;          // whether the audio callback may be running
    Scheduler scheduler;
    double rate, tempo = 0.0;
    std::vector<float> levels;
    std::atomic<std::uint64_t> blocks { 0 };
    /// A control that is moved now and not on a beat.
    struct Move
    {
        std::size_t track; // its number
        std::uint32_t control; // its number, as in the scheduler's events
        float value;
    };
    static constexpr int mostMoves = 1024; // that wait for one block
    juce::AbstractFifo waitingMoves { mostMoves };
    std::array<Move, mostMoves> moves {};
    // What the scheduler knows of a planned MIDI message: a change on a track that no patch plays. The number of the
    // control holds the message, its output's number first and then its three bytes.
    static constexpr std::uint32_t midiTrack = note_scheduler::allTracks - 1;
    static constexpr std::size_t mostOutputs = 256;
    mutable std::mutex outputNamesMutex; // its own, as a message that is due does not wait for a patch to load
    std::vector<juce::String> outputNames;
    struct DueMidi
    {
        std::uint32_t number;
        double time;
    };
    juce::AbstractFifo waitingMidi { mostMoves };
    std::array<DueMidi, mostMoves> dueMidi {};
    double blockBegan = 0.0; // in milliseconds, for the audio callback only
    juce::MidiMessageCollector keys;
    juce::MidiBuffer keyMidi;
    /// A bit for each note of each channel: whether its key is down, and whether the audio callback has played it. The
    /// queue drops what waits for long, as while a sound card is changed, and a key let go then must not sound for ever.
    using Keys = std::array<std::uint64_t, 32>;
    std::array<std::atomic<std::uint64_t>, 32> keysDown {};
    Keys keysPlayed {}; // the audio callback's
    static constexpr std::int16_t noSlot = -1;
    std::array<std::int16_t, 2048> keySlots; // the track that plays each key as a live one, as well
    Listener* listener = nullptr;

    juce::var bindings; // of the current set
    juce::String wrongBinding;
    std::vector<juce::String> valueNames; // by the numbers that the actions of bindings have for them
    static constexpr int mostKeys = 1024; // in one block that bindings are asked about
    std::array<BindingMidi, mostKeys> keysHeard {};
    // What bindings do in this block, which stays theirs until the next one.
    const BindingAction* actions = nullptr;
    std::size_t actionCount = 0;
    juce::AbstractFifo waitingBound { mostMoves };
    std::array<BindingAction, mostMoves> bound {};

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (StudioPlayer)
};
} // namespace studio_host
