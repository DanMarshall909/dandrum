// The entry point of every product built by dandrum_add_product: the Patch Player's processor, with the
// product's own title, kind and patch. The build gives each product these as definitions and embedded data
// (cmake/DandrumProduct.cmake), so this one source serves them all.
#include "ProductEntry.h"

#include "DandrumProductPatch.h"
#if DANDRUM_PRODUCT_SCREEN
 #include "DandrumProductScreen.h"
 #include "ProductScreenEditor.h"
#endif

namespace patch_player
{
std::unique_ptr<PatchPlayerProcessor> createProduct()
{
    using Processor = PatchPlayerProcessor;
    Processor::Product product { juce::String::fromUTF8 (DANDRUM_PRODUCT_TITLE),
                                 juce::String::fromUTF8 (DandrumProductPatch::patch_yaml,
                                                         DandrumProductPatch::patch_yamlSize) };
    product.standsAlone = DANDRUM_PRODUCT_IS_APP != 0;
#if DANDRUM_PRODUCT_SCREEN
    // The product's page, where this build has a web view to show it in.
    product.screen = [] (Processor& processor)
    {
        return createProductScreenEditor (
            processor,
            dandrum::web::EmbeddedPage { DandrumProductScreen::namedResourceList, DandrumProductScreen::originalFilenames,
                                         DandrumProductScreen::namedResourceListSize, DandrumProductScreen::getNamedResource });
    };
#endif
    // An app plays notes, as an instrument does.
    const auto kind = DANDRUM_PRODUCT_IS_EFFECT != 0 ? Processor::Kind::effect : Processor::Kind::instrument;
    return std::make_unique<Processor> (kind, std::move (product));
}
} // namespace patch_player

#if DANDRUM_PRODUCT_IS_PLUGIN
// What JUCE's plugin formats call to make the plugin. An app has its own main (src/product-app/Main.cpp).
juce::AudioProcessor* JUCE_CALLTYPE createPluginFilter()
{
    return patch_player::createProduct().release();
}
#endif
