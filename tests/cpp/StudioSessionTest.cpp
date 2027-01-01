// Studios whose scripts run in a real Node program, heard through their tracks.
#include <atomic>
#include <set>
#include <thread>

#include <fcntl.h>
#include <sys/stat.h>
#include <unistd.h>

#include "ScaffoldedStudio.h"
#include "StudioSession.h"
#include "StudioWatcher.h"

namespace
{
using namespace studio_host;
using namespace studio_checks;

constexpr int patience = 10000;
constexpr int hookLimit = 400;
constexpr int block = 480;

const juce::String imports = "import { studio, host, newSong, openSong, play, readData, retake, save, sendMidi, setLevel, setTempo, stop, writeData } from '@dandrum/studio';\n";
/// A half-beat note on every whole beat, worked out from the beats alone.
const juce::String everyBeat = R"(
const beats = ({ from, to }) => { const all = []; for (let beat = Math.ceil(from); beat < to; beat++) all.push(beat); return all; };
const bass = beat => ({ track: 'bass', beat, note: 60, velocity: 1, length: 0.5 });
/// What `events` gives for a whole beat, of which some may fall in the next span.
const within = ({ from, to }, events) => beats({ from: Math.floor(from), to }).flatMap(events).filter(({ beat }) => beat >= from && beat < to);
)";

/// What `dandrum-studio <words>` prints, or an empty text if it refuses.
juce::String command (const juce::StringArray& words)
{
    std::vector<const char*> texts;
    for (const auto& word : words)
        texts.push_back (word.toRawUTF8());
    const auto [isError, text] = studio_command (texts.data(), texts.size());
    const auto printed = juce::String::fromUTF8 (text);
    studio_text_free (text);
    return isError ? juce::String() : printed;
}

/// A studio with a script, open and ready.
struct Open
{
    explicit Open (const juce::String& script, const juce::StringArray& bindings = {}, const std::map<juce::String, juce::String>& files = {})
    {
        for (const auto& [name, text] : files)
            studio.write (name, text);
        studio.bind (bindings);
        studio.write ("script/main.ts", imports + everyBeat + script);
        start();
    }
    /// A studio that is there already, with a MIDI output.
    explicit Open (const juce::File& other) : folder (other) { start(); }

    void start()
    {
        makeRepository (folder);
        begin();
    }
    void begin()
    {
        session = std::make_unique<StudioSession> (std::get<StudioDescription> (readStudio (folder)),
                                                   StudioRuntime { DANDRUM_NODE, juce::File (DANDRUM_STUDIO_RUNTIME), cache, hookLimit },
                                                   [this] (const auto& line) { const std::scoped_lock lock (mutex); log.add (line); });
        session->player().prepare (sampleRate);
        session->setApp ({ [] {
                              auto* devices = new juce::DynamicObject;
                              devices->setProperty ("midiOutputs", juce::Array<juce::var> { lights });
                              return juce::var (devices);
                          }, {}, {}, [this] (const auto& midi) {
                              const std::scoped_lock lock (mutex);
                              if (midi.output != lights)
                                  return ++refused, "There is no MIDI output \"" + midi.output + "\" to send to.";
                              sent.push_back (midi);
                              return juce::String();
                          } });
        const auto refusal = session->start();
        require (refusal.isEmpty(), refusal);
        require (session->waitUntilReady (patience), "the studio is ready");
    }
    ~Open()
    {
        watcher.reset();
        session.reset();
        cache.deleteRecursively();
    }

    void play()
    {
        session->play();
        require (session->waitUntilAhead (patience), "the first beats are answered: " + told());
    }

    /// What is heard of the next `frames`, with the script given the time it needs before each block.
    std::vector<float> hear (int frames)
    {
        std::vector<float> heard;
        for (int start = 0; start < frames; start += block)
        {
            require (session->waitUntilAhead (patience), "the script answers: " + told());
            const auto part = listen (session->player(), juce::jmin (block, frames - start), block);
            heard.insert (heard.end(), part.begin(), part.end());
        }
        return heard;
    }

    /// What is heard in as long as it takes to play, as from a sound card, whatever the script does.
    std::vector<float> hearInTime (int frames)
    {
        std::vector<float> heard;
        const auto began = juce::Time::getMillisecondCounterHiRes();
        for (int start = 0; start < frames; start += block)
        {
            while (juce::Time::getMillisecondCounterHiRes() < began + start * 1000.0 / sampleRate)
                juce::Thread::sleep (1);
            const auto part = listen (session->player(), juce::jmin (block, frames - start), block);
            heard.insert (heard.end(), part.begin(), part.end());
        }
        return heard;
    }

    juce::var call (const juce::String& hook, const juce::Array<juce::var>& arguments)
    {
        juce::WaitableEvent done;
        StudioSession::Answer answer;
        session->call (hook, arguments, [&] (const auto& given) { answer = given; done.signal(); });
        require (done.wait (patience), hook + " is answered");
        return answer.error.isEmpty() ? answer.result : juce::var ("error: " + answer.error);
    }

    /// Gives a message as an input does.
    void press (const juce::MidiMessage& message)
    {
        session->receive ("Pads", message.withTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001));
    }

    /// Why each snapshot was made, newest first.
    juce::StringArray timeline() const
    {
        juce::StringArray reasons;
        reasons.addLines (gitOf (folder, "log --first-parent --format=%s refs/studio/timeline/main"));
        return reasons;
    }
    void waitForSnapshots (int count) const
    {
        for (int waited = 0; waited < patience && timeline().size() < count; waited += 20)
            juce::Thread::sleep (20);
        require (timeline().size() == count, juce::String (count) + " snapshots, and not: " + timeline().joinIntoString (" | "));
    }
    juce::String told() const { const std::scoped_lock lock (mutex); return log.joinIntoString ("\n"); }
    void waitToBeTold (const juce::String& part) const
    {
        for (int waited = 0; waited < patience; waited += 5)
        {
            if (told().contains (part))
                return;
            juce::Thread::sleep (5);
        }
        require (false, "\"" + part + "\" is told, and not only: " + told());
    }

    Studio studio;
    const juce::File folder = studio.folder;
    const juce::File cache = newFolder ("studio-cache-");
    mutable std::mutex mutex;
    juce::StringArray log;
    static inline const juce::String lights = "Launchpad"; // the one MIDI output there is
    std::vector<SentMidi> sent;
    int refused = 0;
    /// Applies what is saved from now on, as the host does.
    void watch()
    {
        watcher = std::make_unique<StudioWatcher> (studio.folder, [this] (const auto& changed) { session->apply (changed); });
    }
    /// Saves a file while the studio plays in time, and gives what is heard until a second later.
    std::vector<float> save (const juce::String& file, const juce::String& text, const juce::String& told, double beats = 2.0)
    {
        studio.write (file, text);
        const auto heard = hearInTime (static_cast<int> (beats * beat));
        require (this->told().contains (told), "within that time it says \"" + told + "\", and not only: " + this->told());
        return heard;
    }

    std::unique_ptr<StudioSession> session;
    std::unique_ptr<StudioWatcher> watcher;
};

