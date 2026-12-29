// Loads a built VST3 bundle through JUCE's plugin host, as a DAW does.
#include <iostream>
#include <memory>

#include <juce_audio_utils/juce_audio_utils.h>

namespace
{
constexpr double sampleRate = 48000.0;
constexpr int blockSize = 128;
constexpr int renderedBlocks = 60;
constexpr int hostedKnobs = 32;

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
    if (plugin->getParameters()[0]->getName (100) != "cutoff")
        return fail ("the first knob should be named after the starter's first control, got "
                     + plugin->getParameters()[0]->getName (100));

    plugin->enableAllBuses();
    plugin->prepareToPlay (sampleRate, blockSize);
    juce::AudioBuffer<float> buffer (
        juce::jmax (plugin->getTotalNumInputChannels(), plugin->getTotalNumOutputChannels()), blockSize);
    const auto isInstrument = found[0]->isInstrument;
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

    juce::MemoryBlock state;
    plugin->getStateInformation (state);
    plugin->setStateInformation (state.getData(), static_cast<int> (state.getSize()));
    plugin->releaseResources();
    std::cout << found[0]->name << ": " << (isInstrument ? "instrument" : "effect") << ", " << knobs
              << " parameters, " << plugin->getTotalNumInputChannels() << " in, "
              << plugin->getTotalNumOutputChannels() << " out, peak " << peak << '\n';
    return 0;
}
