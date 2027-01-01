#pragma once

#include <juce_core/juce_core.h>

namespace studio_host
{
/// The songs of a studio, each a folder of data, and which one is open. That is remembered in a file of the studio's
/// data, unless it `isRender`, which changes nothing on disk.
class StudioSongs
{
public:
    static constexpr const char* folderName = "songs";
    static constexpr const char* openFile = "data/open-song.txt";
    /// The song that is open in a studio that has none yet. Its folder is made when something is written to it.
    static constexpr const char* firstSong = "first";

    StudioSongs (const juce::File& studioFolder, bool isRender) : studio (studioFolder), isKept (! isRender)
    {
        look();
        opened = remembered();
        if (opened.isEmpty())
            opened = onDisk.isEmpty() ? firstSong : onDisk[0];
    }

    const juce::String& open() const noexcept { return opened; }

    /// All there are, in order.
    juce::StringArray names() const
    {
        auto all = onDisk;
        all.mergeArray (made);
        all.addIfNotAlreadyThere (opened);
        all.sortNatural();
        return all;
    }

    /// Opens a song. Gives why not, or nothing.
    juce::String choose (const juce::String& name)
    {
        list();
        if (! names().contains (name))
            return "There is no song \"" + name + "\". The songs are: " + names().joinIntoString (", ") + ".";
        opened = name;
        return remember();
    }

    /// Makes a song and opens it. Gives why not, or nothing.
    juce::String make (const juce::String& name)
    {
        if (name.trim().isEmpty() || name != name.trim() || name.startsWithChar ('.') || juce::File::createLegalFileName (name) != name)
            return "A song cannot be called \"" + name + "\", as its name is that of a folder.";
        list(); // the first write to a song may just have made its folder
        if (names().contains (name))
            return "There is a song \"" + name + "\" already.";
        if (isKept && studio.getChildFile (folderName).getChildFile (name).createDirectory().failed())
            return "The song \"" + name + "\" could not be made.";
        made.add (name);
        opened = name;
        return remember();
    }

    /// Looks again at what is on disk. Gives the song that something else has chosen, or nothing.
    juce::String look()
    {
        list();
        made.clear();
        const auto chosen = remembered();
        return chosen != opened && onDisk.contains (chosen) ? chosen : juce::String();
    }

private:
    void list()
    {
        onDisk.clear();
        for (const auto& song : studio.getChildFile (folderName).findChildFiles (juce::File::findDirectories, false))
            onDisk.add (song.getFileName());
        onDisk.sortNatural();
    }
    juce::String remembered() const { return studio.getChildFile (openFile).loadFileAsString().trim(); }

    juce::String remember() const
    {
        const auto file = studio.getChildFile (openFile);
        if (! isKept || (file.getParentDirectory().createDirectory().wasOk() && file.replaceWithText (opened + "\n", false, false, "\n")))
            return {};
        return "Which song is open could not be written to " + juce::String (openFile) + ".";
    }

    const juce::File studio;
    const bool isKept;
    juce::String opened;
    juce::StringArray onDisk, made; // as last listed, and since then
};
} // namespace studio_host
