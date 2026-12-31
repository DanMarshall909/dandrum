#pragma once

#include <memory>

#include "PatchPlayerProcessor.h"

namespace patch_player
{
/// The processor of the product this program or plugin was built as, by dandrum_add_product: its title, its
/// kind, its embedded patch and, where the build has a web view, its page. Defined in ProductEntry.cpp, which
/// each product compiles with its own embedded data.
std::unique_ptr<PatchPlayerProcessor> createProduct();
} // namespace patch_player