/// The frames on which the sound starts.
std::vector<int> starts (const std::vector<float>& heard)
{
    std::vector<int> found;
    for (std::size_t frame = 0; frame < heard.size(); ++frame)
        if (heard[frame] > 0.01f && (frame == 0 || heard[frame - 1] <= 0.01f))
            found.push_back (static_cast<int> (frame));
    return found;
}

void requireStarts (const std::vector<float>& heard, const std::vector<int>& expected, const juce::String& reason)
{
    juce::String found;
    for (const auto frame : starts (heard))
        found << frame << " ";
    require (starts (heard) == expected, reason + ", heard at " + found);
}

void aNoteOnEveryBeat()
{
    Open open ("export default studio({ span: s => beats(s).map(bass) });");
    open.play();
    const auto heard = open.hear (8 * beat);
    requireStarts (heard, { 0, beat, 2 * beat, 3 * beat, 4 * beat, 5 * beat, 6 * beat, 7 * beat }, "each on its frame");
    requireNear (heard[beat / 4], bassLevel, "once: two would be twice as loud");
    require (open.session->player().status().lateNotes == 0, "none is late");
    require (open.told().isEmpty(), open.told());
}

void aScriptWithOneHookIsToldNothingElse()
{
    Open open ("export default studio({ span: s => beats(s).map(bass) });");
    open.play();
    open.press (juce::MidiMessage::noteOn (1, 64, 1.0f)); // only now, as a key is dropped if nothing plays for long after it
    requireNear (open.hear (beat)[beat / 4], bassLevel + drumLevel, "its events happen, and the key sounds");
    require (open.told().isEmpty(), open.told());
}

void aSlowScriptIsNotHeard()
{
    Open open (R"(const wait = ms => { const end = performance.now() + ms; while (performance.now() < end); };
export default studio({ span: s => { if (s.from > 0) wait(100); return beats(s).map(bass); } });)");
    open.play();
    requireStarts (open.hearInTime (4 * beat), { 0, beat, 2 * beat, 3 * beat }, "every event is on its frame");
    require (open.session->player().status().lateNotes == 0, "none is late");
}

void aVerySlowScriptIsLateAndGoesOn()
{
    Open open (R"(const wait = ms => { const end = performance.now() + ms; while (performance.now() < end); };
let waited = false;
export default studio({ span: s => { if (s.from > 0 && !waited) { waited = true; wait(380); } return beats(s).map(bass); } });)");
    open.play();
    open.hearInTime (beat / 2);
    // The sound card runs on while the script waits: two and a half beats in no time.
    listen (open.session->player(), 2 * beat, block);
    const auto heard = open.hear (4 * beat);
    const auto late = open.session->player().status().lateNotes;
    require (late >= 1 && late <= 2, "the missed notes are counted: " + juce::String (late));
    open.waitToBeTold (late == 1 ? "1 event was late" : "2 events were late");
    const auto found = starts (heard);
    // This began at beat 2.5, so the whole beats are half a beat in.
    require (! found.empty() && found.front() < block, "a late one sounds at once");
    require (std::find (found.begin(), found.end(), 3 * beat + beat / 2) != found.end(), "later ones are on their frame");
}

void aHookThatFailsIsNamedAndTheOthersGoOn()
{
    Open open (R"(export default studio({ span: s => beats(s).map(bass),
  requests: { toggle: () => { throw new Error('no such step'); } } });)");
    open.play();
    open.hear (beat);
    require (open.call ("request", { juce::var ("toggle"), 3 }).toString().contains ("no such step"), "the caller is told");
    open.waitToBeTold ("The hook \"request\" failed: script/main.ts:");
    requireStarts (open.hear (2 * beat), { 0, beat }, "the span hook's events go on");
}

void aStepIsTurnedOn()
{
    Open open (R"(let on = false;
export default studio({
  span: s => beats(s).filter(beat => beat % 4 === 0 || (on && beat % 4 === 3)).map(bass),
  requests: { turnOn: () => { on = true; retake(0); } },
});)");
    open.play();
    requireStarts (open.hear (2 * beat + beat / 2), { 0 }, "one note in the bar");
    open.call ("request", { "turnOn", {} });
    // From beat 2.5: the step on beat 3 is further off than the look-ahead.
    requireStarts (open.hear (6 * beat), { beat / 2, beat + beat / 2, 4 * beat + beat / 2, 5 * beat + beat / 2 }, "3, 4, 7 and 8, each once");
    require (open.session->player().status().lateNotes == 0, "none is late");
}

void oneTrackIsTakenBackAndTheOtherKeepsItsNotes()
{
    Open open (R"(let on = true; let asked = 0;
export default studio({
  span: s => { asked++; return beats(s).flatMap(beat => [...(on ? [bass(beat)] : []), { ...bass(beat), track: 'drums' }]); },
  requests: { off: () => { on = false; retake(0, 'bass'); } },
});)");
    open.play();
    requireNear (open.hear (beat)[beat / 4], bassLevel + drumLevel, "both");
    open.call ("request", { "off", {} });
    const auto heard = open.hear (3 * beat);
    for (const auto at : { beat + beat / 4, 2 * beat + beat / 4 })
        requireNear (heard[static_cast<std::size_t> (at)], drumLevel, "the drums alone, each once, at " + juce::String (at));
}

