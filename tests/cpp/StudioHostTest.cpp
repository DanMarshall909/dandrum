// A studio opened as a musician opens it: its windows are real web views, its sound goes to a test device and its keys
// come from a test input. It needs a display, and exits with 77 where there is none.
#include <cstdlib>

#include "ProductAppChecks.h"
#include "ScaffoldedStudio.h"
#include "StudioHost.h"
#include "StudioWindow.h"

namespace
{
using namespace studio_host;
using namespace studio_checks;
constexpr int noDisplay = 77, patience = 15000, hookLimit = 400;
constexpr int unloaded = 300; // a question asked before a page has loaded is never answered
constexpr int block = product_app_checks::blockSize;

const juce::String script = R"(
import { host, openWindow, play, publish, retake, sendMidi, setControl, studio } from '@dandrum/studio';
let steps: number[] = [];
let note = 'none';
const show = () => publish({ steps, note });
export default studio({
  span: ({ from, to }) => steps.filter(step => step >= from && step < to).map(beat => ({ track: 'bass', beat, note: 60, velocity: 1, length: 0.5 })),
  requests: {
    toggle: (step: number) => { steps = steps.includes(step) ? steps.filter(other => other !== step) : [...steps, step]; show(); retake(0); return steps.length; },
    fail: () => { throw new Error('the step is stuck'); },
    hang: () => { for (;;); },
    light: (output: string) => sendMidi(output, [0x90, 60, 100]),
    device: () => host().devices.audio?.name ?? host().devices.problem,
  },
  midi: ({ input, bytes }) => { note = input + ' ' + bytes.join(' '); show(); },
});
)";
const juce::String page = R"(
import { createRoot } from 'react-dom/client';
import { play, request, setControl, stop, useStudio } from '@dandrum/studio/page';
type State = { steps: number[]; note: string };
Object.assign(window, { play, stop, request, setControl, draws: [] as string[] });
function Page() {
  const { script, host } = useStudio<State>();
  (window as any).draws.push(JSON.stringify(script?.steps ?? null));
  return <main><p id="steps">{script?.steps.join(',')}</p><p id="note">{script?.note}</p>
    <p id="playing">{host?.transport.isPlaying ? 'playing' : 'stopped'}</p><p id="level">{host?.tracks.bass.controls.level}</p>
    <p id="scene">{host?.values.scene}</p><p id="devices">{JSON.stringify(host?.devices)}</p></main>;
}
createRoot(document.getElementById('root')!).render(<Page />);
)";

/// Lets windows draw and messages arrive until `is` holds.
bool waitFor (const std::function<bool()>& is)
{
    const auto deadline = juce::Time::getMillisecondCounter() + static_cast<juce::uint32> (patience);
    while (! is())
    {
        if (juce::Time::getMillisecondCounter() > deadline)
            return false;
        juce::MessageManager::getInstance()->runDispatchLoopUntil (5);
    }
    return true;
}

struct Open
{
    /// A studio with the script and the page above, or else the one in `other`.
    explicit Open (bool hasDevice = true, const juce::File& other = {})
    {
        if (hasDevice)
            devices.manager.addAudioDeviceType (std::make_unique<product_app_checks::TestDeviceType> ([this] (auto* opened) { device = opened; }));
        else
            devices.manager.addAudioDeviceType (std::make_unique<product_app_checks::TestDeviceType> ([] (auto*) {}, false));
        makeRepository (studio.folder);
        studio.write ("script/main.ts", script);
        studio.write ("pages/steps/main.tsx", page);
        studio.write ("studio.yaml", Studio::yaml + "windows:\n  - { page: steps, title: Steps }\n"
                                     "bindings:\n  - { from: { control: 74 }, to: { track: bass, control: level } }\n"
                                     "  - { from: { control: 75 }, through: { steps: 4 }, to: { value: scene } }\n");
        description = std::get<StudioDescription> (readStudio (other == juce::File() ? studio.folder : other));
        host = std::make_unique<StudioHost> (description, StudioRuntime { DANDRUM_NODE, juce::File (DANDRUM_STUDIO_RUNTIME), cache, hookLimit },
                                             [this] (const auto& line) { const std::scoped_lock lock (mutex); log.add (line); }, devices.manager);
        const auto refusal = host->start ([] (const auto&) { return juce::String(); }, {});
        require (refusal.isEmpty(), refusal);
        require (host->session().waitUntilReady (patience), "the studio is ready");
    }
    ~Open()
    {
        windows.clear();
        host.reset();
        cache.deleteRecursively();
    }

