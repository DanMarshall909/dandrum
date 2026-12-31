// Checks the built Dandrum Filter against the plugin it rebuilds: the filter of
// spikes/filter-ui.
#include "ProductHostChecks.h"

namespace
{
using namespace product_host;
constexpr float leftImpulse = 0.5f;
constexpr float rightImpulse = -0.25f;
constexpr float tolerance = 1.0e-5f;
constexpr int lowPassKnob = 5;
// The order of the control inputs in products/filter/patch.yaml.
const juce::StringArray controls { "hp_frequency", "hp_q", "bell_frequency", "bell_q", "bell_gain", "lp_frequency", "lp_q" };
} // namespace

int main (int argc, char** argv)
{
    return run (argc, argv, [] (auto& format, const auto& filter)
    {
        requireListedAs (filter, DANDRUM_PRODUCT_TITLE, false);
        Hosted hosted (format, filter);
        requireParameters (hosted, controls);
        hosted.settle();

        // The values FilterSpikeEngineTest.cpp asserts: the first sample of an RBJ
        // high-pass at 100 Hz into a low-pass at 8 kHz, at 48 kHz and a Q of sqrt(0.5).
        const auto omega = 2.0 * std::acos (-1.0) * 100.0 / sampleRate;
        const auto highPass = (1.0 + std::cos (omega)) * 0.5 / (1.0 + std::sin (omega) / (2.0 * std::sqrt (0.5)));
        const auto lowPass = 0.25 / (1.0 + std::sqrt (3.0 / 8.0));
        const auto expectedLeft = static_cast<float> (leftImpulse * highPass * lowPass);
        const auto expectedRight = static_cast<float> (rightImpulse * highPass * lowPass);
        const auto& block = hosted.play (leftImpulse, rightImpulse);
        const auto left = block.getSample (0, 0), right = block.getSample (1, 0);
        require (std::abs (left - expectedLeft) <= tolerance && std::abs (right - expectedRight) <= tolerance,
                 "the impulse should come out as " + juce::String (expectedLeft, 6) + ", " + juce::String (expectedRight, 6)
                     + ", got " + juce::String (left, 6) + ", " + juce::String (right, 6));
        requireStateRestores (hosted, lowPassKnob);
    });
}
