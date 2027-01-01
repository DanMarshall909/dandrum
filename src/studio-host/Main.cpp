// The studio host's program. Given a folder it opens that studio, plays it and shows its windows. `render` plays one
// with no sound card and no display.
#include <cstdlib>
#include <iostream>
#include <map>

#include "StudioHost.h"
#include "StudioLog.h"
#include "StudioRender.h"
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
    // The one that the host was built with may have been taken away since.
    const auto node = juce::File (DANDRUM_NODE).existsAsFile() ? DANDRUM_NODE : "node";
    return { juce::SystemStats::getEnvironmentVariable ("DANDRUM_NODE", node), juce::File (DANDRUM_STUDIO_RUNTIME),
             caches.getChildFile ("dandrum/studio").getChildFile (juce::String::toHexString (studio.getFullPathName().hashCode64())) };
}

constexpr const char* usage = "Give the folder of a studio:\n"
                              "  dandrum-studio <folder>                           opens it\n"
                              "  dandrum-studio render <folder> --bars <number>    writes what it plays into its render folder\n"
                              "      --midi-output <name>                          and as if this device were connected\n"
                              "  dandrum-studio check [folder]                     says what a studio needs and is missing here";
constexpr const char *renderCommand = "render", *checkCommand = "check";

/// Does one of the commands that Rust knows, all on a studio's history. Nothing if it is none of them.
/// The words are as the system gave them, as a file's name need not be text.
std::optional<int> changeHistory (const char* const* words, int count)
{
    const auto [isError, text] = studio_command (words, static_cast<std::size_t> (count));
    if (text == nullptr)
        return std::nullopt;
    (isError ? std::cerr : std::cout) << text << std::endl;
    studio_text_free (text);
    return isError ? 1 : 0;
}

juce::String allUsage()
{
    const auto commands = studio_command_usage();
    const auto text = juce::String (usage) + "\n" + juce::String::fromUTF8 (commands.text);
    studio_text_free (commands.text);
    return text;
}

juce::File folderNamed (const juce::String& path) { return juce::File::getCurrentWorkingDirectory().getChildFile (path); }

void tell (const juce::String& line) { std::cerr << line << std::endl; }

/// The program's exit code for `render <folder> --bars <number>`, with any number of `--midi-output <name>` after it.
int render (const juce::StringArray& words)
{
    if (words.size() < 4 || words.size() % 2 != 0 || words[2] != "--bars" || ! words[3].containsOnly ("0123456789"))
        return tell (allUsage()), 1;
    juce::StringArray midiOutputs;
    for (int index = 4; index < words.size(); index += 2)
    {
        if (words[index] != "--midi-output")
            return tell (allUsage()), 1;
        midiOutputs.add (words[index + 1]);
    }
    const juce::ScopedJuceInitialiser_GUI juce; // the patches' timers need it. It opens no display
    const auto folder = folderNamed (words[1]);
    const auto studio = readStudio (folder);
    const auto* refusal = std::get_if<juce::String> (&studio);
    const auto error = refusal != nullptr
                           ? *refusal
                           : renderStudio (std::get<StudioDescription> (studio), installedRuntime (folder), words[3].getIntValue(), midiOutputs, tell);
    if (error.isNotEmpty())
        return tell (error), 1;
    std::cout << "Rendered into " << folder.getChildFile (renderFolder).getFullPathName() << std::endl;
    return 0;
}

/// The program's exit code for `check [folder]`: 1 if anything is missing.
int check (const juce::StringArray& words)
{
    if (words.size() > 2)
        return tell (allUsage()), 1;
    const juce::ScopedJuceInitialiser_GUI juce;
    juce::StringArray outputs;
    juce::AudioDeviceManager devices;
    for (auto* type : devices.getAvailableDeviceTypes()) // looked for and not opened
    {
        type->scanForDevices();
        outputs.mergeArray (type->getDeviceNames (false));
    }
    std::vector<const char*> names;
    for (const auto& name : outputs)
        names.push_back (name.toRawUTF8());
    const auto folder = words.size() == 2 ? folderNamed (words[1]) : juce::File();
    const auto runtime = installedRuntime (folder);
    const auto [isIncomplete, text] = studio_check (words.size() == 2 ? folder.getFullPathName().toRawUTF8() : nullptr, runtime.node.toRawUTF8(),
                                                    runtime.folder.getFullPathName().toRawUTF8(), names.data(), names.size());
    std::cout << text << std::endl;
    studio_text_free (text);
    return isIncomplete ? 1 : 0;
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
            return refuse (allUsage());
        const auto folder = folderNamed (arguments[0]);
        const auto read = readStudio (folder);
        if (const auto* refusal = std::get_if<juce::String> (&read))
            return refuse (*refusal);
        studio = std::get<StudioDescription> (read);

        log = std::make_unique<StudioLog> (folder);
        host = std::make_unique<StudioHost> (studio, installedRuntime (folder),
                                             [this] (const auto& line) { tell (line); log->add (line); }, devices);
        if (const auto error = host->session().player().error(); error.isNotEmpty())
            return log->add (error), refuse (error);
        const auto error = host->start ([this] (const auto& page) { return askForWindow (page); }, [this] (const auto& described) {
            juce::MessageManager::callAsync ([this, described] { follow (described); });
        });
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
        tell (reason);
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

    /// Opens the windows that a changed `studio.yaml` adds, closes those it no longer has and names the others anew.
    void follow (const std::vector<StudioDescription::Window>& described)
    {
        const auto before = std::exchange (studio.windows, described);
        const auto isIn = [] (const auto& list, const juce::String& page) {
            return std::any_of (list.begin(), list.end(), [&] (const auto& window) { return window.page == page; });
        };
        for (const auto& window : before)
            if (! isIn (described, window.page))
                windows.erase (window.page);
        for (const auto& window : described)
            if (const auto shown = windows.find (window.page); shown != windows.end())
                shown->second->setName (window.title);
            else if (! isIn (before, window.page))
                show (window);
    }

    /// Called from any thread.
    juce::String askForWindow (const juce::String& page)
    {
        juce::StringArray pages;
        for (const auto& window : host->session().windows())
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
    std::unique_ptr<StudioLog> log; // outlives the host, which writes to it to the end
    std::unique_ptr<StudioHost> host;
    std::map<juce::String, std::unique_ptr<StudioWindow>> windows;
};
} // namespace

int main (int argc, char** argv)
{
    juce::StringArray words;
    for (int index = 1; index < argc; ++index)
        words.add (juce::String::fromUTF8 (argv[index])); // given as it is, JUCE takes each byte for a letter
    if (words[0] == "--help" || words[0] == "-h")
        return std::cout << allUsage() << std::endl, 0;
    if (words[0] == renderCommand)
        return render (words);
    if (words[0] == checkCommand)
        return check (words);
    if (const auto code = changeHistory (argv + 1, argc - 1); code.has_value())
        return *code;
    juce::JUCEApplicationBase::createInstance = []() -> juce::JUCEApplicationBase* { return new Application(); };
    return juce::JUCEApplicationBase::main (argc, const_cast<const char**> (argv));
}
