// What an agent reads to find its mistake, and that it does not grow for ever.
#include "StudioLog.h"
#include "TestStudio.h"

namespace
{
using namespace studio_host;
using namespace studio_checks;

juce::String read (const Studio& studio, const char* name)
{
    return studio.folder.getChildFile (StudioLog::folderName).getChildFile (name).loadFileAsString();
}

juce::String minuteNow() { return juce::Time::getCurrentTime().formatted ("%Y-%m-%d %H:%M"); }

void eachLineHasItsTime()
{
    const Studio studio;
    const auto before = minuteNow();
    StudioLog log (studio.folder);
    log.add ("patches/bass.yaml was applied.");
    log.add ("a mistake\non two lines\n");
    const auto lines = juce::StringArray::fromLines (read (studio, StudioLog::fileName));
    require (lines[0].endsWith ("  patches/bass.yaml was applied."), lines[0]);
    require (lines[0].startsWith (before) || lines[0].startsWith (minuteNow()), "its time comes first: " + lines[0]);
    require (lines[2] == "    on two lines" && lines[3].isEmpty(), "a second line is set in");
}

void aLongSession()
{
    const Studio studio;
    StudioLog log (studio.folder);
    const auto filling = juce::String::repeatedString ("x", 1000);
    for (int line = 0; line < 3000; ++line)
        log.add (juce::String (line) + " " + filling);
    const auto newest = read (studio, StudioLog::fileName), older = read (studio, StudioLog::olderFileName);
    require (newest.contains (" 2999 x"), "the newest line is in the log");
    require (newest.length() + older.length() <= StudioLog::limit, "the two files are within the limit");
    require (older.isNotEmpty() && ! older.contains (" 0 x"), "the older file holds what came just before");
    require (studio.folder.getChildFile (StudioLog::folderName).getNumberOfChildFiles (juce::File::findFiles) == 2, "and there is no third");
}

void aFolderThatCannotBeWritten()
{
    const Studio studio;
    studio.write (StudioLog::folderName, "a file where the folder would be");
    StudioLog (studio.folder).add ("anything");
}
} // namespace

int main()
{
    const std::pair<const char*, std::function<void()>> tests[] = {
        { "each line has its time", eachLineHasItsTime },
        { "a long session", aLongSession },
        { "a folder that cannot be written", aFolderThatCannotBeWritten },
    };
    return run (tests);
}
