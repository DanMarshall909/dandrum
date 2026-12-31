// What every product's host test checks the same way: a built VST3 bundle loaded
// through JUCE's plugin host, as a DAW loads it. Each check throws with the reason.
#pragma once

#include <cmath>
#include <iostream>
#include <memory>
#include <stdexcept>

#include <juce_audio_utils/juce_audio_utils.h>

namespace product_host
{
constexpr double sampleRate = 48000.0;
constexpr int blockSize = 64;
constexpr int settlingBlocks = 40; // longer than the 10 ms glide of a control
// Unlike the default of any starter control, so that a restore to defaults is told from a restore of the state.
constexpr float savedKnob = 0.35f;
constexpr float otherKnob = 0.9f;

inline void require (bool condition, const juce::String& reason)
{
    if (! condition)
        throw std::runtime_error (reason.toStdString());
}

inline juce::PluginDescription only (juce::VST3PluginFormat& format, const char* bundle)
{
    juce::OwnedArray<juce::PluginDescription> found;
    format.findAllTypesForFile (found, bundle);
    require (found.size() == 1, juce::String ("expected one plugin in ") + bundle + ", found " + juce::String (found.size()));
    return *found[0];
}

/// A product loaded from its bundle, with all its buses on.
struct Hosted
{
    Hosted (juce::VST3PluginFormat& format, const juce::PluginDescription& description)
    {
        juce::String error;
        plugin = format.createInstanceFromDescription (description, sampleRate, blockSize, error);
        require (plugin != nullptr, "the plugin did not load: " + error);
        plugin->enableAllBuses();
        plugin->prepareToPlay (sampleRate, blockSize);
        buffer.setSize (juce::jmax (plugin->getTotalNumInputChannels(), plugin->getTotalNumOutputChannels()), blockSize);
    }
    ~Hosted() { plugin->releaseResources(); }

    /// Plays one block whose first frame holds `left` and `right`, with `midi` at its start.
    juce::AudioBuffer<float>& play (float left = 0.0f, float right = 0.0f, const juce::MidiMessage* message = nullptr)
    {
        juce::MidiBuffer midi;
        if (message != nullptr)
            midi.addEvent (*message, 0);
        buffer.clear();
        buffer.setSample (0, 0, left);
        buffer.setSample (1, 0, right);
        plugin->processBlock (buffer, midi);
        return buffer;
    }

    void settle()
    {
        for (int block = 0; block < settlingBlocks; ++block)
            play();
    }

    std::unique_ptr<juce::AudioPluginInstance> plugin;
    juce::AudioBuffer<float> buffer;
};

/// A host lists the product under its title, as the kind it is.
inline void requireListedAs (const juce::PluginDescription& product, const juce::String& title, bool instrument)
{
    require (product.name == title, "a host should list the product as " + title + ", got " + product.name);
    require (product.isInstrument == instrument,
             title + " should be listed as " + (instrument ? "an instrument" : "an effect"));
}

/// The first parameters are the patch's control inputs, in the patch's order and by name.
inline void requireParameters (Hosted& hosted, const juce::StringArray& controls)
{
    const auto& parameters = hosted.plugin->getParameters();
    require (parameters.size() >= controls.size(),
             "the plugin has " + juce::String (parameters.size()) + " parameters, fewer than the " + juce::String (controls.size())
                 + " controls expected");
    for (int index = 0; index < controls.size(); ++index)
    {
        const auto name = parameters[index]->getName (100);
        require (name == controls[index],
                 "parameter " + juce::String (index + 1) + " should be named " + controls[index] + ", got " + name);
    }
}

/// A control value saved with a project comes back when the project is opened.
inline void requireStateRestores (Hosted& hosted, int parameter)
{
    require (parameter < hosted.plugin->getParameters().size(), "the plugin has no parameter " + juce::String (parameter + 1));
    auto* knob = hosted.plugin->getParameters()[parameter];
    juce::MemoryBlock state;
    knob->setValue (savedKnob);
    hosted.play();
    hosted.plugin->getStateInformation (state);
    knob->setValue (otherKnob);
    hosted.play();
    hosted.plugin->setStateInformation (state.getData(), static_cast<int> (state.getSize()));
    hosted.play();
    require (std::abs (knob->getValue() - savedKnob) <= 1.0e-4f,
             "restoring the state should bring " + knob->getName (100) + " back to " + juce::String (savedKnob) + ", got "
                 + juce::String (knob->getValue()));
}

/// Runs `test` with the bundle named on the command line; returns the process's exit code.
template <typename Test>
int run (int argc, char** argv, Test&& test)
{
    if (argc != 2)
    {
        std::cerr << "usage: " << argv[0] << " <product.vst3>\n";
        return 1;
    }
    const juce::ScopedJuceInitialiser_GUI juceLibrary;
    try
    {
        juce::VST3PluginFormat format;
        const auto product = only (format, argv[1]);
        test (format, product);
        std::cout << product.name << ": passed\n";
        return 0;
    }
    catch (const std::exception& error)
    {
        std::cerr << error.what() << '\n';
        return 1;
    }
}
} // namespace product_host
