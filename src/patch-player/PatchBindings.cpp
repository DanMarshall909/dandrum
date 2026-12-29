#include "PatchBindings.h"

#include <cmath>

namespace patch_player
{
float ControlRange::fromNormalised (float normalised) const noexcept
{
    return isLogarithmic() ? minimum * std::pow (maximum / minimum, normalised)
                           : minimum + normalised * (maximum - minimum);
}

float ControlRange::toNormalised (float value) const noexcept
{
    const auto limited = juce::jlimit (minimum, maximum, value);
    return isLogarithmic() ? std::log (limited / minimum) / std::log (maximum / minimum)
                           : (limited - minimum) / (maximum - minimum);
}

juce::String ControlRange::format (float value) const
{
    return juce::String (value, maximum - minimum >= 100.0f ? 1 : 3);
}

juce::String describe (ControlSource source)
{
    switch (source.kind)
    {
        case ControlSource::Kind::portDefault: return "Default value";
        case ControlSource::Kind::knob: return "Knob " + juce::String (source.number + 1);
        case ControlSource::Kind::controller: return "MIDI CC " + juce::String (source.number);
        case ControlSource::Kind::pitchBend: return "Pitch bend";
        case ControlSource::Kind::pressure: return "Channel pressure";
    }
    return {};
}

juce::String describe (AudioSource source)
{
    switch (source)
    {
        case AudioSource::none: return "Silence";
        case AudioSource::track: return "Main input";
        case AudioSource::sidechain: return "Sidechain";
        case AudioSource::count: break;
    }
    return {};
}

juce::String describe (AudioTarget target)
{
    switch (target)
    {
        case AudioTarget::none: return "Off";
        case AudioTarget::main: return "Main output";
        case AudioTarget::mainLeft: return "Main left";
        case AudioTarget::mainRight: return "Main right";
        case AudioTarget::firstAux:
        case AudioTarget::count: break;
    }
    return "Aux " + juce::String (static_cast<int> (target) - static_cast<int> (AudioTarget::firstAux) + 1);
}
} // namespace patch_player
