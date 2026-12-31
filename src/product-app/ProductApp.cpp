#include "ProductApp.h"

namespace product_app
{
ProductApp::ProductApp (std::unique_ptr<patch_player::PatchPlayerProcessor> productToPlay) : product (std::move (productToPlay))
{
    jassert (product != nullptr);
}

ProductApp::~ProductApp()
{
    stop();
}

juce::String ProductApp::start (juce::AudioDeviceManager& devices)
{
    stop();
    const auto error = devices.initialise (inputChannels, outputChannels, nullptr, true);
    player.setProcessor (product.get());
    devices.addAudioCallback (&player);
    for (const auto& input : juce::MidiInput::getAvailableDevices())
        devices.setMidiInputDeviceEnabled (input.identifier, true);
    devices.addMidiInputDeviceCallback ({}, &player); // an empty name means every enabled input
    running = &devices;
    return error;
}

void ProductApp::stop()
{
    if (running == nullptr)
        return;
    running->removeMidiInputDeviceCallback ({}, &player);
    running->removeAudioCallback (&player);
    running->closeAudioDevice();
    player.setProcessor (nullptr);
    running = nullptr;
}
} // namespace product_app
