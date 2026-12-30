#pragma once

#include "PluginChain.h"

namespace groovebox
{
/// The plugins known on this computer, and how to load them.
class PluginLibrary
{
public:
    PluginLibrary();

    juce::AudioPluginFormatManager formats;
    juce::KnownPluginList known;

    /// Always returns a slot. If the plugin does not load, the slot says why.
    std::shared_ptr<ChainSlot> load (const juce::PluginDescription& description);
    std::shared_ptr<ChainSlot> load (const PluginEntry& entry);
    /// Lists what is in a plugin file, and remembers it.
    juce::Array<juce::PluginDescription> addFile (const juce::File& file);

private:
    std::optional<juce::PluginDescription> find (const PluginEntry& entry);
};
} // namespace groovebox
