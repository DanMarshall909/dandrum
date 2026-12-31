// The entry point of every product built by dandrum_add_product: the Patch
// Player's processor, with the product's own title and patch.
#include "DandrumProductPatch.h"
#include "PatchPlayerProcessor.h"

juce::AudioProcessor* JUCE_CALLTYPE createPluginFilter()
{
    using Processor = patch_player::PatchPlayerProcessor;
    Processor::Product product { JucePlugin_Name,
                                 juce::String::fromUTF8 (DandrumProductPatch::patch_yaml,
                                                         DandrumProductPatch::patch_yamlSize) };
#if JucePlugin_IsSynth
    return new Processor (Processor::Kind::instrument, std::move (product));
#else
    return new Processor (Processor::Kind::effect, std::move (product));
#endif
}
