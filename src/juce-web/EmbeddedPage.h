#pragma once

#include <cstddef>
#include <cstring>
#include <optional>
#include <vector>

#include <juce_core/juce_core.h>

namespace dandrum::web
{
/// A page's built files, embedded in the program by `juce_add_binary_data`, answered by the path a web view
/// asks for. A file is found by the name it had on disk, so the built files of a page lie in one folder.
///
///     EmbeddedPage page { Data::namedResourceList, Data::originalFilenames, Data::namedResourceListSize,
///                         Data::getNamedResource };
///     options.withResourceProvider ([page] (const auto& path) { return resourceOf (page.file (path)); });
class EmbeddedPage final
{
public:
    struct File
    {
        std::vector<std::byte> bytes;
        juce::String mimeType;
    };

    /// JUCE's `getNamedResource`: the bytes of the resource of that name, and how many there are.
    using Lookup = const char* (*) (const char* name, int& size);

    /// The file a web view is given when it asks for the page itself.
    static constexpr const char* entryFile = "index.html";
    /// What a file is said to be when its ending is not one a page is built from.
    static constexpr const char* otherMimeType = "application/octet-stream";

    EmbeddedPage (const char* const* namesToUse, const char* const* fileNamesToUse, int countToUse, Lookup lookupToUse)
        : names (namesToUse), fileNames (fileNamesToUse), count (countToUse), lookup (lookupToUse)
    {
    }

    /// The file at `path`, as `/app.js`. `/` is the entry file. Anything after `?` or `#` is the page's own
    /// business and is left out. A path that names no embedded file gives nothing.
    std::optional<File> file (const juce::String& path) const
    {
        const auto plain = path.upToFirstOccurrenceOf ("?", false, false).upToFirstOccurrenceOf ("#", false, false);
        if (! plain.startsWithChar ('/'))
            return std::nullopt;
        const auto wanted = plain == "/" ? juce::String (entryFile) : plain.substring (1);
        for (int index = 0; index < count; ++index)
        {
            if (wanted != juce::String::fromUTF8 (fileNames[index]))
                continue;
            int size = 0;
            const auto* data = lookup (names[index], size);
            if (data == nullptr || size < 0)
                return std::nullopt;
            std::vector<std::byte> bytes (static_cast<std::size_t> (size));
            if (size > 0)
                std::memcpy (bytes.data(), data, bytes.size());
            return File { std::move (bytes), mimeTypeOf (wanted) };
        }
        return std::nullopt;
    }

    /// What a web view must be told a file is, from its ending. A script served as anything else does not run.
    static juce::String mimeTypeOf (const juce::String& fileName)
    {
        struct Ending
        {
            const char* ending;
            const char* mimeType;
        };
        static constexpr Ending endings[] = {
            { ".html", "text/html" },       { ".js", "text/javascript" }, { ".mjs", "text/javascript" },
            { ".css", "text/css" },         { ".json", "application/json" }, { ".svg", "image/svg+xml" },
            { ".png", "image/png" },        { ".jpg", "image/jpeg" },     { ".woff2", "font/woff2" },
            { ".wasm", "application/wasm" }, { ".txt", "text/plain" },
        };
        for (const auto& known : endings)
            if (fileName.endsWithIgnoreCase (known.ending))
                return known.mimeType;
        return otherMimeType;
    }

private:
    const char* const* names;
    const char* const* fileNames;
    int count;
    Lookup lookup;
};
} // namespace dandrum::web