void anEndlessLoopIsEndedAndKeysWorkMeanwhile()
{
    Open open (R"(export default studio({ span: s => beats(s).map(bass), requests: { hang: () => { for (;;); } } });)");
    open.play();
    open.hear (beat / 2);
    open.session->call ("request", juce::Array<juce::var> { "hang", {} }, {});
    open.session->receive ("Keys", juce::MidiMessage::noteOn (1, 64, 1.0f).withTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001));
    const auto heard = open.hearInTime (beat);
    requireNear (heard[beat / 4], drumLevel, "a key plays while the script hangs");
    open.waitToBeTold ("did not answer within 400 ms");
    open.waitToBeTold ("The script was started again");
    requireNear (open.hear (2 * beat + beat / 4).back(), drumLevel, "the key is still held, between two beats");
    const auto after = open.hear (4 * beat);
    require (*std::max_element (after.begin(), after.end()) > bassLevel, "the script plays again");
}

void playPressedAgainStartsAgain()
{
    Open open ("export default studio({ span: s => beats(s).filter(beat => beat === 1).map(bass) });");
    open.play();
    requireStarts (open.hear (beat / 2), {}, "not yet");
    open.play();
    requireStarts (open.hear (3 * beat), { beat }, "from beat 0 again, and nothing of the run before");
}

void theScriptDrivesTheTransport()
{
    Open open (R"(export default studio({ span: s => beats(s).map(bass),
  requests: { go: () => { setTempo(60); setLevel('bass', 0.5); play(); }, halt: () => stop(), wrong: () => { setTempo(5); setLevel('base', 1); } } });)");
    open.call ("request", { "go", {} });
    require (open.session->waitUntilAhead (patience), "it plays");
    const auto heard = open.hear (3 * beat);
    requireStarts (heard, { 0, 2 * beat }, "a beat is a second");
    requireNear (heard[beat / 2], bassLevel / 2, "at half the level");
    open.call ("request", { "halt", {} });
    listen (open.session->player(), beat + block, block);
    require (! open.session->player().status().isPlaying, "it has stopped");
    open.call ("request", { "wrong", {} });
    open.waitToBeTold ("from 20 to 300");
    open.waitToBeTold ("bass, drums");
}

void whatCannotBePlayedIsTold()
{
    Open open (R"(export default studio({ span: s => s.from > 0 ? [] : [bass(0), { ...bass(0), track: 'base' }, { ...bass(90) },
  { track: 'bass', beat: 0, control: 'cutoff', value: 1 }, { track: 'bass', beat: 0, note: 60 }, { beat: 0 }, 7] });)");
    open.play();
    requireNear (open.hear (beat)[beat / 4], bassLevel, "the good one plays");
    for (const auto* part : { "\"base\". The tracks are: bass, drums", "at beat 90, which is left out", "no control \"cutoff\". It has: level",
                              "A note has a note, a velocity and a length", "An event has a track, a beat", "gave 7" })
        open.waitToBeTold (part);
}

void aStudioWhoseScriptIsWrongStillPlaysKeys()
{
    Open open ("export default studio({ spam: 1 });");
    open.waitToBeTold ("The script cannot run");
    open.play();
    open.session->receive ("Keys", juce::MidiMessage::noteOn (1, 64, 1.0f).withTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001));
    juce::Thread::sleep (20);
    requireNear (open.hear (beat).back(), drumLevel, "the live track sounds");
}

void withoutNodeItSaysWhatIsMissing()
{
    const Studio studio;
    StudioSession session (std::get<StudioDescription> (readStudio (studio.folder)),
                           { "no-such-node", juce::File (DANDRUM_STUDIO_RUNTIME), studio.folder, hookLimit }, [] (const auto&) {});
    const auto reason = session.start();
    require (reason.contains ("need Node") && reason.contains ("no-such-node") && reason.contains ("dandrum-studio check"), reason);
}
/// The drums hold one note throughout, so that any gap is heard.
const juce::String heldDrums = "const drums = s => s.from > 0 ? [] : [{ track: 'drums', beat: 0, note: 36, velocity: 1, length: 64 }];\n";

void requireNoGap (const std::vector<float>& heard)
{
    require (*std::min_element (heard.begin(), heard.end()) > drumLevel - 1.0e-4f, "the held note on the other track has no gap");
}

void aPatchIsSaved()
{
    Open open (heldDrums + "export default studio({ span: s => [...drums(s), ...beats(s).map(bass)] });");
    open.watch();
    open.play();
    open.hearInTime (beat);
    const auto heard = open.save ("patches/bass.yaml", steady (0.2f), "patches/bass.yaml was applied");
    requireNoGap (heard);
    requireNear (heard[beat / 4], bassLevel + drumLevel, "the old sound until then");
    const auto after = open.hear (2 * beat);
    requireNoGap (after);
    for (const auto at : { beat / 4, beat + beat / 4 })
        requireNear (after[static_cast<std::size_t> (at)], 0.2 + drumLevel, "the new sound on every beat");
    require (open.session->player().status().lateNotes == 0, "none is late");
}

void aMovedControlIsKept()
{
    Open open ("export default studio({ span: s => beats(s).map(bass), start: () => {} });");
    open.watch();
    require (open.session->player().setControl ("bass", "level", 0.3f).isEmpty(), "it is moved");
    open.play();
    open.hear (beat);
    open.save ("patches/bass.yaml", steady (0.2f), "patches/bass.yaml was applied");
    requireNear (open.hear (beat)[beat / 4], 0.3, "where the musician left it, and not the patch's default");
}

void theScriptIsSaved()
{
    Open open (heldDrums + "export default studio({ span: s => [...drums(s), ...beats(s).map(bass)] });");
    open.watch();
    open.play();
    open.hearInTime (beat);
    auto heard = open.save ("script/main.ts", imports + everyBeat + R"(
export default studio({ span: ({ from, to }) => beats({ from: from - 0.75, to: to - 0.75 }).map(beat => bass(beat + 0.75)) });)",
                            "script/main.ts was applied");
    requireNoGap (heard);
    const auto after = open.hear (2 * beat);
    heard.insert (heard.end(), after.begin(), after.end());
    juce::Array<double> found; // the beats, counted from when it was saved
    for (std::size_t frame = 1; frame < heard.size(); ++frame)
        if (heard[frame] > bassLevel && heard[frame - 1] < bassLevel)
            found.add (static_cast<double> (frame) / beat);
    auto isNew = false;
    juce::String shown;
    for (int at = 0; at < found.size(); ++at)
    {
        shown << found[at] << " ";
        const auto part = found[at] - std::floor (found[at]);
        require (juce::approximatelyEqual (part, 0.75) || (! isNew && juce::approximatelyEqual (part, 0.0)), "never both, and not back: " + shown);
        isNew = isNew || part > 0.5;
        require (at == 0 || found[at] - found[at - 1] < 2.0, "never neither: " + shown);
    }
    require (isNew, "the new pattern plays: " + shown);
}

