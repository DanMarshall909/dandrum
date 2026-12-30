#pragma once

#include <juce_audio_utils/juce_audio_utils.h>

#include "GrooveboxEngine.h"
#include "MidiSender.h"

namespace groovebox
{
/// Connects the engine to the sound card, the MIDI devices and the keyboard on
/// the panel.
class GrooveboxDevices final : private juce::AudioIODeviceCallback,
                               private juce::MidiInputCallback,
                               private juce::MidiKeyboardState::Listener
{
public:
    /// Returns, through `error`, why there is no sound.
    GrooveboxDevices (GrooveboxEngine& engineToUse, const juce::XmlElement* savedSettings, juce::String& error);
    ~GrooveboxDevices() override;

    juce::AudioDeviceManager manager;
    juce::MidiKeyboardState keyboard;

    /// The name other programs see for the port that this app creates.
    static constexpr const char* portName = "Dandrum Groovebox";

private:
    void audioDeviceIOCallbackWithContext (const float* const* inputs, int inputCount, float* const* outputs,
                                           int outputCount, int frames,
                                           const juce::AudioIODeviceCallbackContext& context) override;
    void audioDeviceAboutToStart (juce::AudioIODevice* device) override;
    void audioDeviceStopped() override;
    void handleIncomingMidiMessage (juce::MidiInput* source, const juce::MidiMessage& message) override;
    void handleNoteOn (juce::MidiKeyboardState*, int channel, int note, float velocity) override;
    void handleNoteOff (juce::MidiKeyboardState*, int channel, int note, float velocity) override;

    /// For `sender` only.
    void send (const juce::MidiMessage& message);

    GrooveboxEngine& engine;
    std::unique_ptr<juce::MidiOutput> port;
    /// The one chosen in the settings. Changes only inside `sender.sendAllNow`.
    juce::MidiOutput* chosen = nullptr;
    MidiSender sender;
    juce::MidiMessageCollector collector;
    juce::MidiBuffer midiIn, midiOut;
    juce::AudioBuffer<float> mix;
    double rate = startRate;
};
} // namespace groovebox
