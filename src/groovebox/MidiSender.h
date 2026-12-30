#pragma once

#include <array>
#include <functional>

#include <juce_audio_basics/juce_audio_basics.h>

#include "GrooveboxBindings.h"

namespace groovebox
{
/// Takes MIDI from the audio thread without locks or allocation, and sends each
/// message at its time from a thread of its own.
class MidiSender final : private juce::Thread
{
public:
    using Send = std::function<void (const juce::MidiMessage&)>;

    /// `send` is called on this object's thread, or by `sendAllNow`.
    explicit MidiSender (Send send);
    ~MidiSender() override;

    /// For one audio thread. Frame 0 of `midi` is at `startMs`, on the clock of
    /// `Time::getMillisecondCounterHiRes`.
    void add (const juce::MidiBuffer& midi, double startMs, double sampleRate);
    /// Sends what waits at once, then runs `last` before anything new is sent.
    void sendAllNow (const std::function<void()>& last);

private:
    struct Item
    {
        double timeMs;
        std::uint8_t bytes[3];
        int length;
    };
    void run() override;
    void sendUntil (double timeMs);

    const Send sendMessage;
    juce::CriticalSection readLock; // for the two that take items out
    juce::AbstractFifo fifo { maxMidiEvents };
    std::array<Item, maxMidiEvents> items;
};
} // namespace groovebox
