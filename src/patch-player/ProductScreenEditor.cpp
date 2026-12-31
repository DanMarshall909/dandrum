#include "ProductScreenEditor.h"

#include <juce_gui_extra/juce_gui_extra.h>

#include "Bindings.h" // the product's own generated bindings: each product builds this file with its own
#include "NativeFunctionBootstrap.h"
#include "ProductScreen.h"
#include "ScreenCalls.h"
#include "ScreenEventPump.h"

namespace patch_player
{
namespace
{
constexpr int defaultWidth = 520;
constexpr int defaultHeight = 420;
constexpr int minimumWidth = 320;
constexpr int minimumHeight = 240;
constexpr int maximumWidth = 1920;
constexpr int maximumHeight = 1200;
#if JUCE_WINDOWS
constexpr const char* webViewDataFolder = "dandrum-product-webview2";
#endif

juce::WebBrowserComponent::Options pageOptions (dandrum::web::EmbeddedPage page)
{
    using Options = juce::WebBrowserComponent::Options;
    auto options = Options {}
                       .withNativeIntegrationEnabled()
                       .withUserScript (dandrum::web::nativeFunctionBootstrap)
                       .withResourceProvider ([page] (const juce::String& path) -> std::optional<juce::WebBrowserComponent::Resource>
                       {
                           if (auto file = page.file (path))
                               return juce::WebBrowserComponent::Resource { std::move (file->bytes), file->mimeType };
                           return std::nullopt;
                       });
   #if JUCE_WINDOWS
    // The default browser on Windows cannot carry the messages; WebView2 can.
    options = options.withBackend (Options::Backend::webview2)
                  .withWinWebView2Options (Options::WinWebView2 {}.withUserDataFolder (
                      juce::File::getSpecialLocation (juce::File::tempDirectory).getChildFile (webViewDataFolder)));
   #endif
    return options;
}

/// Shows the page and answers it. Everything here runs on the message thread.
class ProductScreenEditor final : public juce::AudioProcessorEditor
{
public:
    ProductScreenEditor (PatchPlayerProcessor& processorToShow, dandrum::web::EmbeddedPage page)
        : AudioProcessorEditor (processorToShow),
          screen (processorToShow),
          browser (dandrum::screen_bindings::withCalls (dandrum::screen_calls::withCalls (pageOptions (page), screen)))
    {
        addAndMakeVisible (browser);
        setResizable (true, true);
        setResizeLimits (minimumWidth, minimumHeight, maximumWidth, maximumHeight);
        setSize (defaultWidth, defaultHeight);
        browser.goToURL (juce::WebBrowserComponent::getResourceProviderRoot());
    }

    /// A key held as the editor closes must not sound on.
    ~ProductScreenEditor() override
    {
        screen.releaseNotes();
    }

    void resized() override { browser.setBounds (getLocalBounds()); }

private:
    /// Run by the pump, thirty times a second, on the message thread.
    void check()
    {
        const auto emit = [this] (const char* event, const juce::var& payload)
        {
            browser.emitEventIfBrowserIsVisible (event, payload);
        };
        // A hidden page is told nothing: what it has not heard is kept until it shows.
        screen.tick (emit, isShowing());
        if (isShowing())
            dandrum::screen_bindings::drainEvents (emit);
    }

    ProductScreen screen;
    juce::WebBrowserComponent browser;
    // Declared last: it stops before the screen and the browser it reaches are gone.
    dandrum::web::ScreenEventPump pump { [this] { check(); } };

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (ProductScreenEditor)
};
} // namespace

juce::AudioProcessorEditor* createProductScreenEditor (PatchPlayerProcessor& processor, dandrum::web::EmbeddedPage page)
{
    return new ProductScreenEditor (processor, page);
}
} // namespace patch_player
