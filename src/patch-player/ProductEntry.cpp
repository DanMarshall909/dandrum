// The entry point of every product built by dandrum_add_product: the Patch
// Player's processor, with the product's own title and patch.
#include "DandrumProductPatch.h"
#include "PatchPlayerProcessor.h"
#if DANDRUM_PRODUCT_SCREEN
 #include "DandrumProductScreen.h"
 #include "ProductScreenEditor.h"
#endif

juce::AudioProcessor* JUCE_CALLTYPE createPluginFilter()
{
    using Processor = patch_player::PatchPlayerProcessor;
    Processor::Product product { JucePlugin_Name,
                                 juce::String::fromUTF8 (DandrumProductPatch::patch_yaml,
                                                         DandrumProductPatch::patch_yamlSize) };
#if DANDRUM_PRODUCT_SCREEN
    // The product's page, where this build has a web view to show it in.
    product.screen = [] (Processor& processor)
    {
        return patch_player::createProductScreenEditor (
            processor,
            dandrum::web::EmbeddedPage { DandrumProductScreen::namedResourceList, DandrumProductScreen::originalFilenames,
                                         DandrumProductScreen::namedResourceListSize, DandrumProductScreen::getNamedResource });
    };
#endif
#if JucePlugin_IsSynth
    return new Processor (Processor::Kind::instrument, std::move (product));
#else
    return new Processor (Processor::Kind::effect, std::move (product));
#endif
}
