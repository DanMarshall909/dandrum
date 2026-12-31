#pragma once

#include <memory>

#include <juce_audio_utils/juce_audio_utils.h>

#include "PatchPlayerProcessor.h"

namespace product_app
{
/// A product that stands alone: the product's processor, played through an audio output with the MIDI inputs
/// as its keys. A plugin is given its audio and MIDI by a host; an app opens the devices itself. The page and
/// the sound are the same processor's either way.
class ProductApp final
{
public:
    static constexpr int inputChannels = 0;
    static constexpr int outputChannels = 2;

    explicit ProductApp (std::unique_ptr<patch_player::PatchPlayerProcessor> productToPlay);
    ~ProductApp();

    /// Opens the default audio output and every MIDI input of `devices`, and plays the product through them.
    /// Returns why the audio output could not be opened, or nothing. The product is played either way, so that
    /// it sounds as soon as a device is there. `devices` must outlive this object or be given to stop() first.
    juce::String start (juce::AudioDeviceManager& devices);
    /// Stops playing and closes the audio output. Safe to call when not started.
    void stop();
    bool isRunning() const noexcept { return running != nullptr; }

    patch_player::PatchPlayerProcessor& processor() noexcept { return *product; }

private:
    std::unique_ptr<patch_player::PatchPlayerProcessor> product;
    juce::AudioProcessorPlayer player;
    juce::AudioDeviceManager* running = nullptr;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (ProductApp)
};
} // namespace product_app
