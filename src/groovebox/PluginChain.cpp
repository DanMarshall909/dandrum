#include "PluginChain.h"

#include <utility>

namespace groovebox
{
namespace
{
constexpr int messageBytes = 16384;

juce::AudioProcessorParameter* findParameter (const ChainSlot& slot, const juce::String& id)
{
    if (slot.instance != nullptr)
        for (auto* parameter : slot.instance->getParameters())
            if (auto* hosted = dynamic_cast<juce::HostedAudioProcessorParameter*> (parameter))
                if (hosted->getParameterID() == id)
                    return parameter;
    return nullptr;
}

float parameterValue (int midiValue) { return static_cast<float> (midiValue) / static_cast<float> (midiMaximum); }

/// Keeps the messages of a block that could not play, so that no note stays on.
void keep (juce::MidiBuffer& missed, const juce::MidiBuffer& midi)
{
    if (missed.data.size() + midi.data.size() <= messageBytes)
        for (const auto message : midi)
            missed.addEvent (message.data, message.numBytes, 0);
}

/// Puts what was missed before the messages of this block.
void collect (juce::MidiBuffer& messages, juce::MidiBuffer& missed, const juce::MidiBuffer& midi, int frames)
{
    messages.clear();
    messages.addEvents (missed, 0, 1, 0);
    messages.addEvents (midi, 0, frames, 0);
    missed.clear();
}
} // namespace

juce::String PluginEntry::idOf (const juce::PluginDescription& description)
{
    return juce::String::toHexString (description.uniqueId);
}

PluginEntry PluginEntry::from (const juce::PluginDescription& description)
{
    return { description.name, description.pluginFormatName, description.fileOrIdentifier, idOf (description) };
}

ChainSlot::ChainSlot (PluginEntry entryToUse, std::unique_ptr<juce::AudioPluginInstance> instanceToUse)
    : entry (std::move (entryToUse)), instance (std::move (instanceToUse)),
      makesSound (instance != nullptr && instance->getPluginDescription().isInstrument)
{
    messages.ensureSize (2 * messageBytes);
    missed.ensureSize (messageBytes);
}

bool ChainSlot::updateState()
{
    if (instance == nullptr)
        return true;
    juce::MemoryBlock state;
    if (auto* source = dynamic_cast<StateSource*> (instance.get()))
    {
        if (! source->saveState (state))
            return false;
    }
    else
    {
        instance->getStateInformation (state);
    }
    keptState = std::move (state);
    return true;
}

void ChainSlot::loadState (juce::MemoryBlock state)
{
    keptState = std::move (state);
    if (instance != nullptr)
        instance->setStateInformation (keptState.getData(), static_cast<int> (keptState.getSize()));
}

void ChainSlot::prepare (double sampleRate, int blockSize, juce::AudioPlayHead& playHead)
{
    if (instance == nullptr)
        return;
    instance->setPlayHead (&playHead);
    instance->releaseResources();
    instance->setRateAndBufferSizeDetails (sampleRate, blockSize);
    instance->prepareToPlay (sampleRate, blockSize);
    channels.setSize (juce::jmax (stereo, instance->getTotalNumInputChannels(), instance->getTotalNumOutputChannels()),
                      blockSize);
}

void ChainSlot::process (juce::AudioBuffer<float>& audio, const juce::MidiBuffer& midi)
{
    const auto frames = audio.getNumSamples();
    if (instance == nullptr || frames > channels.getNumSamples())
        return;
    const auto isOff = isBypassed.load();
    const auto passesAudio = isOff && ! isInstrument();
    const juce::ScopedTryLock scopedLock (instance->getCallbackLock());
    if (! scopedLock.isLocked() || instance->isSuspended())
    {
        keep (missed, midi);
        if (! passesAudio)
            audio.clear();
        return;
    }
    channels.clear();
    for (int channel = 0; channel < juce::jmin (stereo, instance->getMainBusNumInputChannels()); ++channel)
        channels.copyFrom (channel, 0, audio, channel, 0, frames);
    // A plugin may write to these.
    collect (messages, missed, midi, frames);
    // A plugin that is off still runs, so that its notes end and its settings change.
    if (isOff)
    {
        missed.swapWith (messages);
        messages.clear();
        for (const auto message : missed)
            if (! message.getMessage().isNoteOn())
                messages.addEvent (message.data, message.numBytes, message.samplePosition);
        missed.clear();
    }
    juce::AudioBuffer<float> view (channels.getArrayOfWritePointers(), channels.getNumChannels(), frames);
    instance->processBlock (view, messages);
    if (isOff)
    {
        if (! passesAudio)
            audio.clear();
        return;
    }
    const auto outputs = instance->getMainBusNumOutputChannels();
    for (int channel = 0; channel < stereo && outputs > 0; ++channel)
        audio.copyFrom (channel, 0, channels, juce::jmin (channel, outputs - 1), 0, frames);
}

PluginChain::PluginChain()
{
    messages.ensureSize (2 * messageBytes);
    missed.ensureSize (messageBytes);
    missedKnobs.fill (none);
}

bool PluginChain::add (std::shared_ptr<ChainSlot> slot)
{
    auto next = current;
    if (slot->isInstrument())
    {
        if (! next.empty() && next.front()->isInstrument())
            next.erase (next.begin());
        next.insert (next.begin(), std::move (slot));
    }
    else
    {
        next.push_back (std::move (slot));
    }
    if (next.size() > static_cast<std::size_t> (maxPlugins))
        return false;
    replaceAll (std::move (next));
    return true;
}

void PluginChain::remove (std::size_t index)
{
    auto next = current;
    if (index < next.size())
        next.erase (next.begin() + static_cast<std::ptrdiff_t> (index));
    replaceAll (std::move (next));
}

void PluginChain::moveEarlier (std::size_t index)
{
    auto next = current;
    if (index > 0 && index < next.size() && ! next[index - 1]->isInstrument())
        std::swap (next[index], next[index - 1]);
    replaceAll (std::move (next));
}

void PluginChain::replaceAll (Slots newSlots)
{
    for (const auto& slot : newSlots)
        if (head != nullptr && std::find (current.begin(), current.end(), slot) == current.end())
            slot->prepare (rate, block, *head);
    publish (std::move (newSlots));
}

void PluginChain::prepare (double sampleRate, int blockSize, juce::AudioPlayHead& playHead)
{
    rate = sampleRate;
    block = blockSize;
    head = &playHead;
    for (const auto& slot : current)
        slot->prepare (rate, block, playHead);
}

void PluginChain::publish (Slots newSlots)
{
    current = std::move (newSlots);
    auto next = current;
    Targets nextTargets;
    for (int knob = 0; knob < knobCount; ++knob)
        nextTargets[static_cast<std::size_t> (knob)] = target (knob);
    {
        const juce::SpinLock::ScopedLockType scopedLock (lock);
        playing.swap (next);
        targets = nextTargets;
    }
    // `next` now holds the plugins that were removed, and frees them here.
}

juce::AudioProcessorParameter* PluginChain::target (int knob) const
{
    const auto found = assignment (knob);
    return found ? findParameter (*current[found->first], found->second) : nullptr;
}

void PluginChain::assign (int knob, std::size_t slot, const juce::String& parameter)
{
    if (slot < current.size())
        assignments[static_cast<std::size_t> (knob)] = { current[slot], parameter };
    publish (current);
}

void PluginChain::unassign (int knob)
{
    assignments[static_cast<std::size_t> (knob)] = {};
    publish (current);
}

std::optional<std::pair<std::size_t, juce::String>> PluginChain::assignment (int knob) const
{
    const auto& wanted = assignments[static_cast<std::size_t> (knob)];
    const auto slot = std::find (current.begin(), current.end(), wanted.slot.lock());
    if (slot == current.end())
        return std::nullopt;
    return std::pair { static_cast<std::size_t> (slot - current.begin()), wanted.parameter };
}

juce::String PluginChain::assignmentText (int knob) const
{
    const auto found = assignment (knob);
    if (! found)
        return {};
    const auto* parameter = target (knob);
    return parameter != nullptr ? parameter->getName (64) : found->second;
}

bool PluginChain::setKnob (int knob, int value)
{
    const juce::SpinLock::ScopedTryLockType scopedLock (lock);
    if (! scopedLock.isLocked())
    {
        missedKnobs[static_cast<std::size_t> (knob)] = value;
        return true;
    }
    missedKnobs[static_cast<std::size_t> (knob)] = none;
    auto* parameter = targets[static_cast<std::size_t> (knob)];
    if (parameter != nullptr)
        parameter->setValue (parameterValue (value));
    return parameter != nullptr;
}

void PluginChain::process (juce::AudioBuffer<float>& audio, const juce::MidiBuffer& midi)
{
    const juce::SpinLock::ScopedTryLockType scopedLock (lock);
    if (! scopedLock.isLocked())
    {
        keep (missed, midi);
        return;
    }
    for (std::size_t knob = 0; knob < targets.size(); ++knob)
        if (const auto value = std::exchange (missedKnobs[knob], none); value != none && targets[knob] != nullptr)
            targets[knob]->setValue (parameterValue (value));
    collect (messages, missed, midi, audio.getNumSamples());
    for (const auto& slot : playing)
        slot->process (audio, messages);
}
} // namespace groovebox
