// The calls Dandrum gives every product's screen, answered for the starter instrument's own patch: a page's
// values arrive as a web view gives them, and the sound, the knobs and the events are the processor's.
#include <cmath>
#include <iostream>
#include <stdexcept>
#include <utility>
#include <vector>

#include <juce_audio_utils/juce_audio_utils.h>

#include "PatchPlayerProcessor.h"
#include "ProductScreen.h"

namespace
{
using namespace patch_player;
namespace calls = dandrum::screen_calls;

constexpr double sampleRate = 48000.0;
constexpr int blockSize = 64;
// The starter instrument (products/starter-instrument/patch.yaml): a sine with an envelope, whose samples can
// be worked out without the engine. Its `level` defaults to 0.25 and its attack to 5 ms.
const char* const title = "Dandrum Starter Instrument";
const char* const levelControl = "level";
constexpr double defaultLevel = 0.25;
constexpr int attackFrames = 240;
constexpr int comparedFrames = 1200;
constexpr double tolerance = 5.0e-5;  // at the default level: a 32-bit phase drifts by about 2e-5 over these frames
constexpr int releaseBlocks = 400;   // longer than the default release of 250 ms
constexpr int baseNote = 60;         // a voice's note is a ratio of 1 at note 60, which sounds at 220 Hz
constexpr double baseHz = 220.0;

void require (bool condition, const juce::String& reason)
{
    if (! condition)
        throw std::runtime_error (reason.toStdString());
}

juce::var values (std::initializer_list<std::pair<const char*, juce::var>> named = {})
{
    auto* object = new juce::DynamicObject();
    for (const auto& [name, value] : named)
        object->setProperty (name, value);
    return juce::var (object);
}

/// The starter instrument, its screen, and a clock the test moves.
struct Product
{
    Product()
        : processor (PatchPlayerProcessor::Kind::instrument,
                     PatchPlayerProcessor::Product { title, juce::File (DANDRUM_SOURCE_ROOT "/products/starter-instrument/patch.yaml").loadFileAsString() }),
          screen (processor, [this] { return now; })
    {
        processor.enableAllBuses();
        processor.setRateAndBufferSizeDetails (sampleRate, blockSize);
        processor.prepareToPlay (sampleRate, blockSize);
        buffer.setSize (juce::jmax (processor.getTotalNumInputChannels(), processor.getTotalNumOutputChannels()), blockSize);
    }

    /// A call as a page makes it: one object of named values, answered with `{ ok, result }` or `{ ok, error }`.
    juce::var call (const char* name, const juce::var& given = values()) { return calls::dispatch (screen, name, given); }

    juce::var accepted (const char* name, const juce::var& given = values())
    {
        const auto answer = call (name, given);
        require (answer["ok"], juce::String (name) + " should be accepted: " + juce::JSON::toString (answer, true));
        return answer["result"];
    }

    juce::String refusalCode (const char* name, const juce::var& given)
    {
        const auto answer = call (name, given);
        require (! answer["ok"], juce::String (name) + " should be refused");
        return answer["error"]["code"].toString();
    }

    juce::AudioBuffer<float>& play()
    {
        juce::MidiBuffer midi;
        buffer.clear();
        processor.processBlock (buffer, midi);
        return buffer;
    }

    float loudest (int blocks)
    {
        auto peak = 0.0f;
        for (int block = 0; block < blocks; ++block)
            peak = juce::jmax (peak, play().getMagnitude (0, blockSize));
        return peak;
    }

    /// What the host's UI timer does, with the events it sent the page.
    std::vector<std::pair<juce::String, juce::var>> tick()
    {
        std::vector<std::pair<juce::String, juce::var>> sent;
        screen.tick ([&sent] (const char* event, const juce::var& payload) { sent.emplace_back (event, payload); });
        return sent;
    }

