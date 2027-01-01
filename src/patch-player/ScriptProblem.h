#pragma once

#include <array>

#include <juce_core/juce_core.h>

namespace patch_player
{
/// Reads the next text that the engine holds on what went wrong in a script, or nothing. `take` is given a buffer and
/// its size and gives the length of the text.
template <typename Take>
juce::String scriptProblem (Take&& take)
{
    std::array<char, 1024> text; // the engine's are shorter
    const auto length = take (text.data(), text.size());
    return juce::String::fromUTF8 (text.data(), static_cast<int> (length));
}
} // namespace patch_player
