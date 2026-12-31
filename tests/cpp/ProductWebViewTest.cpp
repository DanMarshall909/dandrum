// A product's page in a real JUCE web view: the product's own editor is opened as a host opens it, and the
// page is driven as a person drives it. The page loads from the embedded files, says it is connected, plays a
// note that the product's processor then renders, and hears a control change as an event. No stand-in is
// involved: the calls cross JUCE's native-function bridge and the events come from the editor's timer.
//
// With `--call <name> <values as JSON>` and `--event <name>` the page also makes that call of the product's own,
// which its Rust answers, and must hear that event.
//
// It needs a display, and is skipped (exit 77) where there is none.
#include <csignal>
#include <cstdlib>
#include <iostream>
#include <optional>
#include <stdexcept>

#include <juce_audio_utils/juce_audio_utils.h>
#include <juce_gui_extra/juce_gui_extra.h>

#include "PatchPlayerProcessor.h"
#include "ScreenCalls.h"

namespace
{
namespace calls = dandrum::screen_calls;

constexpr int skipped = 77;
constexpr double sampleRate = 48000.0;
constexpr int blockSize = 64;
constexpr int blocksPerLook = 40;       // audio rendered each time the test looks
constexpr int looksPerSecond = 20;
constexpr double patienceMilliseconds = 30000.0;
constexpr float sounding = 0.01f;
constexpr float silent = 1.0e-4f;
constexpr double lowPlace = 0.25, highPlace = 0.75; // where the page puts the control: whichever it is further from
constexpr const char* effectKind = "effect";
constexpr const char* connectedText = "Connected to the product.";

void require (bool condition, const juce::String& reason)
{
    if (! condition)
        throw std::runtime_error (reason.toStdString());
}

juce::WebBrowserComponent* browserIn (juce::Component& parent)
{
    if (auto* browser = dynamic_cast<juce::WebBrowserComponent*> (&parent))
        return browser;
    for (auto* child : parent.getChildren())
        if (auto* found = browserIn (*child))
            return found;
    return nullptr;
}

class Check final : public juce::JUCEApplication, private juce::Timer
{
public:
    const juce::String getApplicationName() override { return "Dandrum product web view test"; }
    const juce::String getApplicationVersion() override { return "1"; }

    void initialise (const juce::String&) override
    {
        try
        {
            const auto arguments = getCommandLineParameterArray();
            if (const auto at = arguments.indexOf ("--call"); at >= 0 && at + 2 < arguments.size())
                ownCall = OwnCall { arguments[at + 1], arguments[at + 2], {} };
            if (const auto at = arguments.indexOf ("--event"); at >= 0 && at + 1 < arguments.size() && ownCall)
                ownCall->event = arguments[at + 1];

            processor.reset (dynamic_cast<patch_player::PatchPlayerProcessor*> (createPluginFilter()));
            require (processor != nullptr, "the product is the Patch Player's processor");
            processor->enableAllBuses();
            processor->setRateAndBufferSizeDetails (sampleRate, blockSize);
            processor->prepareToPlay (sampleRate, blockSize);
            buffer.setSize (juce::jmax (processor->getTotalNumInputChannels(), processor->getTotalNumOutputChannels()), blockSize);
            require (processor->errorText().isEmpty(), "the product's patch loads: " + processor->errorText());
            for (const auto& port : processor->surface().controlInputs)
                if (control.isEmpty() && port.source.kind == patch_player::ControlSource::Kind::knob)
                {
                    control = port.name;
                    knob = port.source.number;
                    place = processor->knob (knob).get() < 0.5f ? highPlace : lowPlace;
                }

            editor.reset (processor->createEditor());
            require (editor != nullptr, "the product has an editor");
            browser = browserIn (*editor);
            require (browser != nullptr, "a product with a page shows it in a web view");
            editor->addToDesktop (juce::ComponentPeer::windowHasTitleBar);
            editor->setTopLeftPosition (40, 40);
            editor->setVisible (true);
            startTimerHz (looksPerSecond);
        }
        catch (const std::exception& error)
        {
            finish (false, error.what());
        }
    }

    void shutdown() override
    {
        stopTimer();
        editor.reset();
        processor.reset();
    }

private:
    enum class Step { connect, press, sound, release, quiet, listen, move, heard, call, answered, done };
    struct OwnCall
    {
        juce::String name, values, event;
    };