    /// The first window, once its page has what `isDrawn` looks for.
    StudioWindow& window (const juce::String& isDrawn = "document.getElementById('note')")
    {
        const auto& described = description.windows.front();
        windows.push_back (std::make_unique<StudioWindow> (described.title, host->session().pages() + described.page + "/", [] {}));
        auto& made = *windows.back();
        require (waitFor ([&] { return tryAsk (made, isDrawn + " ? 'yes' : ''", unloaded) == juce::String ("yes"); }), "the page is drawn: " + told());
        return made;
    }

    /// What a page gives for an expression, or nothing if it does not answer in time.
    static std::optional<juce::String> tryAsk (StudioWindow& shown, const juce::String& expression, int milliseconds)
    {
        const auto answer = std::make_shared<std::optional<juce::String>>(); // it may come after this has returned
        shown.browser().evaluateJavascript (expression, [answer] (const auto& given) {
            *answer = given.getResult() != nullptr ? given.getResult()->toString() : juce::String();
        });
        const auto deadline = juce::Time::getMillisecondCounter() + static_cast<juce::uint32> (milliseconds);
        while (! answer->has_value() && juce::Time::getMillisecondCounter() < deadline)
            juce::MessageManager::getInstance()->runDispatchLoopUntil (2);
        return *answer;
    }
    juce::String ask (StudioWindow& shown, const juce::String& expression)
    {
        const auto answer = tryAsk (shown, expression, patience);
        require (answer.has_value(), "the page answers");
        return *answer;
    }
    juce::String text (StudioWindow& shown, const juce::String& id)
    {
        return ask (shown, "document.getElementById('" + id + "')?.textContent ?? ''");
    }
    void requireShown (StudioWindow& shown, const juce::String& id, const juce::String& wanted)
    {
        juce::String last;
        const auto isShown = waitFor ([&] { last = text (shown, id); return last.contains (wanted); });
        require (isShown, "\"" + wanted + "\" is shown as " + id + ", and not \"" + last + "\"; " + told());
    }

    juce::String told() const { const std::scoped_lock lock (mutex); return log.joinIntoString ("\n"); }
    /// The next `frames` of what the device plays, its left channel, as fast as the script answers.
    std::vector<float> hear (int frames)
    {
        std::vector<float> heard;
        while (static_cast<int> (heard.size()) < frames)
        {
            require (host->session().waitUntilAhead (patience), "the script answers");
            const auto& played = device->play();
            heard.insert (heard.end(), played.getReadPointer (0), played.getReadPointer (0) + block);
        }
        return heard;
    }

    Studio studio;
    const juce::File cache = newFolder ("studio-cache-");
    StudioDescription description;
    struct { juce::AudioDeviceManager manager; } devices;
    product_app_checks::TestDevice* device = nullptr;
    mutable std::mutex mutex;
    juce::StringArray log;
    std::unique_ptr<StudioHost> host;
    std::vector<std::unique_ptr<StudioWindow>> windows;
};

juce::MidiMessage keyDown() { return juce::MidiMessage::noteOn (1, 64, 1.0f).withTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001); }

void openingAStudio()
{
    Open open;
    auto& window = open.window();
    open.ask (window, "request('toggle', 0), play(), ''");
    open.requireShown (window, "playing", "playing");
    requireNear (open.hear (beat / 2)[beat / 4], bassLevel, "the script's note on the bass, and not on the drums");
    open.host->session().player().stop();
    open.hear (2 * beat);
    open.host->receive ("Keys", keyDown());
    juce::Thread::sleep (20);
    requireNear (open.hear (beat).back(), drumLevel, "a key on the drums, and not on the bass");
    require (open.told().isEmpty(), open.told());
}

void aPageTogglesAStep()
{
    Open open;
    auto& first = open.window();
    auto& second = open.window();
    open.ask (first, "request('toggle', 3).then(count => document.title = 'steps ' + count), ''");
    open.requireShown (first, "steps", "3");
    open.requireShown (second, "steps", "3");
    require (waitFor ([&] { return open.ask (first, "document.title") == "steps 1"; }), "the request is answered");
    auto& later = open.window();
    require (open.ask (later, "draws[0]") == "[3]", "what it draws first is the latest state, and not " + open.ask (later, "draws[0]"));
}

