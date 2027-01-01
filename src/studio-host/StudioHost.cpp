#include "StudioHost.h"

#include <cmath>

namespace studio_host
{
namespace
{
template <typename Devices>
juce::Array<juce::var> namesOf (const Devices& devices)
{
    juce::Array<juce::var> names;
    for (const auto& device : devices)
        names.add (device.name);
    return names;
}
/// Gives why there is no sound card, or nothing.
juce::String openAudio (juce::AudioDeviceManager& manager)
{
    const auto problem = manager.initialise (StudioHost::inputChannels, StudioPlayer::outputChannels, nullptr, true);
    return problem.isEmpty() ? problem : manager.initialise (0, StudioPlayer::outputChannels, nullptr, true); // a computer that only plays
}
constexpr double levelSteps = 100.0; // so that a quiet input is not a change to show each time
} // namespace

StudioHost::StudioHost (const StudioDescription& studio, StudioRuntime runtime, StudioSession::Log log, juce::AudioDeviceManager& devicesToUse)
    : folder (studio.folder), manager (devicesToUse), problem (openAudio (manager)), open (studio, atRateOf (std::move (runtime)), std::move (log))
{
}

StudioRuntime StudioHost::atRateOf (StudioRuntime runtime) const
{
    if (auto* device = manager.getCurrentAudioDevice())
        runtime.sampleRate = device->getCurrentSampleRate();
    return runtime;
}

StudioHost::~StudioHost()
{
    watcher.reset();
    if (! isStarted)
        return;
    midiChanges.reset();
    manager.removeChangeListener (this);
    manager.removeMidiInputDeviceCallback ({}, this);
    manager.removeAudioCallback (&open.player());
    manager.closeAudioDevice();
}

juce::String StudioHost::start (OpenWindow openWindow, WindowsChanged windowsChanged)
{
    manager.addAudioCallback (&open.player());
    inputLevel = manager.getInputLevelGetter();
    openMidiInputs();
    manager.addMidiInputDeviceCallback ({}, this); // an empty name means every enabled input
    manager.addChangeListener (this);
    midiChanges = juce::MidiDeviceListConnection::make ([this] {
        openMidiInputs();
        {
            const std::scoped_lock lock (outputsMutex);
            outputs.clear(); // one that came back is another device
        }
        look();
        open.devicesChanged();
    });
    isStarted = true;
    look();
    open.setApp ({ [this] { return devices(); }, std::move (openWindow), std::move (windowsChanged),
                   [this] (const auto& midi) { return send (midi); } });
    watcher = std::make_unique<StudioWatcher> (folder, [this] (const auto& changed) { open.apply (changed); });
    return open.start();
}

void StudioHost::openMidiInputs()
{
    for (const auto& input : juce::MidiInput::getAvailableDevices())
        manager.setMidiInputDeviceEnabled (input.identifier, true);
}

juce::String StudioHost::send (const SentMidi& midi)
{
    const std::scoped_lock lock (outputsMutex);
    const auto [known, isNew] = outputs.try_emplace (midi.output);
    auto& output = known->second;
    if (output == nullptr)
    {
        const auto missing = "There is no MIDI output \"" + midi.output + "\" to send to.";
        if (! isNew)
            return missing; // until a device comes or goes
        juce::StringArray names;
        for (const auto& device : juce::MidiOutput::getAvailableDevices())
        {
            names.add (device.name);
            if (device.name == midi.output && output == nullptr)
                output = juce::MidiOutput::openDevice (device.identifier);
        }
        if (output == nullptr)
            return missing + " The outputs are: " + (names.isEmpty() ? "none" : names.joinIntoString (", ")) + ".";
        output->startBackgroundThread();
    }
    juce::MidiBuffer one;
    one.addEvent (midi.message, 0);
    output->sendBlockOfMessages (one, midi.time, 1000.0);
    return {};
}

void StudioHost::look()
{
    auto* seen = new juce::DynamicObject;
    juce::var audio;
    if (auto* device = manager.getCurrentAudioDevice())
    {
        auto* described = new juce::DynamicObject;
        described->setProperty ("name", device->getName());
        described->setProperty ("sampleRate", device->getCurrentSampleRate());
        described->setProperty ("blockSize", device->getCurrentBufferSizeSamples());
        audio = described;
    }
    const auto reason = problem.isNotEmpty() ? problem : juce::String ("This computer has no audio output.");
    seen->setProperty ("audio", audio);
    seen->setProperty ("problem", audio.isObject() ? juce::var() : juce::var (reason));
    seen->setProperty ("midiInputs", namesOf (juce::MidiInput::getAvailableDevices()));
    seen->setProperty ("midiOutputs", namesOf (juce::MidiOutput::getAvailableDevices()));
    const std::scoped_lock lock (mutex);
    found = seen;
}

juce::var StudioHost::devices() const
{
    juce::var now;
    {
        const std::scoped_lock lock (mutex);
        now = found.clone();
    }
    const auto level = inputLevel != nullptr ? inputLevel->getCurrentLevel() : 0.0;
    now.getDynamicObject()->setProperty ("inputLevel", std::round (level * levelSteps) / levelSteps);
    return now;
}

void StudioHost::handleIncomingMidiMessage (juce::MidiInput* source, const juce::MidiMessage& message)
{
    receive (source->getName(), message);
}

void StudioHost::changeListenerCallback (juce::ChangeBroadcaster*)
{
    look();
    open.devicesChanged();
}
} // namespace studio_host