    double now = 0.0;
    PatchPlayerProcessor processor;
    ProductScreen screen;
    juce::AudioBuffer<float> buffer;
};

/// Requires the next `comparedFrames` to be the note's sine at `level`, rising in a straight line over the attack.
void requireNoteFromItsStart (Product& product, int note, double level)
{
    const auto hz = baseHz * std::pow (2.0, (note - baseNote) / 12.0);
    for (int frame = 0; frame < comparedFrames; frame += blockSize)
    {
        const auto& block = product.play();
        for (int index = 0; index < blockSize; ++index)
        {
            const auto at = frame + index;
            const auto envelope = juce::jmin (1.0, at / double (attackFrames));
            const auto expected = static_cast<float> (level * envelope * std::sin (2.0 * std::acos (-1.0) * hz * at / sampleRate));
            for (int channel = 0; channel < 2; ++channel)
                require (std::abs (block.getSample (channel, index) - expected) <= tolerance * level / defaultLevel,
                         "note " + juce::String (note) + ", frame " + juce::String (at) + " should be "
                             + juce::String (expected, 6) + ", got " + juce::String (block.getSample (channel, index), 6));
        }
    }
}

void aPageStartsAndEndsANote()
{
    Product product;
    require (product.loudest (10) <= 0.0f, "the product is silent before a note");
    product.accepted (calls::calls::call_noteOn, values ({ { "note", baseNote + 12 }, { "velocity", 0.8 } }));
    requireNoteFromItsStart (product, baseNote + 12, defaultLevel);
    product.accepted (calls::calls::call_noteOff, values ({ { "note", baseNote + 12 } }));
    product.loudest (releaseBlocks);
    require (product.loudest (10) < 1.0e-4f, "the note ends when the page ends it");

    require (product.refusalCode (calls::calls::call_noteOn, values ({ { "note", 128 }, { "velocity", 0.8 } })) == calls::codes::outOfRange,
             "a note MIDI does not have is refused");
    require (product.refusalCode (calls::calls::call_noteOn, values ({ { "note", 60 }, { "velocity", 0 } })) == calls::codes::outOfRange,
             "a note with no velocity is refused: a note is ended with noteOff");
    require (product.refusalCode (calls::calls::call_noteOn, values ({ { "note", 60 } })) == calls::codes::missingArgument,
             "a note with no velocity given is refused");
    require (product.loudest (10) <= 0.0f, "a refused note does not sound");
    product.accepted (calls::calls::call_noteOff, values ({ { "note", 61 } }));
    require (product.loudest (10) <= 0.0f, "ending a note the page never started is accepted and does nothing");
}

void aQuietPageLosesItsNotes()
{
    using dandrum::web::noteLeaseMilliseconds;
    Product product;
    product.accepted (calls::calls::call_noteOn, values ({ { "note", baseNote }, { "velocity", 0.8 } }));
    product.now = noteLeaseMilliseconds - 1.0;
    product.tick();
    require (product.loudest (20) > 0.02f, "a note sounds on while its lease lasts");

    product.accepted (calls::calls::call_noteHeartbeat);
    product.now += noteLeaseMilliseconds - 1.0;
    product.tick();
    require (product.loudest (20) > 0.02f, "a heartbeat keeps the note for another lease");

    product.now += 1.0;
    product.tick();
    product.loudest (releaseBlocks);
    require (product.loudest (10) < 1.0e-4f, "a page that has been quiet for a lease loses its notes");

    product.accepted (calls::calls::call_noteOn, values ({ { "note", baseNote }, { "velocity", 0.8 } }));
    product.loudest (20);
    product.screen.releaseNotes();
    product.loudest (releaseBlocks);
    require (product.loudest (10) < 1.0e-4f, "and so does a page whose window closes");

    {
        ProductScreen second (product.processor, [] { return 0.0; });
        calls::dispatch (second, calls::calls::call_noteOn, values ({ { "note", baseNote }, { "velocity", 0.8 } }));
        require (product.loudest (20) > 0.02f, "a second page's note sounds");
    }
    product.loudest (releaseBlocks);
    require (product.loudest (10) < 1.0e-4f, "and ends with the page");
}

void aPageReadsTheStateAndTheControls()
{
    Product product;
    const auto state = product.accepted (calls::calls::call_getState);
    require (state["title"].toString() == title && state["kind"].toString() == ProductScreen::instrumentKind
                 && state["ready"].isBool() && state["ready"] && state["error"].toString().isEmpty(),
             "the state names the product and says it is ready: " + juce::JSON::toString (state, true));

    const auto level = product.accepted (calls::calls::call_getControl, values ({ { "name", levelControl } }));
    require (juce::approximatelyEqual (static_cast<double> (level["normalised"]), defaultLevel)
                 && juce::approximatelyEqual (static_cast<double> (level["value"]), defaultLevel)
                 && level["text"].toString() == "0.250",
             "a control is read as the knob's place, the port's value and the text a host shows: " + juce::JSON::toString (level, true));
    const auto attack = product.accepted (calls::calls::call_getControl, values ({ { "name", "attack_ms" } }));
    require (std::abs (static_cast<double> (attack["value"]) - 5.0) < 1.0e-4 && static_cast<double> (attack["normalised"]) > 0.0
                 && static_cast<double> (attack["normalised"]) < 1.0,
             "a control with a wide range is read in the port's own units: " + juce::JSON::toString (attack, true));

    const auto unknown = product.call (calls::calls::call_getControl, values ({ { "name", "cutoff" } }));
    require (! unknown["ok"] && unknown["error"]["code"].toString() == calls::codes::refused,
             "a control the product does not have is refused");
    require (unknown["error"]["message"].toString()
                 == "getControl: 'cutoff' is not a control of this product; its controls are: attack_ms, decay_ms, sustain, release_ms, level",
             "and the refusal lists the controls there are, got: " + unknown["error"]["message"].toString());

    PatchPlayerProcessor broken (PatchPlayerProcessor::Kind::effect, PatchPlayerProcessor::Product { "Broken", "ports: [" });
    ProductScreen screen (broken);
    const auto silent = calls::dispatch (screen, calls::calls::call_getState, values())["result"];
    require (silent["kind"].toString() == ProductScreen::effectKind && ! silent["ready"] && silent["error"].toString().isNotEmpty(),
             "a product whose patch did not load says so and why: " + juce::JSON::toString (silent, true));

    // An app plays as an instrument does and says that it is an app, so that its page can tell.
    PatchPlayerProcessor::Product alone { "Alone", juce::File (DANDRUM_SOURCE_ROOT "/products/starter-instrument/patch.yaml").loadFileAsString() };
    alone.standsAlone = true;
    PatchPlayerProcessor app (PatchPlayerProcessor::Kind::instrument, std::move (alone));
    ProductScreen appScreen (app);
    require (app.standsAlone() && ! product.processor.standsAlone(), "an app is told apart from a plugin");
    require (calls::dispatch (appScreen, calls::calls::call_getState, values())["result"]["kind"].toString() == ProductScreen::appKind,
             "an app's state names its kind as app");
}

/// Counts what a host is told of a parameter.
struct HostListener final : juce::AudioProcessorListener
{
    void audioProcessorParameterChanged (juce::AudioProcessor*, int, float) override { ++changes; }
    void audioProcessorChanged (juce::AudioProcessor*, const ChangeDetails&) override {}
    void audioProcessorParameterChangeGestureBegin (juce::AudioProcessor*, int) override { ++begun; }
    void audioProcessorParameterChangeGestureEnd (juce::AudioProcessor*, int) override { ++ended; }
    int changes = 0, begun = 0, ended = 0;
};

void aPageSetsAControlAsAHostsEditorWould()
{
    Product product;
    HostListener host;
    product.processor.addListener (&host);
    const auto set = product.accepted (calls::calls::call_setControl, values ({ { "name", levelControl }, { "normalised", 1.0 } }));
    product.processor.removeListener (&host);
    require (juce::exactlyEqual (static_cast<double> (set["normalised"]), 1.0) && juce::exactlyEqual (static_cast<double> (set["value"]), 1.0)
                 && set["text"].toString() == "1.000",
             "setting a control answers what it now is: " + juce::JSON::toString (set, true));
    require (host.begun == 1 && host.changes == 1 && host.ended == 1, "the host hears one whole gesture, so that it can record it");

    product.loudest (40); // longer than the 10 ms glide of a control
    product.accepted (calls::calls::call_noteOn, values ({ { "note", baseNote }, { "velocity", 0.8 } }));
    requireNoteFromItsStart (product, baseNote, 1.0);

    require (product.refusalCode (calls::calls::call_setControl, values ({ { "name", levelControl }, { "normalised", 1.5 } })) == calls::codes::outOfRange,
             "a value outside 0 to 1 is refused");
    require (product.refusalCode (calls::calls::call_setControl, values ({ { "name", "cutoff" }, { "normalised", 0.5 } })) == calls::codes::refused,
             "and so is a control the product does not have");
    require (juce::exactlyEqual (static_cast<double> (product.accepted (calls::calls::call_getControl, values ({ { "name", levelControl } }))["normalised"]), 1.0),
             "a refused value changes nothing");
}

void aPageIsToldOfEachControlOnceAndThenOfChanges()
{
    Product product;
    const auto first = product.tick();
    require (first.size() == 5, "at first the page is told of every control, got " + juce::String (static_cast<int> (first.size())));
    const juce::StringArray names { "attack_ms", "decay_ms", "sustain", "release_ms", "level" };
    for (std::size_t index = 0; index < first.size(); ++index)
        require (first[index].first == calls::events::event_controlChanged && first[index].second["name"].toString() == names[static_cast<int> (index)],
                 "in the patch's order");
    const auto& level = first[4].second;
    require (juce::approximatelyEqual (static_cast<double> (level["normalised"]), defaultLevel) && level["text"].toString() == "0.250",
             "with the value it has: " + juce::JSON::toString (level, true));
    require (product.tick().empty(), "a page that has every value is told nothing more");

    // A host's automation moves the knob that drives `sustain`.
    product.processor.knob (2).setValueNotifyingHost (0.5f);
    const auto changed = product.tick();
    require (changed.size() == 1 && changed[0].second["name"].toString() == "sustain"
                 && juce::exactlyEqual (static_cast<double> (changed[0].second["normalised"]), 0.5)
                 && juce::exactlyEqual (static_cast<double> (changed[0].second["value"]), 0.5) && changed[0].second["text"].toString() == "0.500",
             "a control the host moves is told to the page, and only that one");
    product.accepted (calls::calls::call_setControl, values ({ { "name", levelControl }, { "normalised", 0.75 } }));
    const auto own = product.tick();
    require (own.size() == 1 && own[0].second["name"].toString() == levelControl, "a control the page moved is told back as what it now is");
    require (product.tick().empty(), "once");
}

void aHiddenPageIsToldWhenItShows()
{
    Product product;
    std::vector<juce::String> heard;
    const auto emit = [&heard] (const char*, const juce::var& payload) { heard.push_back (payload["name"].toString()); };
    product.screen.tick (emit, false);
    require (heard.empty(), "a page that is not showing receives no events, so it is sent none");
    product.screen.tick (emit, true);
    require (heard.size() == 5, "when it shows it is told of every control");
    heard.clear();
    product.processor.knob (2).setValueNotifyingHost (0.5f);
    product.screen.tick (emit, false);
    product.screen.tick (emit, false);
    require (heard.empty(), "a change while it is hidden is kept");
    product.screen.tick (emit, true);
    require (heard == std::vector<juce::String> { "sustain" }, "and told when the page shows again");

    // A hidden page still loses its notes when it goes quiet.
    product.accepted (calls::calls::call_noteOn, values ({ { "note", baseNote }, { "velocity", 0.8 } }));
    product.now += dandrum::web::noteLeaseMilliseconds;
    product.screen.tick (emit, false);
    product.loudest (releaseBlocks);
    require (product.loudest (10) < 1.0e-4f, "a hidden page that has gone quiet loses its notes");
}
} // namespace

int main()
{
    const juce::ScopedJuceInitialiser_GUI juceLibrary;
    const std::pair<const char*, void (*)()> tests[] {
        { "a page starts and ends a note", aPageStartsAndEndsANote },
        { "a quiet page loses its notes", aQuietPageLosesItsNotes },
        { "a page reads the state and the controls", aPageReadsTheStateAndTheControls },
        { "a page sets a control as a host's editor would", aPageSetsAControlAsAHostsEditorWould },
        { "a page is told of each control once and then of changes", aPageIsToldOfEachControlOnceAndThenOfChanges },
        { "a hidden page is told when it shows", aHiddenPageIsToldWhenItShows },
    };
    auto failures = 0;
    for (const auto& [name, test] : tests)
    {
        try
        {
            test();
            std::cout << "ok   " << name << '\n';
        }
        catch (const std::exception& error)
        {
            ++failures;
            std::cout << "FAIL " << name << ": " << error.what() << '\n';
        }
    }
    return failures == 0 ? 0 : 1;
}
