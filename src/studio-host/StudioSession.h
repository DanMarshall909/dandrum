#pragma once

#include <condition_variable>
#include <functional>
#include <map>
#include <memory>
#include <mutex>
#include <set>

#include <juce_audio_utils/juce_audio_utils.h>

#include "LookAhead.h"
#include "StudioBindings.h"
#include "StudioPlayer.h"
#include "StudioSongs.h"

namespace studio_host
{
/// The API's `Devices` where there are none but MIDI outputs of these names.
juce::var noDevices (const juce::StringArray& midiOutputs);

/// What a studio is served with, which is not the studio's own.
struct StudioRuntime
{
    juce::String node;  // the program, by its path or its name
    juce::File folder;  // Dandrum's web/studio-runtime
    juce::File cache;   // what it keeps between runs, outside the studio
    int hookLimit = 2000; // how long a hook of the script has to answer, in milliseconds
    double sampleRate = 48000.0; // of the sound card, or what is rendered
    bool isRender = false; // nothing but what asks for blocks sets the pace, and no pages are served
};

/// One studio that is open: its tracks, and its script in a Node program beside the host. It keeps what the script
/// plays scheduled ahead of the playhead, and does what the script asks. Any thread but the audio callback's may call it.
class StudioSession final : private juce::Thread
{
public:
    /// Given each thing that a musician or their agent should know. Called from several threads, one at a time.
    using Log = std::function<void (const juce::String&)>;
    /// The answer of a hook, or why there is none.
    struct Answer
    {
        juce::var result;
        juce::String error;
    };
    using Answered = std::function<void (const Answer&)>;

    StudioSession (const StudioDescription& studio, StudioRuntime runtime, Log log);
    ~StudioSession() override;

    /// Starts the script. Gives why it could not be, when the tracks can still be played by keys.
    juce::String start();
    /// Waits until the script has loaded or was refused and pages are served. False if that takes too long.
    bool waitUntilReady (int milliseconds);
    /// The address that the name of a page is added to, once the session is ready.
    juce::String pages() const;
    /// The windows of `studio.yaml` as it was last applied.
    std::vector<StudioDescription::Window> windows() const;

    /// Why what is heard is not what the script means, or nothing: it could not run, or a hook failed.
    juce::String failure() const;

    /// Plays from beat 0, once the script has answered for the first beats.
    void play();
    void stop();
    /// Why the tempo was refused, or nothing.
    juce::String setTempo (double beatsPerMinute);
    /// Takes back what the script answered from a beat on, for one track or with an empty name for all.
    void retake (double fromBeat, const juce::String& track);

    /// Opens a song, which the script is told. What it then answers takes the place of what was to come.
    void openSong (const juce::String& name);

    /// What only the host's app can do.
    struct App
    {
        std::function<juce::var()> devices;                                  // as the API's `Devices`
        std::function<juce::String (const juce::String& page)> openWindow; // why it was not opened, or nothing
        std::function<void (const std::vector<StudioDescription::Window>&)> windowsChanged;
        /// Sends a message when it is due. Gives why it cannot, or nothing. Called from several threads.
        std::function<juce::String (const SentMidi&)> sendMidi;
    };
    /// Call it before `start`.
    void setApp (App toUse) { app = std::move (toUse); }
    /// Tells the script that `App::devices` has changed.
    void devicesChanged();

    /// Applies what was saved in the studio's folder, given by paths within it, while it plays. A file with a mistake
    /// is not applied: the log and every window say what is wrong until it is put right, and what worked plays on.
    void apply (const juce::StringArray& changed);

    /// Calls a hook of the script. `answered` is called once, from a thread of the session's, and may be empty.
    void call (const juce::String& hook, const juce::var& arguments, Answered answered);
    /// A message came from a MIDI input: the live track plays it, and the script is told.
    void receive (const juce::String& input, const juce::MidiMessage& message);

    /// Waits until all that can be asked of the script by now has been answered. False if that takes too long.
    bool waitUntilAhead (int milliseconds);

    StudioPlayer& player() noexcept { return tracks; }

    /// How far past the playhead is kept scheduled.
    static constexpr double aheadSeconds = 0.25;
    /// What starts sooner than this may have started by the time it would be taken back.
    static constexpr double settledSeconds = 0.05;

private:
    enum class Transport { stopped, starting, playing };
    using Process = std::unique_ptr<StudioProcess, decltype (&studio_process_end)>;
    using Recorder = std::unique_ptr<StudioRecorder, decltype (&studio_recorder_end)>;
    using Lock = std::unique_lock<std::recursive_mutex>;

    void run() override;
    void hear (const char* line);
    void hearMessage (const juce::var& message);
    void carryOut (const juce::String& name, const juce::var& arguments);
    void lookAhead();
    void takeAnswer (std::uint64_t id, const Answer& answer);
    void startPlaying();
    double playhead() const;
    /// Tells the log and every window of something that went wrong.
    void tell (const juce::String& message);
    /// The same of something that `failure` gives.
    void fail (const juce::String& message);
    void applyDescription();
    /// Tells the script and every page of the song that is now open.
    void followSong();
    void applyPatches (const juce::StringArray& changed);
    /// Whether a file is the patch of a track.
    bool isPatch (const juce::String& file) const;
    bool hasMistake (const juce::String& file) const;
    /// Says that a file was applied or, with what is wrong with it, that it was not.
    void settle (const juce::String& file, const juce::String& mistake);
    void showProblems();
    void showState();
    void followBindings();
    void send (const SentMidi& midi);
    /// Tells the script what came from MIDI inputs, in its order.
    void handOverMidi();
    /// Tells of what went wrong in engine scripts, each thing once until something is applied.
    void followScripts();
    /// Tells of what there is to know of the studio's history.
    void followRecorder();
    void tellOfLateEvents (const note_scheduler::Status& status);
    bool write (const juce::var& message);

    /// Hands on what the tracks' player sends, whatever the session is busy with.
    struct MidiSender final : juce::Thread
    {
        explicit MidiSender (StudioSession& sessionToSend) : juce::Thread ("Studio MIDI out"), session (sessionToSend) {}
        void run() override;
        StudioSession& session;
    };

    StudioPlayer tracks;
    const StudioRuntime runtime;
    const juce::File folder;
    const Log log;
    App app;

    std::mutex applying; // one save after another
    std::mutex arrivedMutex;
    std::vector<juce::var> arrived; // from MIDI inputs, until the script is told
    mutable std::recursive_mutex mutex; // over all below
    std::condition_variable_any changed;
    StudioDescription studio; // as it was last applied
    std::map<juce::String, juce::String> mistakes; // of saved files that are not applied, by their paths
    std::map<juce::String, float> values; // that bindings have given the script, by their names
    juce::StringArray silent; // why tracks are, as long as they are
    std::set<juce::String> scriptProblems; // that were told of
    std::set<juce::String> missingOutputs; // as well, until a device comes or goes
    StudioSongs songs;
    LookAhead look;
    Transport transport = Transport::stopped;
    std::uint64_t startedAtBlock = 0, lateEvents = 0;
    bool isReady = false, hasScript = false, isEnding = false;
    juce::String pagesAddress, lastTold, lastShown, firstFailure;
    std::map<juce::int64, Answered> awaited;
    juce::int64 lastCall = 0;
    MidiSender midiSender { *this };
    Recorder recorder; // null in a render, which leaves no trace
    Process process; // last, as it is heard from until it has ended

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (StudioSession)
};
} // namespace studio_host
