#pragma once

#include <map>
#include <memory>

#include <juce_audio_utils/juce_audio_utils.h>

#include "StudioSession.h"
#include "StudioWatcher.h"

namespace studio_host
{
/// A studio played through this computer's devices: its audio output, and every MIDI input as its keys. It is made, used
/// and destroyed on the message thread.
class StudioHost final : private juce::MidiInputCallback, private juce::ChangeListener
{
public:
    static constexpr int inputChannels = 2;
    using OpenWindow = std::function<juce::String (const juce::String& page)>;

    /// Given the windows of a changed `studio.yaml`, from a thread of its own.
    using WindowsChanged = std::function<void (const std::vector<StudioDescription::Window>&)>;

    /// Opens the sound card. `devices` must outlive this object.
    StudioHost (const StudioDescription& studio, StudioRuntime runtime, StudioSession::Log log, juce::AudioDeviceManager& devices);
    ~StudioHost() override;

    /// Plays to the devices, starts the script and applies what is saved in the folder from then on. Without an audio device the studio is open all the same, and its
    /// devices say why. Gives why the script and the pages cannot be there, or nothing.
    juce::String start (OpenWindow openWindow, WindowsChanged windowsChanged);
    StudioSession& session() noexcept { return open; }

    /// The devices, as the studio API's `Devices`.
    juce::var devices() const;
    /// A message as from a MIDI input of that name.
    void receive (const juce::String& input, const juce::MidiMessage& message) { open.receive (input, message); }

private:
    void handleIncomingMidiMessage (juce::MidiInput* source, const juce::MidiMessage& message) override;
    void changeListenerCallback (juce::ChangeBroadcaster*) override;
    void openMidiInputs();
    StudioRuntime atRateOf (StudioRuntime runtime) const;
    juce::String send (const SentMidi& midi);
    void look();

    const juce::File folder;
    juce::AudioDeviceManager& manager;
    juce::AudioDeviceManager::LevelMeter::Ptr inputLevel;
    juce::MidiDeviceListConnection midiChanges;
    std::mutex outputsMutex;
    std::map<juce::String, std::unique_ptr<juce::MidiOutput>> outputs; // that were sent to, by their names; null if it is not there
    mutable std::mutex mutex;
    juce::var found;     // what `devices` gives but for the input's level
    juce::String problem;
    bool isStarted = false;
    StudioSession open; // after all that it asks for from its threads, so that it ends before they are gone
    std::unique_ptr<StudioWatcher> watcher; // last, so that it ends before what it changes

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (StudioHost)
};
} // namespace studio_host