void whatFailsIsShownInEveryWindow()
{
    Open open;
    auto& first = open.window();
    auto& second = open.window();
    open.ask (first, "request('fail').catch(error => document.title = error.message), ''");
    for (auto* window : { &first, &second })
        open.requireShown (*window, "dandrum-problem", "the step is stuck");
    require (waitFor ([&] { return open.ask (first, "document.title").contains ("the step is stuck"); }), "the page that asked is told");
    require (open.told().contains ("script/main.ts:") && open.told().contains ("\"request\" failed"), open.told());
    open.ask (first, "request('toggel', 1).catch(error => document.title = error.message), ''");
    require (waitFor ([&] { return open.ask (first, "document.title").contains ("toggle, fail, hang, light, device"); }), open.ask (first, "document.title"));
    open.ask (first, "document.getElementById('dandrum-problem').click(), ''");
    require (open.text (first, "dandrum-problem").isEmpty(), "it is hidden by a click");
}

void closingAWindowChangesNothing()
{
    Open open;
    auto& window = open.window();
    for (int step = 0; step < 4; ++step)
        open.ask (window, "request('toggle', " + juce::String (step) + "), ''");
    open.requireShown (window, "steps", "0,1,2,3");
    open.ask (window, "play(), ''");
    open.requireShown (window, "playing", "playing");
    auto heard = open.hear (beat + block);
    open.windows.clear();
    const auto rest = open.hear (3 * beat - block);
    heard.insert (heard.end(), rest.begin(), rest.end());
    for (int step = 0; step < 4; ++step)
    {
        const auto at = static_cast<std::size_t> (step * beat);
        require (heard[at] > 0.01f && (at == 0 || heard[at - 1] < 0.01f), "step " + juce::String (step) + " starts on its frame");
    }
    open.requireShown (open.window(), "playing", "playing");
}

void aPageShowsTheHostsValue()
{
    Open open;
    auto& window = open.window();
    open.ask (window, "setControl('bass', 'level', 0.25), ''");
    require (waitFor ([&] { open.hear (block); return open.text (window, "level") == "0.25"; }), open.text (window, "level"));
    require (open.host->session().player().setControl ("bass", "level", 0.75f).isEmpty(), "something else moves it");
    require (waitFor ([&] { open.hear (block); return open.text (window, "level") == "0.75"; }), open.text (window, "level"));
    open.ask (window, "setControl('bass', 'cutoff', 1), ''");
    open.requireShown (window, "dandrum-problem", "no control \"cutoff\". It has: level");
}

void aKeyWhileTheScriptIsStalled()
{
    Open open;
    auto& window = open.window();
    open.ask (window, "request('hang').catch(() => {}), ''");
    juce::Thread::sleep (50);
    open.host->receive ("Keys", keyDown());
    juce::Thread::sleep (5);
    const auto& played = open.device->play();
    require (played.getMagnitude (0, block) > 0.0f, "the next block has the note");
    require (! open.told().contains ("started again"), "and the script still hangs");
    require (waitFor ([&] { return open.told().contains ("started again"); }), open.told());
    open.host->receive ("Keys", keyDown());
    open.requireShown (window, "note", "Keys 144 64 127");
}

void readingTheDevices()
{
    // Another program's output is an input to this one, as a keyboard's is. None can be made where there is no sequencer.
    const juce::String keyboardName = "Test keyboard";
    const auto keyboard = juce::MidiOutput::createNewDevice (keyboardName);
    Open open;
    auto& window = open.window();
    open.requireShown (window, "devices", "\"audio\":{\"name\":\"" + juce::String (product_app_checks::deviceName) + "\",\"sampleRate\":48000,\"blockSize\":64}");
    open.ask (window, "request('device').then(name => document.title = name), ''");
    require (waitFor ([&] { return open.ask (window, "document.title") == product_app_checks::deviceName; }), "the script reads them too");
    const auto devices = open.host->devices();
    for (const auto* kind : { "midiInputs", "midiOutputs" })
        require (devices[kind].isArray(), juce::String (kind) + " are listed");
    if (keyboard == nullptr)
        std::cout << "skip a keyboard is named: this computer has no MIDI sequencer to make one with" << std::endl;
    else
        open.requireShown (window, "devices", keyboardName);
}

