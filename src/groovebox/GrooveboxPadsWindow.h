#pragma once

#include <memory>

#include <juce_audio_utils/juce_audio_utils.h>

#include "GrooveboxEngine.h"

namespace groovebox
{
/// The drum pad screen: a web page that plays `keys` through the calls in
/// `GrooveboxScreen.h`. Only in builds with a browser.
class GrooveboxPadsWindow final : public juce::DocumentWindow
{
public:
    GrooveboxPadsWindow (const GrooveboxEngine& engine, juce::MidiKeyboardState& keys);
    ~GrooveboxPadsWindow() override;

    void closeButtonPressed() override;

    static constexpr int defaultWidth = 460;
    static constexpr int defaultHeight = 520;
    static constexpr int minimumWidth = 300;
    static constexpr int minimumHeight = 340;

private:
    class Page;
    /// Owned by the window as its content.
    Page* page = nullptr;
};
} // namespace groovebox