    float loudest()
    {
        auto peak = 0.0f;
        for (int block = 0; block < blocksPerLook; ++block)
        {
            juce::MidiBuffer midi;
            buffer.clear();
            processor->processBlock (buffer, midi);
            peak = juce::jmax (peak, buffer.getMagnitude (0, blockSize));
        }
        return peak;
    }

    void finish (bool passed, const juce::String& reason = {})
    {
        if (finished)
            return;
        finished = true;
        stopTimer();
        if (passed)
            std::cout << "PASS: the page of " << DANDRUM_PRODUCT_TITLE << " works in a real web view\n";
        else
            std::cerr << "FAIL at step " << static_cast<int> (step) << ": " << reason << '\n';
        setApplicationReturnValue (passed ? 0 : 1);
        quit();
    }

    void advance (Step next, const juce::String& shown)
    {
        std::cout << "ok   " << shown << '\n';
        step = next;
    }

    /// Runs `script` in the page. Its value, when it is text that is not empty, goes to `then`; an empty value
    /// means "not yet", and the step is tried again at the next look.
    void inPage (const juce::String& script, std::function<void (const juce::String&)> then)
    {
        evaluating = true;
        juce::Component::SafePointer<juce::AudioProcessorEditor> alive (editor.get());
        browser->evaluateJavascript (script, [this, alive, then = std::move (then)] (juce::WebBrowserComponent::EvaluationResult evaluation)
        {
            if (alive == nullptr || finished)
                return;
            evaluating = false;
            try
            {
                if (const auto* error = evaluation.getError())
                    require (false, "the page's script failed: " + error->message);
                // WebKit may answer during the first navigation with no value; the deadline still holds.
                if (const auto* value = evaluation.getResult(); value != nullptr && value->isString() && value->toString().isNotEmpty())
                    then (value->toString());
            }
            catch (const std::exception& error)
            {
                finish (false, error.what());
            }
        });
    }

    static juce::String quoted (const juce::String& text) { return juce::JSON::toString (juce::var (text), true); }

