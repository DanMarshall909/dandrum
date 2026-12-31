#include "GrooveboxPadsWindow.h"

#include <cstring>
#include <optional>
#include <vector>

#include <juce_gui_extra/juce_gui_extra.h>

#include "GrooveboxReactBinaryData.h"
#include "GrooveboxScreen.h"
#include "GrooveboxView.h"
#include "../juce-web/NativeFunctionBootstrap.h"

namespace groovebox
{
namespace
{
/// How often the state is looked at for changes and the note lease is checked.
constexpr int checksPerSecond = 30;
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
    auto options = Options {}
                       .withNativeIntegrationEnabled()
                       .withUserScript (dandrum::web::nativeFunctionBootstrap)
                       .withResourceProvider ([] (const juce::String& path) { return pageResource (path); });
   #if JUCE_WINDOWS
    // The default browser on Windows cannot carry the messages; WebView2 can.
    options = options.withBackend (Options::Backend::webview2)
                  .withWinWebView2Options (Options::WinWebView2 {}.withUserDataFolder (
                      juce::File::getSpecialLocation (juce::File::tempDirectory).getChildFile (webViewDataFolder)));
   #endif
    return options;
}

double now()
{
    return juce::Time::getMillisecondCounterHiRes();
}
} // namespace

/// Answers the page's calls, sends the state when it changes, and ends the
/// page's notes when it goes quiet. All of it runs on the message thread.
class GrooveboxPadsWindow::Page final : public juce::Component, private juce::Timer
{
public:
    Page (const GrooveboxEngine& engineToUse, juce::MidiKeyboardState& keys)
        : engine (engineToUse),
          notes (keys),
          browser (pageOptions()
                       .withNativeFunction (screen::noteOnCall, [this] (const Arguments& arguments, Answer answer)
                                            { answer (notes.noteOn (arguments, now())); })
                       .withNativeFunction (screen::noteOffCall, [this] (const Arguments& arguments, Answer answer)
                                            { answer (notes.noteOff (arguments, now())); })
                       .withNativeFunction (screen::noteHeartbeatCall, [this] (const Arguments& arguments, Answer answer)
                                            { answer (notes.heartbeat (arguments, now())); })
                       .withNativeFunction (screen::stateCall, [this] (const Arguments&, Answer answer)
                                            { answer (screen::state (engine.view())); }))
    {
        addAndMakeVisible (browser);
        browser.goToURL (juce::WebBrowserComponent::getResourceProviderRoot());
        startTimerHz (checksPerSecond);
    }

    void resized() override { browser.setBounds (getLocalBounds()); }
    void releaseNotes() { notes.releaseAll(); }

private:
    using Arguments = juce::Array<juce::var>;
    using Answer = juce::WebBrowserComponent::NativeFunctionCompletion;

    void timerCallback() override
    {
        notes.expire (now());
        // A hidden page is told nothing. The feed keeps what it has not sent until the page shows.
        if (! isShowing())
            return;
        if (const auto state = feed.next (engine.view()))
            browser.emitEventIfBrowserIsVisible (screen::stateChangedEvent, *state);
    }

    const GrooveboxEngine& engine;
    screen::NoteSession notes;
    screen::StateFeed feed;
    juce::WebBrowserComponent browser;
};

GrooveboxPadsWindow::GrooveboxPadsWindow (const GrooveboxEngine& engine, juce::MidiKeyboardState& keys)
    : DocumentWindow ("Pads", juce::LookAndFeel::getDefaultLookAndFeel().findColour (backgroundColourId), closeButton)
{
    setUsingNativeTitleBar (true);
    setResizable (true, false);
    setResizeLimits (minimumWidth, minimumHeight, GrooveboxView::maximumWidth, GrooveboxView::maximumHeight);
    page = new Page (engine, keys);
    page->setSize (defaultWidth, defaultHeight);
    setContentOwned (page, true);
    centreWithSize (getWidth(), getHeight());
    setVisible (true);
}

// The page ends its own notes when it is destroyed with the window.
GrooveboxPadsWindow::~GrooveboxPadsWindow() = default;

/// A pad held as the window closes must not sound on.
void GrooveboxPadsWindow::closeButtonPressed()
{
    page->releaseNotes();
    setVisible (false);
}
} // namespace groovebox
