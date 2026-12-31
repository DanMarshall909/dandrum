// Starts Dandrum Starter App as its own main does, with a test device in place of the sound card: the app opens the
// device, plays a note its screen starts, and stops. The starting sound is a sine wave with an envelope, whose
// samples can be worked out without the engine.
#include "ProductApp.h"
#include "ProductAppChecks.h"
#include "ProductEntry.h"
#include "ProductScreen.h"
#include "ScreenNotes.h"

namespace
{
using namespace product_app_checks;
namespace calls = dandrum::screen_calls;

constexpr double level = 0.25;      // the default of `level` in products/starter-app/patch.yaml
constexpr int attackFrames = 240;   // the default attack of 5 ms at 48 kHz
constexpr int comparedFrames = 1216;
// A 32-bit phase drifts from the ideal by about 2e-5 over these frames.
constexpr float tolerance = 5.0e-5f;
constexpr int releaseBlocks = 400;  // longer than the default release of 250 ms
constexpr float quiet = 1.0e-4f;
// An oscillator's pitch is a ratio of 220 Hz and a voice's note is a ratio of 1 at
// note 60 (.agents/skills/dandrum-make-a-sound), so note 60 sounds at 220 Hz.
constexpr int baseNote = 60;
constexpr double baseHz = 220.0;
constexpr float velocity = 0.8f;
constexpr double midiPatienceMilliseconds = 5000.0;
constexpr const char* keyboardName = "Dandrum Starter App test keyboard";

juce::var noteValues (int note, bool withVelocity)
{
    auto* values = new juce::DynamicObject();
    values->setProperty ("note", note);
    if (withVelocity)
        values->setProperty ("velocity", velocity);
    return juce::var (values);
}

/// The app, started on the test's device, with a screen whose clock the test moves.
struct Started
{
    Started() : app (patch_player::createProduct()), screen (app.processor(), [this] { return now; })
    {
        require (app.start (devices.manager).isEmpty(), "the app opens the audio output");
        require (app.isRunning() && devices.device != nullptr && devices.device->isPlaying(), "and plays through it");
        require (app.processor().errorText().isEmpty(), "its patch loads: " + app.processor().errorText());
    }

    /// A call as the app's page makes it.
    void call (const char* name, const juce::var& values)
    {
        const auto answer = calls::dispatch (screen, name, values);
        require (answer["ok"], juce::String (name) + " should be accepted: " + juce::JSON::toString (answer, true));
    }

    TestDevices devices;
    product_app::ProductApp app;
    double now = 0.0;
    patch_player::ProductScreen screen;
};

void theAppStartsPlaysANoteFromItsScreenAndStops()
{
    Started started;
    auto& devices = started.devices;
    require (started.app.processor().getName() == DANDRUM_PRODUCT_TITLE, "the app is the product, under its own title");
    require (devices.loudest (10) <= 0.0f, "the app is silent before a note");

    const auto note = baseNote + 12;
    const auto hz = baseHz * std::pow (2.0, (note - baseNote) / 12.0);
    started.call (calls::calls::call_noteOn, noteValues (note, true));
    for (int frame = 0; frame < comparedFrames; frame += blockSize)
    {
        const auto& block = devices.device->play();
        for (int index = 0; index < blockSize; ++index)
        {
            const auto at = frame + index;
            // The envelope rises in a straight line over the attack, then holds at the sustain of 1.
            const auto expected = static_cast<float> (level * juce::jmin (1.0, at / double (attackFrames))
                                                      * std::sin (2.0 * std::acos (-1.0) * hz * at / sampleRate));
            for (int channel = 0; channel < outputChannels; ++channel)
                require (std::abs (block.getSample (channel, index) - expected) <= tolerance,
                         "frame " + juce::String (at) + ", channel " + juce::String (channel) + " should be "
                             + juce::String (expected, 6) + ", got " + juce::String (block.getSample (channel, index), 6));
        }
    }

    started.call (calls::calls::call_noteOff, noteValues (note, false));
    devices.loudest (releaseBlocks);
    require (devices.loudest (10) < quiet, "the note ends when the screen ends it");

    started.app.stop();
    require (! started.app.isRunning() && devices.device == nullptr, "stopping the app closes the audio output");
    started.app.stop(); // stopping twice is harmless
}

void aScreenThatStopsAnsweringLosesItsNote()
{
    Started started;
    started.call (calls::calls::call_noteOn, noteValues (baseNote, true));
    require (started.devices.loudest (20) > 0.02f, "the note sounds");
    started.now += dandrum::web::noteLeaseMilliseconds;
    started.screen.tick ([] (const char*, const juce::var&) {});
    started.devices.loudest (releaseBlocks);
    require (started.devices.loudest (10) < quiet, "a screen that has gone quiet for the lease loses its note");
}

/// Renders until the app sounds, or falls quiet, for as long as a key press may take to arrive.
bool becomes (TestDevices& devices, bool sounding)
{
    const auto deadline = juce::Time::getMillisecondCounterHiRes() + midiPatienceMilliseconds;
    while (juce::Time::getMillisecondCounterHiRes() < deadline)
    {
        const auto peak = devices.loudest (20);
        if (sounding ? peak > 0.02f : peak < quiet)
            return true;
        juce::Thread::sleep (5);
    }
    return false;
}

void aMidiKeyboardPlaysTheApp()
{
    // A keyboard of the test's own: a MIDI port other programs can listen to, as a plugged-in keyboard is.
    const auto keyboard = juce::MidiOutput::createNewDevice (keyboardName);
    const auto inputs = juce::MidiInput::getAvailableDevices();
    if (keyboard == nullptr || std::none_of (inputs.begin(), inputs.end(), [] (const auto& input) { return input.name.contains (keyboardName); }))
    {
        std::cout << "skip a MIDI keyboard plays the app: this machine lets a program make no MIDI port\n";
        return;
    }
    Started started;
    require (started.devices.loudest (10) <= 0.0f, "the app is silent before a key is pressed");
    keyboard->sendMessageNow (juce::MidiMessage::noteOn (1, baseNote, velocity));
    require (becomes (started.devices, true), "a key pressed on a MIDI keyboard sounds");
    keyboard->sendMessageNow (juce::MidiMessage::noteOff (1, baseNote));
    require (becomes (started.devices, false), "and ends when the key is let go");
}

void theAppStartsOnAMachineWithNoAudioOutput()
{
    juce::AudioDeviceManager none;
    none.addAudioDeviceType (std::make_unique<TestDeviceType> ([] (TestDevice*) {}, false));
    product_app::ProductApp app (patch_player::createProduct());
    app.start (none); // whatever it reports, the app is there to show its page
    require (app.isRunning() && none.getCurrentAudioDevice() == nullptr, "an app with no audio output still starts");
    app.stop();
    require (! app.isRunning(), "and stops");
}
} // namespace

int main()
{
    const juce::ScopedJuceInitialiser_GUI juceLibrary;
    return run ({
        { "the app starts, plays a note from its screen and stops", theAppStartsPlaysANoteFromItsScreenAndStops },
        { "a screen that stops answering loses its note", aScreenThatStopsAnsweringLosesItsNote },
        { "a MIDI keyboard plays the app", aMidiKeyboardPlaysTheApp },
        { "the app starts on a machine with no audio output", theAppStartsOnAMachineWithNoAudioOutput },
    });
}
