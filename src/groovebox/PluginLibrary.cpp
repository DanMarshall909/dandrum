#include "PluginLibrary.h"

#include "ClapPluginFormat.h"

namespace groovebox
{
namespace
{
// A chain prepares its plugins for the real device when they join it.
constexpr double creationRate = 48000.0;
constexpr int creationBlock = 512;
} // namespace

PluginLibrary::PluginLibrary()
{
    formats.addFormat (new ClapPluginFormat());
    formats.addFormat (new juce::VST3PluginFormat());
}

std::shared_ptr<ChainSlot> PluginLibrary::load (const juce::PluginDescription& description)
{
    juce::String error;
    auto instance = formats.createPluginInstance (description, creationRate, creationBlock, error);
    auto slot = std::make_shared<ChainSlot> (PluginEntry::from (description), std::move (instance));
    slot->error = error;
    return slot;
}

std::shared_ptr<ChainSlot> PluginLibrary::load (const PluginEntry& entry)
{
    auto error = juce::String ("it is not installed");
    if (const auto description = find (entry))
    {
        auto instance = formats.createPluginInstance (*description, creationRate, creationBlock, error);
        // The entry stays as the project has it, so that saving does not change it.
        if (instance != nullptr)
            return std::make_shared<ChainSlot> (entry, std::move (instance));
    }
    auto slot = std::make_shared<ChainSlot> (entry, nullptr);
    slot->error = error;
    return slot;
}

juce::Array<juce::PluginDescription> PluginLibrary::addFile (const juce::File& file)
{
    juce::OwnedArray<juce::PluginDescription> found;
    juce::Array<juce::PluginDescription> result;
    for (auto* format : formats.getFormats())
        if (format->fileMightContainThisPluginType (file.getFullPathName()))
            known.scanAndAddFile (file.getFullPathName(), true, found, *format);
    for (const auto& description : known.getTypes())
        if (description.fileOrIdentifier == file.getFullPathName())
            result.add (description);
    return result;
}

std::optional<juce::PluginDescription> PluginLibrary::find (const PluginEntry& entry)
{
    const auto matches = [&entry] (const juce::PluginDescription& description)
    {
        const auto isNamed = entry.id.isEmpty() ? description.name == entry.name
                                                : PluginEntry::idOf (description) == entry.id;
        return isNamed && description.pluginFormatName == entry.format;
    };
    if (juce::File::isAbsolutePath (entry.file) && juce::File (entry.file).exists())
        for (const auto& description : addFile (juce::File (entry.file)))
            if (matches (description))
                return description;
    // It may be somewhere else on this computer.
    for (const auto& description : known.getTypes())
        if (matches (description))
            return description;
    return std::nullopt;
}
} // namespace groovebox
