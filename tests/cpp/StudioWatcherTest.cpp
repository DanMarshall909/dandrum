// What is saved in a studio's folder is noticed: every save, once, together with those that land beside it.
#include "StudioWatcher.h"
#include "TestStudio.h"

namespace
{
using namespace studio_host;
using namespace studio_checks;
constexpr int patience = 900; // within the second that a save has to take effect

struct Watched
{
    /// What was told of within `patience`, as one line for each time.
    juce::StringArray next()
    {
        told.wait (patience);
        const std::scoped_lock lock (mutex);
        return std::exchange (heard, {});
    }
    Studio studio;
    std::mutex mutex;
    juce::StringArray heard;
    juce::WaitableEvent told;
    StudioWatcher watcher { studio.folder, [this] (juce::StringArray changed) {
                               changed.sort (false);
                               const std::scoped_lock lock (mutex);
                               heard.add (changed.joinIntoString (" "));
                               told.signal();
                           } };
};

void requireTold (Watched& watched, const juce::String& expected, const juce::String& reason)
{
    const auto told = watched.next().joinIntoString ("; ");
    require (told == expected, reason + ": \"" + told + "\"");
}

void everySaveIsSeen()
{
    Watched watched;
    for (int save = 0; save < 6; ++save)
    {
        watched.studio.write ("patches/bass.yaml", "save " + juce::String (save)); // of one length, and mostly in the same second
        requireTold (watched, "patches/bass.yaml", "save " + juce::String (save));
    }
}

void savesTogetherAreOne()
{
    Watched watched;
    for (const auto* file : { "script/main.ts", "pages/steps/main.tsx", "studio.yaml" })
    {
        watched.studio.write (file, "changed");
        juce::Thread::sleep (100);
    }
    requireTold (watched, "pages/steps/main.tsx script/main.ts studio.yaml", "once, with all three");
}

void newAndRemovedFiles()
{
    Watched watched;
    watched.studio.write ("songs/first/steps.yaml", "[]");
    requireTold (watched, "songs/first/steps.yaml", "a new file in a new folder");
    watched.studio.folder.getChildFile ("songs").deleteRecursively();
    requireTold (watched, "songs/first/steps.yaml", "a removed one");
}

void whatTheHostWritesIsNotAChange()
{
    Watched watched;
    for (const auto* file : { "log/studio.log", "render/mix.wav", ".git/index" })
        watched.studio.write (file, "written");
    requireTold (watched, "", "nothing");
    watched.studio.write ("pages/log/main.tsx", "a page of that name");
    requireTold (watched, "pages/log/main.tsx", "only at the top of the studio");
}
} // namespace

int main()
{
    const std::pair<const char*, std::function<void()>> tests[] = {
        { "every save is seen", everySaveIsSeen },
        { "saves together are one", savesTogetherAreOne },
        { "new and removed files", newAndRemovedFiles },
        { "what the host writes is not a change", whatTheHostWritesIsNotAChange },
    };
    return run (tests);
}
