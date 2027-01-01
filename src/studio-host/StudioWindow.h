#pragma once

#include <functional>

#include <juce_gui_extra/juce_gui_extra.h>

namespace studio_host
{
/// One window of a studio, which shows a page and nothing else. It holds nothing that plays.
class StudioWindow final : public juce::DocumentWindow
{
public:
    static constexpr int startWidth = 960, startHeight = 640;

    StudioWindow (const juce::String& title, const juce::String& address, std::function<void()> closed)
        : DocumentWindow (title, juce::Colours::black, allButtons), whenClosed (std::move (closed))
    {
        auto browser = std::make_unique<Page> (address.upToFirstOccurrenceOf ("/pages/", true, false));
        page = browser.get();
        page->setSize (startWidth, startHeight);
        setUsingNativeTitleBar (true);
        setResizable (true, false);
        setContentOwned (browser.release(), true);
        centreWithSize (getWidth(), getHeight());
        setVisible (true);
        page->goToURL (address);
    }

    void closeButtonPressed() override { whenClosed(); }
    juce::WebBrowserComponent& browser() noexcept { return *page; }

private:
    struct Page final : juce::WebBrowserComponent
    {
        explicit Page (juce::String address) : WebBrowserComponent (Options {}.withNativeIntegrationEnabled()), studio (std::move (address)) {}
        /// The window shows the studio's pages. Anything else belongs in the person's own browser.
        bool pageAboutToLoad (const juce::String& address) override
        {
            if (address.startsWith (studio) || address == "about:blank")
                return true;
            if (address.startsWith ("http"))
                juce::URL (address).launchInDefaultBrowser();
            return false;
        }
        const juce::String studio;
    };

    Page* page = nullptr;
    const std::function<void()> whenClosed;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (StudioWindow)
};
} // namespace studio_host