    void timerCallback() override
    {
        try
        {
            require (juce::Time::getMillisecondCounterHiRes() < deadline, "it did not happen within "
                     + juce::String (patienceMilliseconds / 1000.0, 0) + " seconds");
            const auto level = loudest();
            if (evaluating)
                return;
            const juce::String isEffect = juce::String (DANDRUM_PRODUCT_KIND) == effectKind ? "true" : "false";
            switch (step)
            {
                case Step::connect:
                    inPage (R"JS((() => {
                        const status = document.querySelector('[role=status]'), title = document.querySelector('h1');
                        if (!status || !title || status.textContent.startsWith('Connecting')) return '';
                        return JSON.stringify({ status: status.textContent, title: title.textContent,
                                                key: !!document.querySelector('button.key'), noNotes: !!document.querySelector('.no-notes') });
                    })())JS", [this, isEffect] (const juce::String& seen)
                    {
                        const auto page = juce::JSON::parse (seen);
                        require (page["status"].toString() == connectedText, "the page says it is connected, got: " + seen);
                        require (page["title"].toString() == DANDRUM_PRODUCT_TITLE, "the page shows the product's title, got: " + seen);
                        const auto effect = isEffect == "true";
                        require (static_cast<bool> (page["key"]) != effect && static_cast<bool> (page["noNotes"]) == effect,
                                 "an instrument has a key to play and an effect has none, got: " + seen);
                        advance (effect ? Step::listen : Step::press, "the page loads from the embedded files and says it is connected to "
                                                                          + page["title"].toString());
                    });
                    break;
                case Step::press:
                    require (level <= silent, "the product is silent before the key is pressed");
                    inPage ("(() => { document.querySelector('button.key').dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })); return 'pressed'; })()",
                            [this] (const juce::String&) { step = Step::sound; });
                    break;
                case Step::sound:
                    if (level > sounding)
                        advance (Step::release, "pressing the page's key makes the product sound (peak " + juce::String (level, 3) + ")");
                    break;
                case Step::release:
                    inPage ("(() => { document.querySelector('button.key').dispatchEvent(new PointerEvent('pointerup', { bubbles: true })); return 'released'; })()",
                            [this] (const juce::String&) { step = Step::quiet; });
                    break;
                case Step::quiet:
                    if (level < silent)
                        advance (Step::listen, "releasing it ends the note");
                    break;
                case Step::listen:
                    if (control.isEmpty())
                    {
                        advance (ownCall ? Step::call : Step::done, "the product has no control to move");
                        break;
                    }
                    inPage ("(() => { window.__heard = []; window.__JUCE__.backend.addEventListener(" + quoted (calls::events::event_controlChanged)
                                + ", payload => window.__heard.push(payload)); return 'listening'; })()",
                            [this] (const juce::String&) { step = Step::move; });
                    break;
                case Step::move:
                    inPage ("(() => { window.__JUCE__.backend.getNativeFunction(" + quoted (calls::calls::call_setControl) + ")({ name: "
                                + quoted (control) + ", normalised: " + juce::String (place) + " }).then(answer => { window.__moved = answer; }); return 'moving'; })()",
                            [this] (const juce::String&) { step = Step::heard; });
                    break;
                case Step::heard:
                    inPage ("(() => { const heard = (window.__heard || []).find(payload => payload.name === " + quoted (control)
                                + "); return window.__moved && heard ? JSON.stringify({ moved: window.__moved, heard }) : ''; })()",
                            [this] (const juce::String& seen)
                    {
                        const auto page = juce::JSON::parse (seen);
                        require (page["moved"]["ok"], "the product accepts the page's value, got: " + seen);
                        require (juce::approximatelyEqual (static_cast<double> (page["heard"]["normalised"]), place),
                                 "the page hears where the control now is, got: " + seen);
                        require (juce::approximatelyEqual (processor->knob (knob).get(), static_cast<float> (place)),
                                 "the product's own knob is where the page put it");
                        advance (ownCall ? Step::call : Step::done, "the page moves the control '" + control + "' and hears the change as an event: "
                                                                        + juce::JSON::toString (page["heard"], true));
                    });
                    break;
                case Step::call:
                    inPage ("(() => { window.__events = []; const backend = window.__JUCE__.backend; "
                            + (ownCall->event.isNotEmpty() ? "backend.addEventListener(" + quoted (ownCall->event) + ", payload => window.__events.push(payload)); " : juce::String())
                            + "backend.getNativeFunction(" + quoted (ownCall->name) + ")(" + ownCall->values + ").then(answer => { window.__answer = answer; }); return 'called'; })()",
                            [this] (const juce::String&) { step = Step::answered; });
                    break;
                case Step::answered:
                    inPage (juce::String ("(() => window.__answer && (window.__events.length > 0 || ") + (ownCall->event.isEmpty() ? "true" : "false")
                                + ") ? JSON.stringify({ answer: window.__answer, events: window.__events }) : '')()",
                            [this] (const juce::String& seen)
                    {
                        const auto page = juce::JSON::parse (seen);
                        require (page["answer"]["ok"], "the product's Rust answers the page's call " + ownCall->name + ", got: " + seen);
                        advance (Step::done, "the page calls " + ownCall->name + ", the product's Rust answers " + juce::JSON::toString (page["answer"]["result"], true)
                                                 + (ownCall->event.isEmpty() ? juce::String() : " and the page hears " + ownCall->event + " "
                                                                                                    + juce::JSON::toString (page["events"][0], true)));
                    });
                    break;
                case Step::done:
                    finish (true);
                    break;
            }
        }
        catch (const std::exception& error)
        {
            finish (false, error.what());
        }
    }

    std::unique_ptr<patch_player::PatchPlayerProcessor> processor;
    std::unique_ptr<juce::AudioProcessorEditor> editor;
    juce::WebBrowserComponent* browser = nullptr;
    juce::AudioBuffer<float> buffer;
    juce::String control; // the first control of the product, the knob that drives it, and where the page puts it
    int knob = 0;
    double place = highPlace;
    std::optional<OwnCall> ownCall;
    Step step = Step::connect;
    bool evaluating = false, finished = false;
    const double deadline = juce::Time::getMillisecondCounterHiRes() + patienceMilliseconds;
};
} // namespace

int main (int argc, char** argv)
{
   #if JUCE_LINUX
    if (std::getenv ("DISPLAY") == nullptr)
    {
        std::cout << "SKIP: a web view needs an X display\n";
        return skipped;
    }
    std::signal (SIGPIPE, SIG_IGN);
   #endif
    juce::JUCEApplicationBase::createInstance = []() -> juce::JUCEApplicationBase* { return new Check(); };
    return juce::JUCEApplicationBase::main (argc, const_cast<const char**> (argv));
}
