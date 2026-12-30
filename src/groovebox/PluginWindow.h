#pragma once

#include <functional>

#include <juce_audio_utils/juce_audio_utils.h>

#include "PluginChain.h"

namespace groovebox
{
/// Shows a plugin's editor, or plain sliders if it has none. It keeps the plugin
/// alive while it is open.
class PluginWindow final : public juce::DocumentWindow
{
public:
    PluginWindow (std::shared_ptr<ChainSlot> slotToShow, std::function<void()> closed)
        : DocumentWindow (slotToShow->entry.name, juce::Colours::black, closeButton | minimiseButton),
          slot (std::move (slotToShow)),
          onClose (std::move (closed))
    {
        setUsingNativeTitleBar (true);
        auto& plugin = *slot->instance;
        auto* editor = plugin.hasEditor() ? plugin.createEditorIfNeeded() : nullptr;
        if (editor == nullptr)
            editor = new juce::GenericAudioProcessorEditor (plugin);
        setResizable (editor->isResizable(), false);
        setContentOwned (editor, true);
        centreWithSize (getWidth(), getHeight());
        setVisible (true);
    }

    ~PluginWindow() override { clearContentComponent(); }

    void closeButtonPressed() override
    {
        // The caller deletes this window, so not while it is handling the click.
        juce::MessageManager::callAsync (onClose);
    }
    const ChainSlot* shownSlot() const noexcept { return slot.get(); }

private:
    const std::shared_ptr<ChainSlot> slot;
    const std::function<void()> onClose;
};
} // namespace groovebox
