#pragma once

// A new studio as `./scaffold new studio` makes it, in a place of its own.
#include "TestStudio.h"

namespace studio_checks
{
struct ScaffoldedStudio
{
    ScaffoldedStudio()
    {
        juce::ChildProcess scaffold;
        require (scaffold.start (juce::StringArray { DANDRUM_SCAFFOLD, "new", "studio", folder.getFullPathName(), "--title", "New" }), "the scaffold starts");
        const auto output = scaffold.readAllProcessOutput();
        scaffold.waitForProcessToFinish (30000);
        require (scaffold.getExitCode() == 0, "a studio is made: " + output);
    }
    ~ScaffoldedStudio() { folder.deleteRecursively(); }

    void change (const juce::String& name, const juce::String& from, const juce::String& to) const
    {
        const auto file = folder.getChildFile (name);
        const auto text = file.loadFileAsString();
        require (text.contains (from), name + " has \"" + from + "\"");
        file.replaceWithText (text.replace (from, to), false, false, "\n");
    }
    /// What git says of the studio, asked as `git <words>`.
    juce::String git (const juce::String& words) const
    {
        juce::ChildProcess program;
        require (program.start ("git -C " + folder.getFullPathName() + " " + words), "git starts");
        return program.readAllProcessOutput().trim();
    }
    /// Deletes the line of a file that uses the example, which says so.
    void forgetExample (const juce::String& name) const
    {
        const auto file = folder.getChildFile (name);
        juce::StringArray lines;
        lines.addLines (file.loadFileAsString());
        const auto before = lines.size();
        for (int line = lines.size(); --line >= 0;)
            if (lines[line].contains ("the example: delete this line"))
                lines.remove (line);
        require (before - lines.size() == 1, name + " uses the example in one line");
        file.replaceWithText (lines.joinIntoString ("\n"), false, false, "\n");
    }
    /// Makes it the step sequencer of its own guide, as the guide says to.
    void takeExample() const
    {
        require (folder.getChildFile (".agents/skills/studio-sequencer/example").copyDirectoryTo (folder), "the example is copied");
        deleteExample();
    }
    void deleteExample() const { require (folder.getChildFile ("starter").deleteRecursively(), "the example is one folder"); }

    const juce::File folder = newFolder ("studio-new-");
};
} // namespace studio_checks
