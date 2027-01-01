#pragma once

#include <cstdint>

#include <juce_core/juce_core.h>

namespace patch_player
{
inline constexpr int knobCount = 32;
inline constexpr int auxOutputCount = 3;
inline constexpr int controllerCount = 128;

/// The range of a control input. A knob, controller or bend covers it from end to
/// end. A range of positive values that spans a factor of 100 or more, such as a
/// time or a frequency, is spread logarithmically.
struct ControlRange
{
    float minimum = 0.0f, maximum = 1.0f;

    static constexpr float logarithmicSpan = 100.0f;
    bool isLogarithmic() const noexcept { return minimum > 0.0f && maximum / minimum >= logarithmicSpan; }
    float fromNormalised (float normalised) const noexcept;
    float toNormalised (float value) const noexcept; // limited to 0..1
    bool contains (float value) const noexcept { return value >= minimum && value <= maximum; }
    juce::String format (float value) const;
};

/// What drives one of the patch's control inputs.
struct ControlSource
{
    enum class Kind : std::uint8_t
    {
        portDefault,
        knob,
        controller,
        pitchBend,
        pressure
    };

    Kind kind = Kind::portDefault;
    int number = 0; // of the knob or MIDI controller

    // One integer fits an atomic, a menu item and saved state.
    static constexpr int kindScale = 1000;
    constexpr int toCode() const noexcept { return static_cast<int> (kind) * kindScale + number; }

    static constexpr ControlSource fromCode (int code) noexcept
    {
        const auto kindIndex = code / kindScale;
        const auto number = code % kindScale;
        if (code < 0 || kindIndex > static_cast<int> (Kind::pressure))
            return {};
        const ControlSource source { static_cast<Kind> (kindIndex), number };
        const auto limit = source.kind == Kind::knob         ? knobCount
                           : source.kind == Kind::controller ? controllerCount
                                                             : 1;
        return number < limit ? source : ControlSource {};
    }

    static constexpr ControlSource knob (int index) noexcept { return { Kind::knob, index }; }
    static constexpr ControlSource controller (int index) noexcept { return { Kind::controller, index }; }

    bool operator== (const ControlSource&) const = default;
};

/// Which host input feeds one of the patch's audio inputs.
enum class AudioSource : int
{
    none,
    track,
    sidechain,
    count
};

/// Which host output one of the patch's audio outputs is added to.
enum class AudioTarget : int
{
    none,
    main,
    mainLeft,
    mainRight,
    firstAux,
    count = firstAux + auxOutputCount
};

/// Marks a control output that sends no MIDI controller.
inline constexpr int noController = -1;

juce::String describe (ControlSource source);
juce::String describe (AudioSource source);
juce::String describe (AudioTarget target);
} // namespace patch_player