void aBoundKnobIsShown()
{
    Open open;
    auto& window = open.window();
    for (const auto& [control, value] : { std::pair { 74, 127 }, std::pair { 75, 70 } })
        open.host->receive ("Knobs", juce::MidiMessage::controllerEvent (1, control, value).withTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001));
    juce::Thread::sleep (20);
    open.hear (beat / 10); // longer than a control glides
    open.requireShown (window, "level", "1");
    open.requireShown (window, "scene", "3");
}

void aPageIsSaved()
{
    Open open;
    auto& window = open.window();
    open.ask (window, "request('toggle', 2), ''");
    open.requireShown (window, "steps", "2");
    open.host->receive ("Pads", juce::MidiMessage::noteOn (1, 64, 1.0f).withTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001));
    open.hear (4096);
    open.studio.write ("pages/steps/main.tsx", page.replace ("<main>", "<main><p id=\"new\">changed</p>"));
    std::vector<float> heard;
    require (waitFor ([&] {
        const auto part = open.hear (block);
        heard.insert (heard.end(), part.begin(), part.end());
        return open.tryAsk (window, "document.getElementById('new')?.textContent ?? ''", unloaded) == juce::String ("changed");
    }), "the change is shown: " + open.told());
    for (const auto sample : heard)
        requireNear (sample, drumLevel, "a held note has no gap meanwhile");
    open.requireShown (window, "steps", "2");
    open.studio.write ("pages/steps/main.tsx", page + "\nconst = 3;\n");
    open.requireShown (window, "dandrum-problem", "pages/steps/main.tsx:");
    require (open.told().contains ("Not applied: pages/steps/main.tsx:"), open.told());
    open.studio.write ("pages/steps/main.tsx", page);
    require (waitFor ([&] { return open.tryAsk (window, "document.getElementById('steps') && !document.getElementById('dandrum-problem') ? 'yes' : ''", unloaded) == juce::String ("yes"); }),
             "put right, it is shown and the mistake is gone");
}

void noSoundCard()
{
    Open open (false);
    auto& window = open.window();
    open.requireShown (window, "devices", "\"audio\":null");
    require (open.host->devices()["problem"].toString().isNotEmpty(), "it says why");
}

const juce::String hasMain = "document.querySelector('main')", readMain = "document.querySelector('main').innerText";

/// Waits until the window of a new studio says something.
void requireSaid (Open& open, StudioWindow& window, const juce::String& wanted)
{
    juce::String last;
    const auto isSaid = waitFor ([&] { last = open.ask (window, readMain); return last.contains (wanted); });
    require (isSaid, "\"" + wanted + "\" is said, and not only: " + last + open.told());
}

void sendingToAnOutput()
{
    Open open;
    auto& window = open.window();
    const auto port = juce::String ("Studio test port");
    struct Heard final : juce::MidiInputCallback
    {
        void handleIncomingMidiMessage (juce::MidiInput*, const juce::MidiMessage& message) override
        {
            const std::scoped_lock lock (mutex);
            messages.add (message.getDescription());
        }
        std::mutex mutex;
        juce::StringArray messages;
    } heard;
    open.ask (window, "request('light', '" + port + "'), request('light', '" + port + "'), ''");
    require (waitFor ([&] { return open.told().contains ("There is no MIDI output \"" + port + "\""); }), open.told());
    const auto input = juce::MidiInput::createNewDevice (port, &heard);
    if (input == nullptr)
    {
        std::cout << "skip sending to a real MIDI port, as this computer has no MIDI\n";
        return;
    }
    input->start();
    juce::String name;
    const auto find = [&] {
        for (const auto& device : juce::MidiOutput::getAvailableDevices())
            if (device.name.contains (port))
                name = device.name;
        return name.isNotEmpty();
    };
    if (! waitFor (find))
    {
        std::cout << "skip sending to a real MIDI port, as it is not listed as an output\n";
        return;
    }
    open.requireShown (window, "devices", name);
    open.ask (window, "request('light', '" + name + "'), ''");
    require (waitFor ([&] { const std::scoped_lock lock (heard.mutex); return heard.messages.size() == 1; }), "it arrives: " + open.told());
}

