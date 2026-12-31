// Loads the built Dandrum Filter bundle through JUCE's plugin host, as a DAW does,
// and checks it against the plugin it rebuilds: the filter of spikes/filter-ui.
#include <cmath>
#include <iostream>
#include <memory>

#include <juce_audio_utils/juce_audio_utils.h>

namespace
{
constexpr double sampleRate = 48000.0;
constexpr int blockSize = 64;
constexpr int settlingBlocks = 40; // longer than the 10 ms glide of a control
constexpr const char* title = DANDRUM_PRODUCT_TITLE; // from products/filter/product.cmake
constexpr float leftImpulse = 0.5f;
constexpr float rightImpulse = -0.25f;
constexpr float tolerance = 1.0e-5f;
constexpr int lowPassKnob = 5;
constexpr float savedKnob = 0.25f;
constexpr float otherKnob = 0.9f;
// The order of the control inputs in products/filter/patch.yaml.
const juce::StringArray controls { "hp_frequency", "hp_q", "bell_frequency", "bell_q", "bell_gain", "lp_frequency", "lp_q" };

int fail (const juce::String& reason)
{
    std::cerr << reason << '\n';
    return 1;
}

std::unique_ptr<juce::PluginDescription> only (juce::VST3PluginFormat& format, const char* bundle)
{
    juce::OwnedArray<juce::PluginDescription> found;
    format.findAllTypesForFile (found, bundle);
    return found.size() == 1 ? std::make_unique<juce::PluginDescription> (*found[0]) : nullptr;
}
} // namespace

int main (int argc, char** argv)
{
    if (argc != 3)
        return fail ("usage: dandrum-product-filter-host-test <filter.vst3> <another-dandrum.vst3>");
    const juce::ScopedJuceInitialiser_GUI juceLibrary;
    juce::VST3PluginFormat format;
    const auto filter = only (format, argv[1]);
    const auto other = only (format, argv[2]);
    if (filter == nullptr || other == nullptr)
        return fail ("expected one plugin in each bundle");
    if (filter->name != title)
        return fail ("a host should list the product as " + juce::String (title) + ", got " + filter->name);
    if (filter->isInstrument)
        return fail ("the filter should be listed as an effect");
    if (filter->createIdentifierString() == other->createIdentifierString() || filter->uniqueId == other->uniqueId)
        return fail ("a host could not tell the filter from " + other->name);

    juce::String error;
    const auto plugin = format.createInstanceFromDescription (*filter, sampleRate, blockSize, error);
    if (plugin == nullptr)
        return fail ("the plugin did not load: " + error);
    for (int index = 0; index < controls.size(); ++index)
        if (const auto name = plugin->getParameters()[index]->getName (100); name != controls[index])
            return fail ("parameter " + juce::String (index + 1) + " should be named " + controls[index] + ", got " + name);

    plugin->enableAllBuses();
    plugin->prepareToPlay (sampleRate, blockSize);
    juce::AudioBuffer<float> buffer (
        juce::jmax (plugin->getTotalNumInputChannels(), plugin->getTotalNumOutputChannels()), blockSize);
    const auto play = [&] (float left, float right)
    {
        juce::MidiBuffer midi;
        buffer.clear();
        buffer.setSample (0, 0, left);
        buffer.setSample (1, 0, right);
        plugin->processBlock (buffer, midi);
    };
    for (int block = 0; block < settlingBlocks; ++block)
        play (0.0f, 0.0f);

    // The values FilterSpikeEngineTest.cpp asserts: the first sample of an RBJ
    // high-pass at 100 Hz into a low-pass at 8 kHz, at 48 kHz and a Q of sqrt(0.5).
    const auto omega = 2.0 * std::acos (-1.0) * 100.0 / sampleRate;
    const auto highPass = (1.0 + std::cos (omega)) * 0.5 / (1.0 + std::sin (omega) / (2.0 * std::sqrt (0.5)));
    const auto lowPass = 0.25 / (1.0 + std::sqrt (3.0 / 8.0));
    const auto expectedLeft = static_cast<float> (leftImpulse * highPass * lowPass);
    const auto expectedRight = static_cast<float> (rightImpulse * highPass * lowPass);
    play (leftImpulse, rightImpulse);
    const auto left = buffer.getSample (0, 0), right = buffer.getSample (1, 0);
    if (std::abs (left - expectedLeft) > tolerance || std::abs (right - expectedRight) > tolerance)
        return fail ("the impulse should come out as " + juce::String (expectedLeft, 6) + ", " + juce::String (expectedRight, 6)
                     + ", got " + juce::String (left, 6) + ", " + juce::String (right, 6));

    auto* knob = plugin->getParameters()[lowPassKnob];
    juce::MemoryBlock state;
    knob->setValue (savedKnob);
    play (0.0f, 0.0f);
    plugin->getStateInformation (state);
    knob->setValue (otherKnob);
    play (0.0f, 0.0f);
    plugin->setStateInformation (state.getData(), static_cast<int> (state.getSize()));
    play (0.0f, 0.0f);
    if (std::abs (knob->getValue() - savedKnob) > 1.0e-4f)
        return fail ("restoring the state should bring lp_frequency back to 0.25, got " + juce::String (knob->getValue()));
    plugin->releaseResources();
    std::cout << filter->name << ": effect, impulse " << left << ", " << right << ", told apart from " << other->name << '\n';
    return 0;
}
