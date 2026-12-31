#include "GrooveboxPadsWindow.h"

#include <cstring>
#include <optional>
#include <vector>

#include <juce_gui_extra/juce_gui_extra.h>

#include "GrooveboxReactBinaryData.h"
#include "GrooveboxScreen.h"
#include "GrooveboxView.h"

namespace groovebox
{
namespace
{
constexpr int statesPerSecond = 30;
#if JUCE_WINDOWS
constexpr const char* webViewDataFolder = "dandrum-groovebox-webview2";
#endif

/// The built page in `web/groovebox/dist`, by the path the browser asks for.
std::optional<juce::WebBrowserComponent::Resource> pageResource (const juce::String& path)
{
    struct File
    {
        const char* path;
        const char* name;
        const char* mime;
    };
    static constexpr File files[] = { { "/", "index_html", "text/html" },
                                      { "/index.html", "index_html", "text/html" },
                                      { "/app.js", "app_js", "text/javascript" },
                                      { "/app.css", "app_css", "text/css" } };
    for (const auto& file : files)
    {
        if (path != file.path)
            continue;
        int size = 0;
        const auto* data = GrooveboxReactBinaryData::getNamedResource (file.name, size);
        if (data == nullptr || size <= 0)
            return std::nullopt;
        std::vector<std::byte> bytes (static_cast<std::size_t> (size));
        std::memcpy (bytes.data(), data, bytes.size());
        return juce::WebBrowserComponent::Resource { std::move (bytes), file.mime };
    }
    return std::nullopt;
}

juce::WebBrowserComponent::Options pageOptions()
{
    using Options = juce::WebBrowserComponent::Options;
    auto options = Options {}.withNativeIntegrationEnabled().withResourceProvider (
        [] (const juce::String& path) { return pageResource (path); });
   #if JUCE_WINDOWS
    // The default browser on Windows cannot carry the messages; WebView2 can.
    options = options.withBackend (Options::Backend::webview2)
                  .withWinWebView2Options (Options::WinWebView2 {}.withUserDataFolder (
                      juce::File::getSpecialLocation (juce::File::tempDirectory).getChildFile (webViewDataFolder)));
   #endif
    return options;
}
} // namespace

/// Sends the state when it changes and when the page says it is ready, and plays
/// the notes the page sends.
class GrooveboxPadsWindow::Page final : public juce::Component, private juce::Timer
{
public:
    Page (const GrooveboxEngine& engineToUse, juce::MidiKeyboardState& keysToUse)
        : engine (engineToUse),
          keys (keysToUse),
          browser (pageOptions()
                       .withEventListener (screen::noteEvent,
                                           [this] (const juce::var& message) { screen::receive (message.toString(), keys); })
                       .withEventListener (screen::readyEvent, [this] (const juce::var&) { feed.resend(); }))
    {
        addAndMakeVisible (browser);
        browser.goToURL (juce::WebBrowserComponent::getResourceProviderRoot());
        startTimerHz (statesPerSecond);
    }

    void resized() override { browser.setBounds (getLocalBounds()); }

private:
    void timerCallback() override
    {
        // A hidden page is told nothing. The feed keeps what it has not sent until the page shows.
        if (! isShowing())
            return;
        if (const auto state = feed.next (engine.view()))
            browser.emitEventIfBrowserIsVisible (screen::stateEvent, *state);
    }

    const GrooveboxEngine& engine;
    juce::MidiKeyboardState& keys;
    screen::StateFeed feed;
    juce::WebBrowserComponent browser;
};

GrooveboxPadsWindow::GrooveboxPadsWindow (const GrooveboxEngine& engine, juce::MidiKeyboardState& keysToUse)
    : DocumentWindow ("Pads", juce::LookAndFeel::getDefaultLookAndFeel().findColour (backgroundColourId), closeButton),
      keys (keysToUse)
{
    setUsingNativeTitleBar (true);
    setResizable (true, false);
    setResizeLimits (minimumWidth, minimumHeight, GrooveboxView::maximumWidth, GrooveboxView::maximumHeight);
    auto* page = new Page (engine, keys);
    page->setSize (defaultWidth, defaultHeight);
    setContentOwned (page, true);
    centreWithSize (getWidth(), getHeight());
    setVisible (true);
}

GrooveboxPadsWindow::~GrooveboxPadsWindow()
{
    screen::releaseAll (keys);
}

/// A pad held as the window closes must not sound on.
void GrooveboxPadsWindow::closeButtonPressed()
{
    screen::releaseAll (keys);
    setVisible (false);
}
} // namespace groovebox