void aNewStudioShowsWhatIsConnected()
{
    const ScaffoldedStudio made;
    Open open (true, made.folder);
    auto& window = open.window (hasMain);
    requireSaid (open, window, product_app_checks::deviceName + juce::String (", 48000 Hz"));
    requireSaid (open, window, "Stopped at 120 beats per minute. Late notes: 0");
    open.host->receive ("Keys", keyDown());
    requireSaid (open, window, "Keys: note on 64 127 on channel 1");
    require (open.ask (window, "String(document.querySelector('meter').value)") == "0", "the input is silent");

    open.ask (window, "document.querySelector('button').click(), ''");
    requireSaid (open, window, "Playing");
    const auto heard = open.hear (beat);
    require (juce::FloatVectorOperations::findMaximum (heard.data(), beat / 4) > 0.05f, "the test sound is heard");
    requireSaid (open, window, "Playing, beat 1.0");
    requireSaid (open, window, "Late notes: 0");
    require (open.told().isEmpty(), open.told());
    require (made.git ("tag --list").endsWith ("-new-studio"), "one version is recorded: " + made.git ("tag --list"));
    require (made.git ("status --porcelain").isEmpty(), "what the host writes is not the studio's: " + made.git ("status --porcelain"));
}

void aNewStudioWithNoSoundCard()
{
    const ScaffoldedStudio made;
    Open open (false, made.folder);
    requireSaid (open, open.window (hasMain), "There is no audio output: ");
}

void theExampleIsDeleted()
{
    const ScaffoldedStudio made;
    made.deleteExample();
    for (const auto* file : { "studio.yaml", "script/main.ts", "pages/main/main.tsx" })
        made.forgetExample (file);
    Open open (true, made.folder);
    auto& window = open.window (hasMain);
    open.host->session().play();
    open.hear (beat);
    require (open.ask (window, "document.body.innerText.trim()").isEmpty(), "the window is empty, and not: " + open.ask (window, "document.body.innerText"));
    require (open.told().isEmpty(), open.told());
}

void aLineOfTheExampleIsLeft()
{
    const ScaffoldedStudio made;
    made.deleteExample();
    for (const auto* file : { "studio.yaml", "pages/main/main.tsx" })
        made.forgetExample (file);
    Open open (true, made.folder);
    auto& window = open.window (hasMain);
    open.requireShown (window, "dandrum-problem", "script/main.ts:");
    open.requireShown (window, "dandrum-problem", "../starter/script.ts");
}

/// The tests as an application, which is how JUCE finds the program that a web view runs beside it.
class Checks final : public juce::JUCEApplication
{
public:
    const juce::String getApplicationName() override { return "Dandrum studio host test"; }
    const juce::String getApplicationVersion() override { return "1"; }
    void shutdown() override {}

    void initialise (const juce::String& name) override
    {
        juce::MessageManager::callAsync ([this, name] {
            setApplicationReturnValue (runAll (name));
            quit();
        });
    }

private:
    /// Runs the tests whose names hold `part`, which is all of them if it is empty.
    static int runAll (const juce::String& part)
    {
        std::vector<std::pair<const char*, std::function<void()>>> tests {
            { "opening a studio", openingAStudio },
            { "a page toggles a step", aPageTogglesAStep },
            { "what fails is shown in every window", whatFailsIsShownInEveryWindow },
            { "closing a window changes nothing", closingAWindowChangesNothing },
            { "a page shows the host's value", aPageShowsTheHostsValue },
            { "a key while the script is stalled", aKeyWhileTheScriptIsStalled },
            { "reading the devices", readingTheDevices },
            { "a bound knob is shown", aBoundKnobIsShown },
            { "a page is saved", aPageIsSaved },
            { "no sound card", noSoundCard },
            { "sending to an output", sendingToAnOutput },
            { "a new studio shows what is connected", aNewStudioShowsWhatIsConnected },
            { "a new studio with no sound card", aNewStudioWithNoSoundCard },
            { "the example is deleted", theExampleIsDeleted },
            { "a line of the example is left", aLineOfTheExampleIsLeft },
        };
        tests.erase (std::remove_if (tests.begin(), tests.end(), [&] (const auto& test) { return ! juce::String (test.first).contains (part); }),
                     tests.end());
        return run (tests);
    }
};
} // namespace

int main (int argc, char** argv)
{
   #if JUCE_LINUX
    if (std::getenv ("DISPLAY") == nullptr)
        return noDisplay;
   #endif
    juce::JUCEApplicationBase::createInstance = []() -> juce::JUCEApplicationBase* { return new Checks(); };
    return juce::JUCEApplicationBase::main (argc, const_cast<const char**> (argv));
}
