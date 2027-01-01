// Shows the page at an address in a real JUCE web view and prints the page's text on a line of its own each time it
// changes, so that a test can see what a person would. It ends when its input does.
//
// It needs a display, and exits with 77 where there is none.
#include <csignal>
#include <cstdlib>
#include <iostream>
#include <string>
#include <thread>

#include <juce_gui_extra/juce_gui_extra.h>

namespace
{
constexpr int noDisplay = 77;
constexpr int looksPerSecond = 20;

class Viewer final : public juce::JUCEApplication, private juce::Timer
{
public:
    const juce::String getApplicationName() override { return "Dandrum studio page viewer"; }
    const juce::String getApplicationVersion() override { return "1"; }

    void initialise (const juce::String&) override
    {
        browser = std::make_unique<juce::WebBrowserComponent> (
            juce::WebBrowserComponent::Options {}.withNativeIntegrationEnabled());
        browser->setSize (480, 320);
        browser->addToDesktop (juce::ComponentPeer::windowHasTitleBar);
        browser->setVisible (true);
        browser->goToURL (getCommandLineParameterArray()[0]);
        // The program that started this one ends it by closing its input, or by ending itself.
        std::thread ([] {
            for (std::string line; std::getline (std::cin, line);) {}
            juce::MessageManager::callAsync ([] { quit(); });
        }).detach();
        startTimerHz (looksPerSecond);
    }

    void shutdown() override
    {
        stopTimer();
        browser.reset();
    }

private:
    void timerCallback() override
    {
        browser->evaluateJavascript ("document.body ? document.body.innerText : ''", [this] (const auto& answer) {
            if (const auto* text = answer.getResult(); text != nullptr && text->toString() != shown)
            {
                shown = text->toString();
                std::cout << shown.replaceCharacter ('\n', ' ').trim() << std::endl;
            }
        });
    }

    std::unique_ptr<juce::WebBrowserComponent> browser;
    juce::String shown;
};
} // namespace

int main (int argc, char** argv)
{
   #if JUCE_LINUX
    if (std::getenv ("DISPLAY") == nullptr)
        return noDisplay;
    std::signal (SIGPIPE, SIG_IGN);
   #endif
    juce::JUCEApplicationBase::createInstance = []() -> juce::JUCEApplicationBase* { return new Viewer(); };
    return juce::JUCEApplicationBase::main (argc, const_cast<const char**> (argv));
}
