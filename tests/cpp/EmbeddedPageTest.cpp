// A web view asks for a page's files by path. The answer is the embedded file of that name with the type a
// browser needs, and nothing for a path that names no file.
#include <cstring>
#include <iostream>
#include <stdexcept>
#include <string>
#include <utility>

#include <juce_core/juce_core.h>

#include "EmbeddedPage.h"

namespace
{
using dandrum::web::EmbeddedPage;

// Embedded data as juce_add_binary_data lays it out: a name made from each file's name, and the name it had.
const char* const names[] = { "index_html", "app_js", "app_css", "product_js", "empty_txt", "logo_PNG", "notes" };
const char* const fileNames[] = { "index.html", "app.js", "app.css", "product.js", "empty.txt", "logo.PNG", "notes" };
constexpr int count = 7;
constexpr const char* missingName = "notes"; // listed, but its data is not there

const char* lookup (const char* name, int& size)
{
    static const std::pair<const char*, const char*> contents[] = {
        { "index_html", "<!doctype html>" }, { "app_js", "console.log('page');" }, { "app_css", "body{}" },
        { "product_js", "window.product = {};" }, { "empty_txt", "" }, { "logo_PNG", "\x89PNG" },
    };
    for (const auto& [resource, text] : contents)
        if (std::strcmp (resource, name) == 0)
        {
            size = static_cast<int> (std::strlen (text));
            return text;
        }
    size = 0;
    return nullptr;
}

void require (bool condition, const std::string& reason)
{
    if (! condition)
        throw std::runtime_error (reason);
}

std::string textOf (const EmbeddedPage::File& file)
{
    return { reinterpret_cast<const char*> (file.bytes.data()), file.bytes.size() };
}

void requireFile (const EmbeddedPage& page, const char* path, const char* text, const char* mimeType)
{
    const auto file = page.file (path);
    require (file.has_value(), std::string (path) + " should be served");
    require (textOf (*file) == text, std::string (path) + " should hold '" + text + "', got '" + textOf (*file) + "'");
    require (file->mimeType == mimeType, std::string (path) + " should be " + mimeType + ", got " + file->mimeType.toStdString());
}

void aFileIsServedByItsPathWithTheTypeABrowserNeeds()
{
    const EmbeddedPage page { names, fileNames, count, lookup };
    requireFile (page, "/", "<!doctype html>", "text/html");
    requireFile (page, "/index.html", "<!doctype html>", "text/html");
    requireFile (page, "/app.js", "console.log('page');", "text/javascript");
    requireFile (page, "/app.css", "body{}", "text/css");
    requireFile (page, "/product.js", "window.product = {};", "text/javascript");
    requireFile (page, "/empty.txt", "", "text/plain");
    requireFile (page, "/logo.PNG", "\x89PNG", "image/png");
    requireFile (page, "/app.js?v=3", "console.log('page');", "text/javascript");
    requireFile (page, "/#controls", "<!doctype html>", "text/html");
}

void aPathThatNamesNoFileGivesNothing()
{
    const EmbeddedPage page { names, fileNames, count, lookup };
    for (const auto* path : { "/missing.js", "app.js", "", "/APP.JS", "/app_js", "/../app.js", "//app.js", "/index.html/", "/notes" })
        require (! page.file (path).has_value(), std::string ("'") + path + "' should not be served");
    require (std::string (missingName) == "notes", "the listed file with no data is the one asked for last");
}

void theTypeFollowsTheFileEnding()
{
    const std::pair<const char*, const char*> expected[] = {
        { "page.html", "text/html" },       { "app.js", "text/javascript" },   { "client.mjs", "text/javascript" },
        { "app.css", "text/css" },          { "data.json", "application/json" }, { "icon.svg", "image/svg+xml" },
        { "photo.jpg", "image/jpeg" },      { "font.woff2", "font/woff2" },    { "core.wasm", "application/wasm" },
        { "unknown.bin", EmbeddedPage::otherMimeType }, { "js", EmbeddedPage::otherMimeType },
    };
    for (const auto& [fileName, mimeType] : expected)
        require (EmbeddedPage::mimeTypeOf (fileName) == mimeType,
                 std::string (fileName) + " should be " + mimeType + ", got " + EmbeddedPage::mimeTypeOf (fileName).toStdString());
}
} // namespace

int main()
{
    const std::pair<const char*, void (*)()> tests[] {
        { "a file is served by its path with the type a browser needs", aFileIsServedByItsPathWithTheTypeABrowserNeeds },
        { "a path that names no file gives nothing", aPathThatNamesNoFileGivesNothing },
        { "the type follows the file ending", theTypeFollowsTheFileEnding },
    };
    auto failures = 0;
    for (const auto& [name, test] : tests)
    {
        try
        {
            test();
            std::cout << "ok   " << name << '\n';
        }
        catch (const std::exception& error)
        {
            ++failures;
            std::cout << "FAIL " << name << ": " << error.what() << '\n';
        }
    }
    return failures == 0 ? 0 : 1;
}
