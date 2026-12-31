#pragma once

#include "EmbeddedPage.h"
#include "PatchPlayerProcessor.h"

namespace patch_player
{
/// The editor of a product that has a page: a web view showing the page's embedded built files, with Dandrum's
/// own screen calls answered for `processor` and the product's own calls passed to its Rust. Built only where
/// the build has a web view; elsewhere a product shows the Patch Player's knobs.
juce::AudioProcessorEditor* createProductScreenEditor (PatchPlayerProcessor& processor, dandrum::web::EmbeddedPage page);
} // namespace patch_player