void aTrackIsAddedAndRemoved()
{
    Open open (heldDrums + R"(export default studio({ span: s => [...drums(s), ...beats(s).map(beat => ({ ...bass(beat), track: 'lead' })),
  ...beats({ from: s.from * 16, to: s.to * 16 }).map(beat => ({ ...bass(beat / 16), length: 0.01, velocity: 0.01 }))] });)");
    open.watch();
    open.play();
    open.hearInTime (beat);
    require (open.told().contains ("no track \"lead\""), "it is not there yet");
    open.studio.write ("patches/lead.yaml", steady (0.05f));
    const auto lead = juce::String ("  - { name: lead, patch: patches/lead.yaml }\n");
    requireNoGap (open.save ("studio.yaml", Studio::yaml + lead, "studio.yaml was applied"));
    const auto with = open.hear (beat);
    require (with[beat / 4] > drumLevel + 0.04f, "the new track plays what the script gives for it");
    requireNoGap (open.save ("studio.yaml", (Studio::yaml + lead).replace ("  - { name: bass, patch: patches/bass.yaml }\n", ""), "Track \"bass\" was removed, and "));
    const auto line = open.told().fromFirstOccurrenceOf ("was removed, and ", false, false);
    require (line.getIntValue() > 0 && line.contains ("events that waited for it dropped"), "how many it had waiting: " + line);
    requireNoGap (open.hear (beat));
}

void aSavedMistake()
{
    Open open ("export default studio({ span: s => beats(s).map(bass) });");
    open.watch();
    open.play();
    open.hearInTime (beat);
    open.save ("script/main.ts", "export default studio({\n  span: s => [\n", "Not applied: script/main.ts:");
    open.save ("patches/bass.yaml", "modules: 3\n", "Not applied: patches/bass.yaml");
    open.save ("studio.yaml", Studio::yaml + "windos: []\n", "windos");
    requireStarts (open.hear (2 * beat), { 0, beat }, "the events go on");
    open.save ("script/main.ts", imports + everyBeat + "export default studio({ span: s => beats(s).map(bass).slice(0, 0) });", "script/main.ts was applied");
    requireStarts (open.hear (2 * beat), {}, "put right, it is applied");
}

void aScriptThatNeverWorkedIsPutRight()
{
    Open open ("export default studio({");
    open.watch();
    open.play();
    open.hearInTime (beat);
    open.save ("script/main.ts", imports + everyBeat + "export default studio({ span: s => beats(s).map(bass) });", "script/main.ts was applied", 3.0);
    requireStarts (open.hear (2 * beat), { 0, beat }, "it plays from where the playhead is");
    require (open.session->player().status().lateNotes == 0, "and not what has passed");
}

void aBindingWorksWhileTheScriptIsStalled()
{
    Open open ("export default studio({ span: () => [{ track: 'bass', beat: 0, note: 60, velocity: 1, length: 64 }], start: () => { }, requests: { hang: () => { for (;;); } } });",
               { "{ from: { control: 74 }, to: { track: bass, control: level } }", "{ from: { note: 36 }, to: stop }", "{ from: { control: 75 }, to: tempo }" });
    open.play();
    open.hear (beat / 2);
    open.session->call ("request", juce::Array<juce::var> { "hang", {} }, {});
    for (const auto value : { 127, 20 })
    {
        open.press (juce::MidiMessage::controllerEvent (1, 74, value));
        requireNear (open.hearInTime (2 * block).back(), value / 127.0, "the knob is heard at once");
    }
    open.press (juce::MidiMessage::controllerEvent (1, 75, 0));
    open.hearInTime (4 * block);
    requireNear (open.session->player().beatsPerMinute(), note_scheduler::minimumTempo, "the tempo");
    open.press (juce::MidiMessage::noteOn (1, 36, 1.0f));
    open.hearInTime (4 * block);
    require (! open.session->player().status().isPlaying, "and Stop");
    require (! open.told().contains ("started again"), "all that before the script was given up: " + open.told());
}

void engineScriptsPlayWhileTheScriptIsStalled()
{
    Open open ("export default studio({ start: () => { }, requests: { hang: () => { for (;;); } } });");
    open.watch();
    open.play();
    open.save ("patches/drums.yaml", scripted (drumLevel, "if event.note == 61 { loop {} } " + threeNotes), "patches/drums.yaml was applied");
    open.session->call ("request", juce::Array<juce::var> { "hang", {} }, {});
    open.press (juce::MidiMessage::noteOn (1, 60, 1.0f));
    requireNear (open.hearInTime (2 * block).back(), 3 * drumLevel, "one pad gives three notes");
    open.press (juce::MidiMessage::noteOn (1, 61, 1.0f));
    requireNear (open.hearInTime (4 * block).back(), 3 * drumLevel, "they go on");
    open.waitToBeTold ("Track \"drums\": The script 'chord' failed: ");
    require (open.told().contains ("10000"), "with the limit: " + open.told());
    require (! open.told().contains ("started again"), "all that before the script was given up: " + open.told());
}

void aSavedShapeIsApplied()
{
    Open open ("export default studio({ span: () => [{ track: 'bass', beat: 0, note: 60, velocity: 1, length: 64 }] });");
    open.watch();
    open.play();
    open.studio.write ("shapes/turn.rhai", "fn process(ctx) { ctx.control(\"value\", 0.25); }");
    open.studio.bind ({ "{ from: { control: 74 }, through: { script: shapes/turn.rhai }, to: { track: bass, control: level } }" });
    open.hearInTime (2 * beat);
    const auto turned = [&] { open.press (juce::MidiMessage::controllerEvent (1, 74, 9)); return open.hearInTime (4 * block).back(); };
    requireNear (turned(), 0.25, "it shapes: " + open.told());
    open.save ("shapes/turn.rhai", "fn process(ctx) { ctx.control(\"value\", 0.5); }", "shapes/turn.rhai was applied");
    requireNear (turned(), 0.5, "the saved one shapes");
    open.save ("shapes/turn.rhai", "fn process(ctx) {", "Not applied: shapes/turn.rhai: ");
    requireNear (turned(), 0.5, "a mistake leaves it");
}

