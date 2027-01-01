#pragma once

#include <mutex>

#include <juce_core/juce_core.h>

namespace studio_host
{
/// What a studio did and refused, a line for each with its time, in the studio's `log` folder. It never outgrows its
/// limit: when half of that is full, the file takes the place of the older one and a new one is begun.
class StudioLog final
{
public:
    static constexpr juce::int64 limit = 1024 * 1024; // bytes, of both files together
    static constexpr const char* folderName = "log";
    static constexpr const char* fileName = "studio.log";
    static constexpr const char* olderFileName = "studio.old.log";

    explicit StudioLog (const juce::File& studio)
        : file (studio.getChildFile (folderName).getChildFile (fileName)), older (file.getSiblingFile (olderFileName))
    {
    }

    /// Any thread may call it but the audio callback's. A folder that cannot be written to is no reason to stop.
    void add (const juce::String& message)
    {
        // The lines after the first are set in, so that each thing logged begins where the times are.
        const auto line = juce::Time::getCurrentTime().formatted ("%Y-%m-%d %H:%M:%S  ") + message.trimEnd().replace ("\n", "\n    ");
        const auto bytes = (line.substring (0, longestLine) + "\n").toStdString();
        const std::scoped_lock lock (mutex);
        file.getParentDirectory().createDirectory();
        if (file.getSize() + static_cast<juce::int64> (bytes.size()) > limit / 2)
            file.moveFileTo (older);
        file.appendData (bytes.data(), bytes.size());
    }

private:
    static constexpr int longestLine = 16 * 1024;
    std::mutex mutex;
    const juce::File file, older;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (StudioLog)
};
} // namespace studio_host
