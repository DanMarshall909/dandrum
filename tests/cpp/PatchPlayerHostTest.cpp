// Loads a built VST3 bundle through JUCE's plugin host, as a DAW does.
#include <cmath>
#include <iostream>
#include <memory>

#include <juce_audio_utils/juce_audio_utils.h>

namespace
{
constexpr double sampleRate = 48000.0;
constexpr int blockSize = 128;
constexpr int renderedBlocks = 60;
constexpr int hostedKnobs = 32;
constexpr float savedKnob = 0.7f;
constexpr float otherKnob = 0.2f;

int fail (const juce::String& reason)
{
    std::cerr << reason << '\n';
    return 1;
}
} // namespace

int main (int argc, char** argv)
{
    if (argc != 2)
        return fail ("usage: dandrum-patch-player-host-test <bundle.vst3>");
    const juce::ScopedJuceInitialiser_GUI juceLibrary;
    juce::VST3PluginFormat format;
    juce::OwnedArray<juce::PluginDescription> found;
    format.findAllTypesForFile (found, argv[1]);
    if (found.size() != 1)
        return fail ("expected one plugin in the bundle, found " + juce::String (found.size()));

    juce::String error;
    const auto plugin = format.createInstanceFromDescription (*found[0], sampleRate, blockSize, error);
    if (plugin == nullptr)
        return fail ("the plugin did not load: " + error);

    auto knobs = 0;
    for (const auto* parameter : plugin->getParameters())
        knobs += parameter->getName (100).startsWith ("MIDI CC") ? 0 : 1;
    if (knobs < hostedKnobs)
        return fail ("expected 32 knobs, found " + juce::String (knobs));
    const auto isInstrument = found[0]->isInstrument;
    const auto controls = isInstrument
                              ? juce::StringArray { "cutoff", "resonance", "sweep", "attack_ms", "decay_ms", "release_ms", "level", "bass", "drive" }
                              : juce::StringArray { "cutoff", "resonance", "wobble", "wobble_hz", "level", "bass", "drive" };
    for (int index = 0; index < controls.size(); ++index)
        if (const auto name = plugin->getParameters()[index]->getName (100); name != controls[index])
            return fail ("knob " + juce::String (index + 1) + " should be named " + controls[index] + ", got " + name);

    plugin->enableAllBuses();
    plugin->prepareToPlay (sampleRate, blockSize);
    juce::AudioBuffer<float> buffer (
        juce::jmax (plugin->getTotalNumInputChannels(), plugin->getTotalNumOutputChannels()), blockSize);
    auto peak = 0.0f;
    for (int block = 0; block < renderedBlocks; ++block)
    {
        buffer.clear();
        juce::MidiBuffer midi;
        if (isInstrument && block == 0)
            midi.addEvent (juce::MidiMessage::noteOn (1, 60, 0.8f), 0);
        if (! isInstrument)
            juce::FloatVectorOperations::fill (buffer.getWritePointer (0), 0.25f, blockSize);
        plugin->processBlock (buffer, midi);
        peak = juce::jmax (peak, buffer.getMagnitude (0, 0, blockSize));
    }
    if (peak < 0.02f)
        return fail ("the plugin made no sound");

    auto* knob = plugin->getParameters()[0];
    const auto playBlock = [&]
    {
        juce::MidiBuffer midi;
        plugin->processBlock (buffer, midi);
    };
    juce::MemoryBlock state;
    knob->setValue (savedKnob);
    playBlock();
    plugin->getStateInformation (state);
    knob->setValue (otherKnob);
    playBlock();
    plugin->setStateInformation (state.getData(), static_cast<int> (state.getSize()));
    playBlock();
    if (std::abs (knob->getValue() - savedKnob) > 1.0e-4f)
        return fail ("restoring the state should bring the knob back to 0.7, got " + juce::String (knob->getValue()));
    plugin->releaseResources();
    std::cout << found[0]->name << ": " << (isInstrument ? "instrument" : "effect") << ", " << knobs
              << " parameters, " << plugin->getTotalNumInputChannels() << " in, "
              << plugin->getTotalNumOutputChannels() << " out, peak " << peak << '\n';
    return 0;
}