void aKnobGivesTheScriptAValue()
{
    Open open (R"(import { host } from '@dandrum/studio';
export default studio({
  span: s => host().values.scene === 3 ? beats(s).map(bass) : [],
  value: (name, value) => console.log(`${name} is ${value}`),
});)", { "{ from: { control: 74 }, through: { steps: 4 }, to: { value: scene } }", "{ from: { note: 36 }, to: play }" });
    open.press (juce::MidiMessage::noteOn (1, 36, 1.0f));
    open.hearInTime (beat / 2);
    require (open.session->player().status().isPlaying, "a pad plays");
    requireStarts (open.hear (2 * beat), {}, "the value is not there yet");
    for (const auto value : { 70, 72 }) // both on the third step
        open.press (juce::MidiMessage::controllerEvent (1, 74, value));
    open.hearInTime (beat);
    open.waitToBeTold ("scene is 3");
    require (open.told().indexOf ("scene is 3") == open.told().lastIndexOf ("scene is 3"), "it is told once: " + open.told());
    require (starts (open.hear (2 * beat)).size() == 2, "the script reads 3");
}

void aControlIsRenamed()
{
    const auto to = [] (const juce::String& control) { return "{ from: { control: 74 }, to: { track: bass, control: " + control + " } }"; };
    Open open ("export default studio({ span: s => beats(s).map(beat => ({ ...bass(beat), length: 1 })) });", { to ("level") });
    open.watch();
    open.play();
    open.hearInTime (beat);
    const auto renamed = steady (0.2f).replace ("name: level", "name: volume");
    open.save ("patches/bass.yaml", renamed, "Not applied: studio.yaml: binding 1 is to a control of track \"bass\"");
    requireNear (open.hear (beat)[beat / 4], 0.2, "the patch is applied");
    open.studio.bind ({ to ("volume") });
    open.hearInTime (2 * beat);
    require (open.told().contains ("studio.yaml was applied"), open.told());
    open.press (juce::MidiMessage::controllerEvent (1, 74, 127));
    requireNear (open.hearInTime (beat / 2).back(), 1.0, "the knob turns it");

    open.studio.write ("patches/bass.yaml", steady (0.2f));
    open.studio.bind ({ to ("level") });
    const auto before = open.told().length();
    open.hearInTime (2 * beat);
    const auto both = open.told().substring (before);
    require (both.contains ("studio.yaml was applied") && both.contains ("bass.yaml was applied") && ! both.contains ("Not applied"), "both at once: " + both);
}

/// Plays the steps of the open song, which its data holds as beats.
const juce::String playsSteps = R"(let steps = readData('steps') ?? [];
export default studio({
  span: ({ from, to }) => steps.filter(step => step >= from && step < to).map(bass),
  song: name => { steps = readData('steps') ?? []; },
  data: (name, data) => { steps = data; },
  requests: { open: openSong, make: newSong, write: data => { steps = data; writeData('steps', data); retake(0); }, songs: () => [host().song, ...host().songs] },
});)";
const std::map<juce::String, juce::String> twoSongs { { "songs/verse/steps.yaml", "[0, 1, 2, 3]" }, { "songs/chorus/steps.yaml", "[1.75, 2.5, 3.5]" },
                                                      { StudioSongs::openFile, "verse\n" } };

void anotherSongWhilePlaying()
{
    Open open (playsSteps, {}, twoSongs);
    open.play();
    auto heard = open.hear (beat + beat / 4);
    const auto answer = open.call ("request", { "open", "chorus" });
    require (answer.isVoid(), "it is asked for: " + answer.toString());
    const auto rest = open.hear (3 * beat - beat / 4);
    heard.insert (heard.end(), rest.begin(), rest.end());
    requireStarts (heard, { 0, beat, 7 * beat / 4, 5 * beat / 2, 7 * beat / 2 }, "the second song's steps follow, on their frames and with no gap");
    requireNear (heard[beat + beat / 4 + 10], bassLevel, "the note that sounded goes on");
    require (open.studio.folder.getChildFile (StudioSongs::openFile).loadFileAsString() == "chorus\n", "it is remembered");
    open.call ("request", { "open", "bridge" });
    open.waitToBeTold ("There is no song \"bridge\". The songs are: chorus, verse.");
}

void openedWhereItWasLeft()
{
    Open open (playsSteps, {}, twoSongs);
    open.call ("request", { "open", "chorus" });
    open.call ("request", { "write", juce::Array<juce::var> { 0.5 } });
    open.session.reset();
    open.start();
    require (juce::JSON::toString (open.call ("request", { "songs", {} }), true) == "[\"chorus\", \"chorus\", \"verse\"]", "the same song is open");
    open.play();
    requireStarts (open.hear (4 * beat), { beat / 2 }, "with the changed steps");
}

void aNewSong()
{
    Open open (playsSteps);
    require (juce::JSON::toString (open.call ("request", { "songs", {} }), true) == "[\"first\", \"first\"]", "there is always one");
    open.call ("request", { "write", juce::Array<juce::var> { 0 } });
    open.call ("request", { "make", "late night" });
    open.play();
    requireStarts (open.hear (beat), {}, "it has no steps");
    require (open.studio.folder.getChildFile ("songs/late night").isDirectory() && open.studio.folder.getChildFile ("songs/first/steps.yaml").existsAsFile(), "each has its folder");
    for (const auto& [name, reason] : { std::pair { "first", "already" }, std::pair { "../verse", "that of a folder" }, std::pair { "", "that of a folder" }, std::pair { ".git", "that of a folder" } })
    {
        open.call ("request", { "make", name });
        open.waitToBeTold (reason);
    }
    require (open.call ("request", { "songs", {} })[0] == "late night", "what was refused changes nothing");
    require (! open.studio.folder.getChildFile ("verse").exists(), "nothing is made elsewhere");
}

void dataIsEditedFromOutside()
{
    Open open (playsSteps, {}, twoSongs);
    open.watch();
    open.play();
    open.hearInTime (beat);
    auto heard = open.save ("songs/verse/steps.yaml", "[4.5, 5.5, 6.5]", "songs/verse/steps.yaml was applied", 3.0);
    requireStarts ({ heard.end() - beat, heard.end() }, {}, "the old steps are gone");
    requireStarts (open.hearInTime (3 * beat), { beat / 2, 3 * beat / 2, 5 * beat / 2 }, "and the new ones play");

    open.save ("songs/verse/steps.yaml", "[1, 2", "Not applied: songs/verse/steps.yaml:1:");
    open.call ("request", { "write", juce::Array<juce::var> { 1, 2 } });
    const auto before = open.told().length();
    open.hearInTime (2 * beat);
    require (open.told().substring (before).containsNonWhitespaceChars(), "what the script writes puts the mistake right");
    const auto settled = open.told().length();
    open.call ("request", { "write", juce::Array<juce::var> { 1, 2, 3 } });
    open.hearInTime (2 * beat);
    require (open.told().length() == settled, "the script's own write is not news: " + open.told().substring (settled));

    open.save (StudioSongs::openFile, "chorus", "", 2.0);
    require (open.call ("request", { "songs", {} })[0] == "chorus", "a song chosen from outside is opened");
}

