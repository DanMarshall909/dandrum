// Checks the built Dandrum Starter Effect: a level control, whose output is its input times
// the level.
#include "ProductHostChecks.h"

namespace
{
using namespace product_host;
// The order of the control inputs in products/starter-effect/patch.yaml.
const juce::StringArray controls { "level" };
constexpr int levelKnob = 0;
constexpr float level = 0.5f; // the default of `level`
constexpr float leftImpulse = 0.5f;
constexpr float rightImpulse = -0.25f;
constexpr float tolerance = 1.0e-6f;
} // namespace

int main (int argc, char** argv)
{
    return run (argc, argv, [] (auto& format, const auto& effect)
    {
        requireListedAs (effect, DANDRUM_PRODUCT_TITLE, false);
        Hosted hosted (format, effect);
        requireParameters (hosted, controls);
        hosted.settle();

        const auto& block = hosted.play (leftImpulse, rightImpulse);
        const auto left = block.getSample (0, 0), right = block.getSample (1, 0);
        require (std::abs (left - leftImpulse * level) <= tolerance && std::abs (right - rightImpulse * level) <= tolerance,
                 "the impulse should come out as " + juce::String (leftImpulse * level, 6) + ", "
                     + juce::String (rightImpulse * level, 6) + ", got " + juce::String (left, 6) + ", " + juce::String (right, 6));
        require (block.getMagnitude (0, 1, blockSize - 1) <= tolerance, "a level control adds nothing after the impulse");
        requireStateRestores (hosted, levelKnob);
    });
}
