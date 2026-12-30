#include "GrooveboxDevices.h"

namespace groovebox
{
namespace
{
constexpr int stereo = 2;
constexpr int midiBytes = 65536;
} // namespace

GrooveboxDevices::GrooveboxDevices (GrooveboxEngine& engineToUse, const juce::XmlElement* savedSettings,
                                    juce::String& error)
    : engine (engineToUse)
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
    if (port != nullptr)
        port->startBackgroundThread();
    keyboard.addListener (this);
    manager.addMidiInputDeviceCallback ({}, this);
    manager.addAudioCallback (this);
}

GrooveboxDevices::~GrooveboxDevices()
{
    manager.removeAudioCallback (this);
    manager.removeMidiInputDeviceCallback ({}, this);
    keyboard.removeListener (this);
    // Nothing else will end the notes of external synths now.
    for (auto* output : { port.get(), manager.getDefaultMidiOutput() })
        if (output != nullptr)
        {
            output->clearAllPendingMessages();
            for (int channel = 1; channel <= channelCount; ++channel)
                output->sendMessageNow (juce::MidiMessage::allNotesOff (channel));
        }
}

void GrooveboxDevices::audioDeviceAboutToStart (juce::AudioIODevice* device)
{
    rate = device->getCurrentSampleRate();
    const auto block = device->getCurrentBufferSizeSamples();
    collector.reset (rate);
    mix.setSize (stereo, block);
    engine.prepare (rate, block);
    if (auto* output = manager.getDefaultMidiOutput())
        output->startBackgroundThread();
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
    if (! midiOut.isEmpty())
    {
        sendTo (port.get());
        sendTo (manager.getDefaultMidiOutput());
    }
}

void GrooveboxDevices::sendTo (juce::MidiOutput* output)
{
    if (output == nullptr)
        return;
    // The device's background thread sends each message at its time.
    if (! output->isBackgroundThreadRunning())
        output->startBackgroundThread();
    output->sendBlockOfMessages (midiOut, juce::Time::getMillisecondCounterHiRes(), rate);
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