/// Plays in time, and gives when each block began by the clock that MIDI is stamped with: at the earliest and the latest.
std::vector<std::pair<double, double>> playInTime (Open& open, int frames)
{
    std::vector<std::pair<double, double>> blocks;
    for (int start = 0; start < frames; start += block)
    {
        require (open.session->waitUntilAhead (patience), "the script answers");
        const auto began = juce::Time::getMillisecondCounterHiRes();
        listen (open.session->player(), block, block);
        blocks.push_back ({ began, juce::Time::getMillisecondCounterHiRes() });
        juce::Thread::sleep (1);
    }
    juce::Thread::sleep (50);
    return blocks;
}

void aLightFollowsTheStep()
{
    Open open ("export default studio({ span: span => within(span, beat => [bass(beat), { output: 'Launchpad', beat: beat + 0.01, bytes: [0x90, 60 + beat, 127] }, "
               "{ output: 'Launchpad', beat: beat + 0.5, bytes: [0xc0, 5] }]), requests: { send: bytes => sendMidi('Launchpad', bytes) } });");
    open.play();
    const auto blocks = playInTime (open, 4 * beat);
    const std::scoped_lock lock (open.mutex);
    require (open.sent.size() == 8, "a message for each, and not " + juce::String (open.sent.size()) + ": " + open.log.joinIntoString ("\n"));
    for (int index = 0; index < 8; ++index)
    {
        const auto& [output, message, time] = open.sent[static_cast<std::size_t> (index)];
        const auto isNote = index % 2 == 0;
        require (isNote ? message.isNoteOn() && message.getNoteNumber() == 60 + index / 2 : message.isProgramChange() && message.getRawDataSize() == 2, "in their order");
        const auto frame = index / 2 * beat + (isNote ? beat / 100 : beat / 2);
        const auto& [earliest, latest] = blocks[static_cast<std::size_t> (frame / block)];
        const auto within = frame % block * 1000.0 / sampleRate;
        require (time >= earliest + within && time <= latest + within, "message " + juce::String (index) + " is stamped with its frame's time");
    }
}

void theSequencersLightsFollow()
{
    const ScaffoldedStudio made;
    made.takeExample();
    Open open (made.folder);
    open.play();
    constexpr int step = beat / 4, steps = 16;
    const auto blocks = playInTime (open, steps * step);
    {
        const std::scoped_lock lock (open.mutex);
        std::vector<SentMidi> lit;
        for (const auto& sent : open.sent)
            if (sent.message.isNoteOn())
                lit.push_back (sent);
        require (lit.size() == steps, "one light for each step, and not " + juce::String (lit.size()));
        for (int index = 0; index < steps; ++index)
        {
            const auto& [output, message, time] = lit[static_cast<std::size_t> (index)];
            const auto& [earliest, latest] = blocks[static_cast<std::size_t> (index * step / block)];
            const auto within = index * step % block * 1000.0 / sampleRate;
            require (message.getNoteNumber() == (index < 8 ? 81 + index : 63 + index) && time >= earliest + within && time <= latest + within, "the light of step " + juce::String (index + 1) + " on its frame");
        }
        open.sent.clear();
        require (open.log.isEmpty(), open.log.joinIntoString ("\n"));
    }
    open.session->stop();
    const auto toggle = juce::JSON::parse (R"(["toggle", { "row": "snare", "step": 0 }])");
    open.call ("request", *toggle.getArray());
    const std::scoped_lock lock (open.mutex);
    require (open.sent.size() == steps, "Stop puts every light out");
    require (made.folder.getChildFile ("songs/first/song.yaml").loadFileAsString().contains ("snare: x...X"), "a step is kept in the song");
}

void midiAtOnce()
{
    Open open ("export default studio({ requests: { send: bytes => sendMidi('Launchpad', bytes) } });");
    const juce::Array<juce::var> note { 0x90, 60, 127 }, exclusive { 0xf0, 0, 0x20, 0x29, 0xf7 };
    for (const auto& bytes : { note, exclusive })
        open.call ("request", { "send", bytes });
    for (const auto& wrong : { juce::Array<juce::var> { 60, 127 }, { 0x90, 60 }, { 0x90, 60, 200 }, { 0xf0, 1 }, { 0xf7 }, {} })
    {
        open.call ("request", { "send", wrong });
        open.waitToBeTold (juce::JSON::toString (wrong, true) + ", which is not the bytes of one MIDI message");
    }
    const std::scoped_lock lock (open.mutex);
    require (open.sent.size() == 2 && open.sent[0].message.isNoteOn() && open.sent[1].message.isSysEx(), "both kinds are sent, and what is no message is not");
}

void anOutputThatIsNotThere()
{
    Open open ("export default studio({ span: span => within(span, beat => [bass(beat), ...[0, 1, 2, 3].map(at => ({ output: 'Nowhere', beat: beat + at / 4, bytes: [0x90, 60, 127] }))]) });");
    open.play();
    requireStarts (open.hear (4 * beat), { 0, beat, 2 * beat, 3 * beat }, "the notes go on");
    open.waitToBeTold ("no MIDI output \"Nowhere\"");
    juce::Thread::sleep (50);
    const std::scoped_lock lock (open.mutex);
    require (open.refused == 16 && open.log.size() == 1, "one line for many messages: " + open.log.joinIntoString ("\n"));
}

void aPlannedMessageThatIsNone()
{
    Open open ("export default studio({ span: span => beats(span).map(beat => ({ output: 'Launchpad', beat, bytes: [0xf0, 1, 2, 3, 0xf7] })) });");
    open.play();
    open.waitToBeTold ("A MIDI message has an output, a beat and the one to three bytes of a message.");
}
const juce::String playsBass = "export default studio({ span: s => beats(s).map(bass), requests: { save: text => save(text) } });";

