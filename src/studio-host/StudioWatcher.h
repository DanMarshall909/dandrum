#pragma once

#include <filesystem>
#include <functional>
#include <map>
#include <optional>

#include <juce_core/juce_core.h>

namespace studio_host
{
/// Watches a studio's folder on a thread of its own, and gives the files that were saved, added or removed by their
/// paths within the studio. Saves that land close together are given at once.
class StudioWatcher final : private juce::Thread
{
public:
    static constexpr int lookEveryMilliseconds = 100;
    /// How long nothing must change before what did is given, and the longest that it is held back.
    static constexpr int quietMilliseconds = 300, longestMilliseconds = 700;

    StudioWatcher (const juce::File& studio, std::function<void (const juce::StringArray&)> changed)
        : juce::Thread ("Studio watcher"), folder (studio), whenChanged (std::move (changed)), known (look().value_or (Files()))
    {
        startThread (Priority::low);
    }
    ~StudioWatcher() override { stopThread (-1); }

private:
    // The standard library's times, as JUCE's are whole seconds: a second save of one length would not be seen.
    struct Seen
    {
        std::filesystem::file_time_type time;
        std::uintmax_t size;
        bool operator== (const Seen&) const = default;
    };
    using Files = std::map<juce::String, Seen>;

    /// The files there are, or nothing if a folder went while it was looked through.
    std::optional<Files> look() const
    {
        Files files;
        std::error_code error;
        const std::filesystem::path top (folder.getFullPathName().toStdString());
        for (std::filesystem::recursive_directory_iterator entry (top, error), end; entry != end && ! error; entry.increment (error))
        {
            std::error_code gone;
            const juce::String name = juce::String::fromUTF8 (entry->path().filename().string().c_str());
            if (entry->is_directory (gone))
            {
                // What the host writes, and what is no part of the studio.
                if (entry.depth() == 0 && notWatched.contains (name))
                    entry.disable_recursion_pending();
                continue;
            }
            const Seen seen { entry->last_write_time (gone), entry->file_size (gone) };
            if (! gone)
                files[juce::String::fromUTF8 (entry->path().lexically_relative (top).generic_string().c_str())] = seen;
        }
        if (error)
            return std::nullopt;
        return files;
    }

    void run() override
    {
        juce::StringArray changed;
        auto since = 0, quiet = 0;
        while (! threadShouldExit())
        {
            wait (lookEveryMilliseconds);
            auto seenNow = look();
            if (! seenNow.has_value())
                continue;
            auto& now = *seenNow;
            const auto before = changed.size();
            auto isChanged = false;
            const auto add = [&] (const juce::String& path) { changed.addIfNotAlreadyThere (path); isChanged = true; };
            for (const auto& [path, seen] : now)
                if (const auto old = known.find (path); old == known.end() || ! (old->second == seen))
                    add (path);
            for (const auto& [path, seen] : known)
                if (now.find (path) == now.end())
                    add (path);
            known = std::move (now);
            if (before == 0 && ! isChanged)
                continue;
            since += lookEveryMilliseconds;
            quiet = isChanged ? 0 : quiet + lookEveryMilliseconds;
            if (quiet < quietMilliseconds && since < longestMilliseconds)
                continue;
            whenChanged (changed);
            changed.clear();
            since = quiet = 0;
        }
    }

    static inline const juce::StringArray notWatched { ".git", "log", "render", "node_modules" };
    const juce::File folder;
    const std::function<void (const juce::StringArray&)> whenChanged;
    Files known;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (StudioWatcher)
};
} // namespace studio_host
