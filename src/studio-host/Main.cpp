// The studio host's program: opens the studio whose folder it is given, plays it and shows its windows.
#include <cstdlib>
#include <iostream>
#include <map>

#include "StudioHost.h"
#include "StudioWindow.h"

namespace
{
using namespace studio_host;

/// What a studio is served with, unless the environment names another: the checkout this was built in.
StudioRuntime installedRuntime (const juce::File& studio)
{
   #if JUCE_MAC
    const auto caches = juce::File::getSpecialLocation (juce::File::userHomeDirectory).getChildFile ("Library/Caches");
   #else
    const juce::File caches (juce::SystemStats::getEnvironmentVariable (
        "XDG_CACHE_HOME", juce::File::getSpecialLocation (juce::File::userHomeDirectory).getChildFile (".cache").getFullPathName()));
   #endif
    return { juce::SystemStats::getEnvironmentVariable ("DANDRUM_NODE", DANDRUM_NODE), juce::File (DANDRUM_STUDIO_RUNTIME),
             caches.getChildFile ("dandrum/studio").getChildFile (juce::String::toHexString (studio.getFullPathName().hashCode64())) };
}

class Application final : public juce::JUCEApplication
{
public:
    const juce::String getApplicationName() override { return JUCE_APPLICATION_NAME_STRING; }
    const juce::String getApplicationVersion() override { return JUCE_APPLICATION_VERSION_STRING; }
    bool moreThanOneInstanceAllowed() override { return true; }

    void initialise (const juce::String&) override
    {
        const auto arguments = getCommandLineParameterArray();
        if (arguments.size() != 1)
            return refuse ("Give the folder of a studio: dandrum-studio <folder>");
        const auto folder = juce::File::getCurrentWorkingDirectory().getChildFile (arguments[0]);
        const auto read = readStudio (folder);
        if (const auto* refusal = std::get_if<juce::String> (&read))
            return refuse (*refusal);
        studio = std::get<StudioDescription> (read);

        host = std::make_unique<StudioHost> (studio, installedRuntime (folder), [] (const auto& line) { std::cerr << line << std::endl; }, devices);
        if (const auto error = host->session().player().error(); error.isNotEmpty())
            return refuse (error);
        const auto error = host->start ([this] (const auto& page) { return askForWindow (page); });
        if (error.isNotEmpty())
            return refuse (error);
        waitForPages();
    }

    void shutdown() override
    {
        windows.clear();
        host.reset();
    }

    void systemRequestedQuit() override { quit(); }

private:
    void refuse (const juce::String& reason)
    {
        std::cerr << reason << std::endl;
        setApplicationReturnValue (1);
        quit();
    }

    void waitForPages()
    {
        constexpr int lookAgain = 20;
        if (host == nullptr)
            return;
        if (! host->session().waitUntilReady (0))
            return juce::Timer::callAfterDelay (lookAgain, [this] { waitForPages(); });
        for (const auto& window : studio.windows)
            show (window);
    }

    /// Called from any thread.
    juce::String askForWindow (const juce::String& page)
    {
        juce::StringArray pages;
        for (const auto& window : studio.windows)
        {
            if (window.page == page)
                return juce::MessageManager::callAsync ([this, window] { show (window); }), juce::String();
            pages.add (window.page);
        }
        return "There is no window \"" + page + "\". The windows are: " + pages.joinIntoString (", ") + ".";
    }

    void show (const StudioDescription::Window& window)
    {
        if (host == nullptr || host->session().pages().isEmpty())
            return;
        auto& shown = windows[window.page];
        if (shown == nullptr)
            shown = std::make_unique<StudioWindow> (window.title, host->session().pages() + juce::URL::addEscapeChars (window.page, false) + "/",
                                                    [this, page = window.page] { close (page); });
        shown->toFront (true);
    }

    void close (const juce::String& page)
    {
        // Not at once, as the window is what calls this.
        juce::MessageManager::callAsync ([this, page] {
            windows.erase (page);
            if (windows.empty())
                quit();
        });
    }

    StudioDescription studio;
    juce::AudioDeviceManager devices;
    std::unique_ptr<StudioHost> host;
    std::map<juce::String, std::unique_ptr<StudioWindow>> windows;
};
} // namespace

int main (int argc, char** argv)
{
    juce::JUCEApplicationBase::createInstance = []() -> juce::JUCEApplicationBase* { return new Application(); };
    return juce::JUCEApplicationBase::main (argc, const_cast<const char**> (argv));
}