void everyAppliedChangeIsRecorded()
{
    Open open (playsBass);
    open.waitForSnapshots (1);
    open.watch();
    open.play();
    open.save ("patches/bass.yaml", steady (0.2f), "bass.yaml was applied");
    open.waitForSnapshots (2);
    require (open.timeline()[0] == "Changed patches/bass.yaml", "what changed is named: " + open.timeline()[0]);

    open.studio.write ("script/main.ts", imports + everyBeat + playsBass.replace ("map(bass)", "filter(beat => beat % 2 === 0).map(bass)"));
    open.studio.write ("pages/steps/main.tsx", "export const colour = 'red';");
    open.studio.write ("studio.yaml", Studio::yaml.replace ("title: Test", "title: Three at once"));
    open.waitToBeTold ("studio.yaml was applied");
    open.waitForSnapshots (3);
    juce::Thread::sleep (1000);
    require (open.timeline().size() == 3, "three files saved at once are one snapshot");
    const auto held = gitOf (open.folder, "diff-tree -r --name-only refs/studio/timeline/main^ refs/studio/timeline/main");
    require (held == "pages/steps/main.tsx\nscript/main.ts\nstudio.yaml", "which holds all three: " + held);

    open.studio.write ("script/main.ts", "export default studio({ span: ");
    open.waitToBeTold ("Not applied: script/main.ts");
    juce::Thread::sleep (500);
    require (open.timeline().size() == 3, "what is not applied is not recorded");
    require (gitOf (open.folder, "show refs/studio/timeline/main:script/main.ts").contains ("beat % 2"), "the working script is");
}

void anEarlierPatchIsBroughtBackWhileItPlays()
{
    Open open (playsBass);
    open.waitForSnapshots (1);
    open.watch();
    open.play();
    const auto path = open.folder.getFullPathName();
    const auto saved = command ({ "save", path, "Loud bass" });
    const auto version = saved.fromFirstOccurrenceOf ("Saved as ", false, false).trimCharactersAtEnd (".\n");
    open.save ("patches/bass.yaml", steady (0.2f), "bass.yaml was applied");
    open.save ("patches/drums.yaml", steady (0.05f), "drums.yaml was applied");
    open.waitForSnapshots (3);
    requireNear (open.hear (2 * beat)[beat + beat / 4], 0.2, "the later sound");

    require (command ({ "restore", path, version, "patches/bass.yaml" }).contains ("patches/bass.yaml"), "it is brought back");
    const auto heard = open.hearInTime (4 * beat);
    requireNear (*std::max_element (heard.end() - 2 * beat, heard.end()), bassLevel, "the track has the earlier sound");
    require (open.folder.getChildFile ("patches/drums.yaml").loadFileAsString() == steady (0.05f), "the other patch is as it was");
    require (command ({ "versions", path }).contains (version), "the version is still there");
    require (open.timeline().size() == 4 && open.timeline()[0].startsWith ("Brought back"), "one snapshot: " + open.timeline().joinIntoString (" | "));
    require (open.session->player().status().isPlaying, "and it plays on");
}

void aStudioSavesItself()
{
    Open open (playsBass);
    open.waitForSnapshots (1);
    open.call ("request", { "save", "From a pad" });
    open.waitToBeTold ("Saved as ");
    require (command ({ "versions", open.folder.getFullPathName() }).contains ("From a pad"), "it is listed with its message");

    juce::FileOutputStream take (open.folder.getChildFile ("take.wav"));
    require (take.setPosition (20'000'000) && take.writeByte (1), "a recording is saved");
    take.flush();
    open.watch();
    open.studio.write ("patches/bass.yaml", steady (0.2f));
    open.waitToBeTold ("take.wav is large, at 20 MB");
    open.waitForSnapshots (2);
}

void aStudioThatIsNoRepositoryPlaysOn()
{
    Open open (playsBass);
    require (open.folder.getChildFile (".git").deleteRecursively(), "its history is gone");
    open.session.reset();
    open.log.clear();
    open.begin();
    open.waitToBeTold ("git init");
    open.call ("request", { "save", "Mine" });
    open.waitToBeTold ("The studio was not saved.");
    open.play();
    requireStarts (open.hear (2 * beat), { 0, beat }, "it plays on");
}

void theNodeProgramDies()
{
    Open open (playsBass + "", { "{ from: { control: 74 }, to: { track: bass, control: level } }" });
    open.studio.write ("script/main.ts", imports + everyBeat + "export default studio({ span: s => beats(s).map(bass), midi: () => process.kill(process.pid, 'SIGKILL') });");
    open.session->apply ({ "script/main.ts" });
    open.waitToBeTold ("script/main.ts was applied");
    open.press (juce::MidiMessage::controllerEvent (1, 1, 1));
    open.waitToBeTold ("ended");
    for (int message = 0; message < 50; ++message) // with a pipe that nothing reads any more
    {
        open.press (juce::MidiMessage::controllerEvent (1, 1, message));
        open.session->play();
    }
    open.session->stop();
    listen (open.session->player(), 2 * fade);
    open.press (juce::MidiMessage::noteOn (1, 64, 1.0f));
    requireNear (listen (open.session->player(), 4800, block).back(), drumLevel, "the host lives on and a key plays");
}

void aPatchThatLoadsSlowlyHoldsNothingUp()
{
    Open open ("let heard = 0; export default studio({ midi: () => { heard++; sendMidi('Launchpad', [0x90, heard, 1]); } });");
    const auto patch = open.folder.getChildFile ("patches/bass.yaml");
    patch.deleteFile();
    const auto path = patch.getFullPathName().toStdString();
    require (::mkfifo (path.c_str(), 0600) == 0, "a file that gives its text when this test says so");
    std::atomic<bool> isApplied { false }, isOver { false };
    std::thread saving ([&] { open.session->apply ({ "patches/bass.yaml" }); isApplied = true; });
    std::thread writing ([&] { // also if what follows would wait for ever
        for (int waited = 0; waited < 3000 && ! isOver; waited += 10)
            juce::Thread::sleep (10);
        while (! isApplied)
            if (const auto file = ::open (path.c_str(), O_WRONLY | O_NONBLOCK); file >= 0)
                ::close (file);
            else
                juce::Thread::sleep (5);
    });
    juce::Thread::sleep (200);
    const auto began = juce::Time::getMillisecondCounter();
    open.press (juce::MidiMessage::noteOn (1, 64, 1.0f));
    const auto isHeard = listen (open.session->player(), 4800, block).back();
    const auto isSent = [&] { const std::scoped_lock lock (open.mutex); return ! open.sent.empty(); };
    while (! isSent() && juce::Time::getMillisecondCounter() - began < 2000)
        juce::Thread::sleep (2);
    const auto took = juce::Time::getMillisecondCounter() - began;
    const auto wasLoading = ! isApplied;
    const auto wasSent = isSent();
    isOver = true;
    saving.join();
    writing.join();
    require (wasLoading, "the patch was still loading");
    requireNear (isHeard, drumLevel, "the key sounds");
    require (wasSent && took < 1000, "the script hears of it and its answer goes out, after " + juce::String (took) + " ms");
}

