#include "GrooveboxDevices.h"

namespace groovebox
{
GrooveboxDevices::GrooveboxDevices (GrooveboxEngine& engineToUse, const juce::XmlElement* savedSettings,
                                    juce::String& error)
    : engine (engineToUse),
      sender ([this] (const juce::MidiMessage& message) { send (message); })
{
    midiIn.ensureSize (midiBytes);
    midiOut.ensureSize (midiBytes);
    collector.reset (rate);
    error = manager.initialise (0, stereo, savedSettings, true);
    if (savedSettings == nullptr)
        for (const auto& device : juce::MidiInput::getAvailableDevices())
            manager.setMidiInputDeviceEnabled (device.identifier, true);
   #if ! JUCE_WINDOWS
    // Windows has no way for a program to offer a port.
    port = juce::MidiOutput::createNewDevice (portName);
   #endif
    keyboard.addListener (this);
    manager.addMidiInputDeviceCallback ({}, this);
    manager.addAudioCallback (this);
}

GrooveboxDevices::~GrooveboxDevices()
{
    manager.removeAudioCallback (this);
    manager.removeMidiInputDeviceCallback ({}, this);
    keyboard.removeListener (this);
}

void GrooveboxDevices::audioDeviceAboutToStart (juce::AudioIODevice* device)
{
    rate = device->getCurrentSampleRate();
    const auto block = device->getCurrentBufferSizeSamples();
    collector.reset (rate);
    mix.setSize (stereo, block);
    engine.prepare (rate, block);
    sender.sendAllNow ([this] { chosen = manager.getDefaultMidiOutput(); });
}

void GrooveboxDevices::audioDeviceStopped()
{
    // Nothing else ends the notes of external synths once no audio runs. The
    // manager calls this before it closes the MIDI output, too.
    sender.sendAllNow (
        [this]
        {
            releaseAll ([this] (const juce::MidiMessage& message) { send (message); });
            chosen = nullptr;
        });
}

void GrooveboxDevices::send (const juce::MidiMessage& message)
{
    for (auto* output : { port.get(), chosen })
        if (output != nullptr)
            output->sendMessageNow (message);
}

void GrooveboxDevices::audioDeviceIOCallbackWithContext (const float* const*, int, float* const* outputs,
                                                         int outputCount, int frames,
                                                         const juce::AudioIODeviceCallbackContext&)
{
    mix.setSize (stereo, frames, false, false, true);
    midiIn.clear();
    midiOut.clear();
    collector.removeNextBlockOfMessages (midiIn, frames);
    engine.process (mix, midiIn, midiOut);
    for (int channel = 0; channel < outputCount; ++channel)
    {
        if (outputs[channel] == nullptr)
            continue;
        juce::FloatVectorOperations::copy (outputs[channel], mix.getReadPointer (juce::jmin (channel, stereo - 1)),
                                           frames);
        if (channel >= stereo)
            juce::FloatVectorOperations::clear (outputs[channel], frames);
    }
    sender.add (midiOut, juce::Time::getMillisecondCounterHiRes(), rate);
}

void GrooveboxDevices::handleIncomingMidiMessage (juce::MidiInput*, const juce::MidiMessage& message)
{
    collector.addMessageToQueue (message);
}

void GrooveboxDevices::handleNoteOn (juce::MidiKeyboardState*, int channel, int note, float velocity)
{
    auto message = juce::MidiMessage::noteOn (channel, note, velocity);
    message.setTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001);
    collector.addMessageToQueue (message);
}

void GrooveboxDevices::handleNoteOff (juce::MidiKeyboardState*, int channel, int note, float velocity)
{
    auto message = juce::MidiMessage::noteOff (channel, note, velocity);
    message.setTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001);
    collector.addMessageToQueue (message);
}
} // namespace groovebox
