// Checks the built Dandrum Starter Instrument: a sine wave with an envelope, whose
// samples can be worked out without the engine.
#include "ProductHostChecks.h"

namespace
{
using namespace product_host;
// The order of the control inputs in products/starter-instrument/patch.yaml.
const juce::StringArray controls { "attack_ms", "decay_ms", "sustain", "release_ms", "level" };
constexpr int levelKnob = 4;
constexpr double level = 0.25;      // the default of `level`
constexpr int attackFrames = 240;   // the default attack of 5 ms at 48 kHz
constexpr int comparedFrames = 1200;
// A 32-bit phase drifts from the ideal by about 2e-5 over these frames.
constexpr float tolerance = 5.0e-5f;
constexpr int releaseBlocks = 400;  // longer than the default release of 250 ms
// An oscillator's pitch is a ratio of 220 Hz and a voice's note is a ratio of 1 at
// note 60 (.agents/skills/dandrum-make-a-sound), so note 60 sounds at 220 Hz.
constexpr int baseNote = 60;
constexpr double baseHz = 220.0;

double idealSample (int note, int frame, double envelope)
{
    const auto hz = baseHz * std::pow (2.0, (note - baseNote) / 12.0);
    return level * envelope * std::sin (2.0 * std::acos (-1.0) * hz * frame / sampleRate);
}
} // namespace

int main (int argc, char** argv)
{
    return run (argc, argv, [] (auto& format, const auto& instrument)
    {
        requireListedAs (instrument, DANDRUM_PRODUCT_TITLE, true);
        for (const auto note : { baseNote, baseNote + 12 })
        {
            Hosted hosted (format, instrument);
            requireParameters (hosted, controls);
            hosted.settle();
            require (hosted.play().getMagnitude (0, blockSize) <= 0.0f, "the instrument is silent before a note");

            const auto noteOn = juce::MidiMessage::noteOn (1, note, 0.8f);
            for (int frame = 0; frame < comparedFrames; frame += blockSize)
            {
                const auto& block = hosted.play (0.0f, 0.0f, frame == 0 ? &noteOn : nullptr);
                for (int index = 0; index < blockSize; ++index)
                {
                    const auto at = frame + index;
                    // The envelope rises in a straight line over the attack, then holds at the sustain of 1.
                    const auto expected = static_cast<float> (idealSample (note, at, juce::jmin (1.0, at / double (attackFrames))));
                    for (int channel = 0; channel < 2; ++channel)
                        require (std::abs (block.getSample (channel, index) - expected) <= tolerance,
                                 "note " + juce::String (note) + ", frame " + juce::String (at) + ", channel " + juce::String (channel)
                                     + " should be " + juce::String (expected, 6) + ", got "
                                     + juce::String (block.getSample (channel, index), 6));
                }
            }

            const auto noteOff = juce::MidiMessage::noteOff (1, note);
            hosted.play (0.0f, 0.0f, &noteOff);
            for (int block = 0; block < releaseBlocks; ++block)
                hosted.play();
            require (hosted.play().getMagnitude (0, blockSize) < 1.0e-4f, "the note ends after its release");
            requireStateRestores (hosted, levelKnob);
        }
    });
}
