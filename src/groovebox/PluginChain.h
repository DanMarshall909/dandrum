#pragma once

#include <array>
#include <atomic>
#include <memory>
#include <vector>

#include <juce_audio_processors/juce_audio_processors.h>

#include "GrooveboxBindings.h"

namespace groovebox
{
/// What a project file says about a plugin.
struct PluginEntry
{
    juce::String name, format, file, id;

    static PluginEntry from (const juce::PluginDescription& description);
    static juce::String idOf (const juce::PluginDescription& description);
};

/// One plugin of a chain. Without an `instance` it could not be loaded, and only
/// holds its place and its state.
class ChainSlot
{
public:
    ChainSlot (PluginEntry entryToUse, std::unique_ptr<juce::AudioPluginInstance> instanceToUse);

    const PluginEntry entry;
    const std::unique_ptr<juce::AudioPluginInstance> instance;
    std::atomic<bool> isBypassed { false };
    /// Why there is no instance.
    juce::String error;
    /// The state to save when there is no instance to ask.
    juce::MemoryBlock keptState;

    bool isInstrument() const;
    juce::MemoryBlock state() const;

private:
    friend class PluginChain;
    void prepare (double sampleRate, int blockSize, juce::AudioPlayHead& playHead);
    void process (juce::AudioBuffer<float>& audio, const juce::MidiBuffer& midi);

    juce::AudioBuffer<float> channels;
    juce::MidiBuffer messages, missed;
};

/// The plugins of one track. All but `process` and `setKnob` belong to the
/// message thread.
class PluginChain
{
public:
    PluginChain();

    using Slots = std::vector<std::shared_ptr<ChainSlot>>;
    struct Assignment
    {
        std::weak_ptr<ChainSlot> slot;
        juce::String parameter;
    };

    /// An instrument replaces the one there is. An effect goes to the end.
    /// Returns false if the chain is full.
    bool add (std::shared_ptr<ChainSlot> slot);
    void remove (std::size_t index);
    /// Exchanges an effect with the one before it.
    void moveEarlier (std::size_t index);
    void replaceAll (Slots newSlots);
    const Slots& slots() const noexcept { return current; }

    void assign (int knob, std::size_t slot, const juce::String& parameter);
    void unassign (int knob);
    /// The plugin and parameter of a knob, or an empty text.
    juce::String assignmentText (int knob) const;
    /// The slot's index and the parameter, if the knob has one.
    std::optional<std::pair<std::size_t, juce::String>> assignment (int knob) const;

    void prepare (double sampleRate, int blockSize, juce::AudioPlayHead& playHead);

    /// Sets the knob's parameter from a MIDI value. Returns false if it has none.
    bool setKnob (int knob, int value);
    /// Adds the sound of the plugins to silence.
    void process (juce::AudioBuffer<float>& audio, const juce::MidiBuffer& midi);

private:
    using Targets = std::array<juce::AudioProcessorParameter*, knobCount>;
    void publish (Slots newSlots);
    juce::AudioProcessorParameter* target (int knob) const;

    Slots current;
    std::array<Assignment, knobCount> assignments;
    double rate = 0.0;
    int block = 0;
    juce::AudioPlayHead* head = nullptr;

    juce::SpinLock lock; // held to exchange these two; the audio thread never waits for it
    Slots playing;
    Targets targets {};
    juce::MidiBuffer messages, missed; // audio thread only
};
} // namespace groovebox
