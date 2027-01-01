#include "StudioDescription.h"

#include <memory>

#include "StudioBindings.h"

namespace studio_host
{
std::variant<StudioDescription, juce::String> readStudio (const juce::File& folder)
{
    const auto answer = studio_read (folder.getFullPathName().toRawUTF8());
    const std::unique_ptr<char, decltype (&studio_text_free)> owned { answer.text, &studio_text_free };
    const auto text = juce::String::fromUTF8 (answer.text);
    if (answer.isError)
        return text;

    const auto json = juce::JSON::parse (text);
    StudioDescription studio { folder, json["title"], json["script"], json["live"], {}, {}, json["bindings"] };
    for (const auto& track : *json["tracks"].getArray())
        studio.tracks.push_back ({ track["name"], folder.getChildFile (track["patch"].toString()),
                                   static_cast<float> (track["level"]) });
    for (const auto& window : *json["windows"].getArray())
        studio.windows.push_back ({ window["page"], window["title"] });
    return studio;
}
} // namespace studio_host
