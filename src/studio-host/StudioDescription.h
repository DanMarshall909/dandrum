#pragma once

#include <variant>
#include <vector>

#include <juce_core/juce_core.h>

namespace studio_host
{
/// A studio as its `studio.yaml` describes it. Rust reads and checks the file; this is what it found.
struct StudioDescription
{
    struct Track
    {
        juce::String name;
        juce::File patch;
        float level;
    };
    struct Window
    {
        juce::String page, title;
    };

    static constexpr const char* file = "studio.yaml";

    juce::File folder;
    juce::String title, script, live; // `live` is empty if keys play no track
    std::vector<Track> tracks;
    std::vector<Window> windows;
    juce::var bindings; // a list, as Rust read it and takes it
};

/// The studio in a folder, or why it is refused.
std::variant<StudioDescription, juce::String> readStudio (const juce::File& folder);
} // namespace studio_host
