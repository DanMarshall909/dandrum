#include "MidiSender.h"

#include <algorithm>
#include <limits>

namespace groovebox
{
namespace
{
constexpr int pollMs = 1;
constexpr int stopMs = 1000;
} // namespace

MidiSender::MidiSender (Send send) : Thread ("Groovebox MIDI"), sendMessage (std::move (send))
{
    startThread (Priority::highest);
}

MidiSender::~MidiSender() { stopThread (stopMs); }

void MidiSender::add (const juce::MidiBuffer& midi, double startMs, double sampleRate)
{
    for (const auto message : midi)
    {
        Item item { startMs + message.samplePosition * 1000.0 / sampleRate, {}, message.numBytes };
        if (message.numBytes > static_cast<int> (std::size (item.bytes)))
            continue;
        std::copy_n (message.data, message.numBytes, item.bytes);
        fifo.write (1).forEach ([&] (int index) { items[static_cast<std::size_t> (index)] = item; });
    }
}

void MidiSender::sendAllNow (const std::function<void()>& last)
{
    const juce::ScopedLock lock (readLock);
    sendUntil (std::numeric_limits<double>::max());
    last();
}

void MidiSender::run()
{
    while (! threadShouldExit())
    {
        {
            const juce::ScopedLock lock (readLock);
            sendUntil (juce::Time::getMillisecondCounterHiRes());
        }
        wait (pollMs);
    }
}

void MidiSender::sendUntil (double timeMs)
{
    while (fifo.getNumReady() > 0)
    {
        int first = 0, count = 0, unusedStart = 0, unusedCount = 0;
        fifo.prepareToRead (1, first, count, unusedStart, unusedCount);
        const auto item = items[static_cast<std::size_t> (first)];
        if (item.timeMs > timeMs)
            return;
        fifo.finishedRead (1);
        sendMessage (juce::MidiMessage (item.bytes, item.length));
    }
}
} // namespace groovebox