void aTrackThatTheSoundCardSilencesIsNamed()
{
    constexpr double otherRate = 44100.0;
    Open open (playsBass);
    writeSampler (open.studio, sampleRate);
    open.session->apply ({ "patches/drums.yaml" });
    open.play();
    open.hear (beat);
    const auto count = [&] { juce::StringArray lines; lines.addLines (open.told()); lines.removeEmptyStrings();
                             return static_cast<int> (std::count_if (lines.begin(), lines.end(), [] (const auto& line) { return line.contains ("drums") && line.contains ("silent at the sound card's 44100 Hz"); })); };
    for (int time = 1; time <= 2; ++time)
    {
        open.session->player().prepare (otherRate);
        for (int waited = 0; waited < patience && count() < time; waited += 5)
            juce::Thread::sleep (5);
        require (count() == time, "it is in the log each time: " + open.told());
        requireStarts (open.hear (static_cast<int> (otherRate / 2)), { 0 }, "the script's notes go on, this time at the other rate");
        open.session->player().prepare (sampleRate);
        juce::Thread::sleep (100); // so that it is seen to be right again
    }
}

void aNoteOfAReplacedScriptEndsWhenDue()
{
    Open open ("export default studio({ span: s => beats(s).filter(beat => beat === 0).map(beat => ({ ...bass(beat), length: 3 })) });");
    open.watch();
    open.play();
    auto heard = open.hearInTime (beat);
    const auto after = open.save ("script/main.ts", "import { studio } from '@dandrum/studio'; export default studio({ span: () => [] });", "script/main.ts was applied", 3.0);
    heard.insert (heard.end(), after.begin(), after.end());
    requireStarts (heard, { 0 }, "it is not struck again");
    requireNear (heard[3 * beat - 1], bassLevel, "it is held until beat 3");
    requireNear (heard[3 * beat], 0.0f, "and no longer");
}

void withoutGitItSaysSoAndPlaysOn()
{
    Open open (playsBass);
    open.session.reset();
    open.log.clear();
    const std::string path = std::getenv ("PATH");
    ::setenv ("PATH", "/nowhere", 1);
    open.begin();
    open.call ("request", { "save", "Mine" });
    open.waitToBeTold ("The studio was not saved. Keeping versions needs git, which is not installed.");
    open.play();
    requireStarts (open.hear (2 * beat), { 0, beat }, "it plays on");
    open.session.reset();
    ::setenv ("PATH", path.c_str(), 1);
}
} // namespace

int main()
{
    const juce::ScopedJuceInitialiser_GUI juce;
    const std::pair<const char*, std::function<void()>> tests[] = {
        { "a note on every beat", aNoteOnEveryBeat },
        { "a script with one hook is told nothing else", aScriptWithOneHookIsToldNothingElse },
        { "a slow script is not heard", aSlowScriptIsNotHeard },
        { "a very slow script is late and goes on", aVerySlowScriptIsLateAndGoesOn },
        { "a hook that fails is named and the others go on", aHookThatFailsIsNamedAndTheOthersGoOn },
        { "a step is turned on", aStepIsTurnedOn },
        { "one track is taken back and the other keeps its notes", oneTrackIsTakenBackAndTheOtherKeepsItsNotes },
        { "an endless loop is ended and keys work meanwhile", anEndlessLoopIsEndedAndKeysWorkMeanwhile },
        { "play pressed again starts again", playPressedAgainStartsAgain },
        { "the script drives the transport", theScriptDrivesTheTransport },
        { "what cannot be played is told", whatCannotBePlayedIsTold },
        { "a studio whose script is wrong still plays keys", aStudioWhoseScriptIsWrongStillPlaysKeys },
        { "a patch is saved", aPatchIsSaved },
        { "a moved control is kept", aMovedControlIsKept },
        { "the script is saved", theScriptIsSaved },
        { "a track is added and removed", aTrackIsAddedAndRemoved },
        { "a saved mistake", aSavedMistake },
        { "a binding works while the script is stalled", aBindingWorksWhileTheScriptIsStalled },
        { "engine scripts play while the script is stalled", engineScriptsPlayWhileTheScriptIsStalled },
        { "a saved shape is applied", aSavedShapeIsApplied },
        { "a knob gives the script a value", aKnobGivesTheScriptAValue },
        { "a control is renamed", aControlIsRenamed },
        { "a script that never worked is put right", aScriptThatNeverWorkedIsPutRight },
        { "another song while playing", anotherSongWhilePlaying },
        { "opened where it was left", openedWhereItWasLeft },
        { "a new song", aNewSong },
        { "data is edited from outside", dataIsEditedFromOutside },
        { "a light follows the step", aLightFollowsTheStep },
        { "the sequencer's lights follow", theSequencersLightsFollow },
        { "every applied change is recorded", everyAppliedChangeIsRecorded },
        { "an earlier patch is brought back while it plays", anEarlierPatchIsBroughtBackWhileItPlays },
        { "a studio saves itself", aStudioSavesItself },
        { "a studio that is no repository plays on", aStudioThatIsNoRepositoryPlaysOn },
        { "the Node program dies", theNodeProgramDies },
        { "a patch that loads slowly holds nothing up", aPatchThatLoadsSlowlyHoldsNothingUp },
        { "a track that the sound card silences is named", aTrackThatTheSoundCardSilencesIsNamed },
        { "a note of a replaced script ends when due", aNoteOfAReplacedScriptEndsWhenDue },
        { "without git it says so and plays on", withoutGitItSaysSoAndPlaysOn },
        { "MIDI at once", midiAtOnce },
        { "an output that is not there", anOutputThatIsNotThere },
        { "a planned message that is none", aPlannedMessageThatIsNone },
        { "without Node it says what is missing", withoutNodeItSaysWhatIsMissing },
    };
    return run (tests);
}
