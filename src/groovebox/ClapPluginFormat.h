#pragma once

#include <juce_audio_processors/juce_audio_processors.h>

namespace groovebox
{
/// Lets JUCE scan and host CLAP plugins like those of any other format.
class ClapPluginFormat final : public juce::AudioPluginFormat
{
public:
    static constexpr const char* formatName = "CLAP";
    static constexpr const char* fileExtension = ".clap";

    juce::String getName() const override { return formatName; }
    void findAllTypesForFile (juce::OwnedArray<juce::PluginDescription>& results,
                              const juce::String& file) override;
    bool fileMightContainThisPluginType (const juce::String& file) override;
    juce::String getNameOfPluginFromIdentifier (const juce::String& file) override;
    bool pluginNeedsRescanning (const juce::PluginDescription& description) override;
    bool doesPluginStillExist (const juce::PluginDescription& description) override;
    bool canScanForPlugins() const override { return true; }
    bool isTrivialToScan() const override { return false; }
    juce::StringArray searchPathsForPlugins (const juce::FileSearchPath& directories, bool recursive,
                                             bool allowAsync) override;
    juce::FileSearchPath getDefaultLocationsToSearch() override;
    bool requiresUnblockedMessageThreadDuringCreation (const juce::PluginDescription&) const override
    {
        return false;
    }

private:
    void createPluginInstance (const juce::PluginDescription& description, double sampleRate, int blockSize,
                               PluginCreationCallback callback) override;
};
} // namespace groovebox
