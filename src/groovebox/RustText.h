#pragma once

#include <juce_core/juce_core.h>

#include "GrooveboxBindings.h"

namespace groovebox
{
/// Receives text from the Rust crate and frees it. Pass `out()` where the
/// interface writes a pointer.
class RustText
{
public:
    RustText() = default;
    explicit RustText (char* owned) : text (owned) {}
    ~RustText() { groovebox_text_free (text); }

    char** out() noexcept { return &text; }
    bool isEmpty() const noexcept { return text == nullptr; }
    juce::String toString() const { return juce::String::fromUTF8 (text != nullptr ? text : ""); }

private:
    char* text = nullptr;
    JUCE_DECLARE_NON_COPYABLE (RustText)
};
} // namespace groovebox
