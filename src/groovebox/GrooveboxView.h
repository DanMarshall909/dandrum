#pragma once

#include <functional>
#include <memory>

#include <juce_audio_utils/juce_audio_utils.h>

#include "GrooveboxEngine.h"

namespace groovebox
{
/// What the panel asks of the app around it.
struct GrooveboxActions
{
    std::function<void()> newProject, open, save, saveAs, showDevices, scanPlugins;
    /// Opens the drum pad screen. Left empty where there is none, and the panel then has no Pads button.
    std::function<void()> showPads;
};

/// The groovebox's panel. It shows the engine's `View` and sends commands. Its
/// parts have the component IDs below, for tests.
class GrooveboxView final : public juce::Component, private juce::Timer
{
public:
    GrooveboxView (GrooveboxEngine& engineToUse, PluginLibrary& libraryToUse, juce::MidiKeyboardState& keys,
                   GrooveboxActions actionsToUse);
    ~GrooveboxView() override;

    /// Brings the panel up to date; its timer does this while the app runs.
    void refresh();
    /// Shows a message until the next click.
    void showMessage (const juce::String& message);
    /// Call before the plugins of the project go away.
    void closePluginWindows();

    void paint (juce::Graphics& g) override;
    void resized() override;
    bool keyPressed (const juce::KeyPress& key) override;

    static constexpr int defaultWidth = 1100;
    static constexpr int defaultHeight = 720;
    static constexpr int minimumWidth = 900;
    static constexpr int minimumHeight = 640;
    /// The largest any window of the app is allowed to grow.
    static constexpr int maximumWidth = 4000;
    static constexpr int maximumHeight = 3000;

    static constexpr const char* playId = "play";
    static constexpr const char* stopId = "stop";
    static constexpr const char* recordId = "record";
    static constexpr const char* undoId = "undo";
    static constexpr const char* padsId = "pads";
    static constexpr const char* songId = "song";
    static constexpr const char* addSectionId = "add-section";
    static constexpr const char* arrangementId = "arrangement";
    static juce::String stepId (int index) { return "step" + juce::String (index); }
    static juce::String pageId (int index) { return "page" + juce::String (index); }
    static juce::String trackId (int index) { return "track" + juce::String (index); }
    static juce::String patternId (int index) { return "pattern" + juce::String (index); }
    static juce::String knobId (int index) { return "knob" + juce::String (index); }

private:
    class Panel;
    void timerCallback() override;

    std::unique_ptr<Panel> panel;
};
} // namespace groovebox
