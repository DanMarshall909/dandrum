// An event raised in Rust is sent to the page by the host's UI timer, on the message thread, while another
// thread stands where the audio callback runs. The bindings are the screen-bindings fixture's.
#include <atomic>
#include <iostream>
#include <stdexcept>
#include <thread>
#include <utility>
#include <vector>

#include <juce_events/juce_events.h>

#include "Bindings.h"
#include "ScreenEventPump.h"

namespace
{
void require (bool condition, const juce::String& reason)
{
    if (! condition)
        throw std::runtime_error (reason.toStdString());
}

juce::var values (std::initializer_list<std::pair<const char*, juce::var>> named)
{
    auto* object = new juce::DynamicObject();
    for (const auto& [name, value] : named)
        object->setProperty (name, value);
    return juce::var (object);
}

/// Long enough for several ticks of the pump.
constexpr int severalTicksMilliseconds = 8 * 1000 / dandrum::web::screenChecksPerSecond;

void eventsAreSentByTheTimerOnTheMessageThread()
{
    namespace bindings = dandrum::screen_bindings;
    struct Sent
    {
        juce::String event;
        juce::var payload;
    };
    std::vector<Sent> sent;
    auto offMessageThread = 0;
    const dandrum::web::ScreenEventPump pump ([&]
    {
        bindings::drainEvents ([&] (const char* event, const juce::var& payload)
        {
            offMessageThread += juce::MessageManager::getInstance()->isThisTheMessageThread() ? 0 : 1;
            sent.push_back ({ event, payload });
        });
    });

    // Stands where the audio callback runs, for as long as events are raised and sent.
    std::atomic<bool> playing { true };
    std::atomic<int> blocks { 0 };
    std::thread audio ([&]
    {
        while (playing)
        {
            ++blocks;
            std::this_thread::yield();
        }
    });

    const auto answer = bindings::dispatch (bindings::calls::call_announce,
                                            values ({ { "flag", true }, { "count", -7 }, { "ratio", 0.125 }, { "label", juce::String::fromUTF8 ("héllo") } }));
    require (answer["ok"], "the call that raises the events is answered: " + juce::JSON::toString (answer));
    require (sent.empty(), "an event is not sent from inside the call that raised it");

    juce::MessageManager::getInstance()->runDispatchLoopUntil (severalTicksMilliseconds);
    playing = false;
    audio.join();

    require (blocks > 0, "the thread standing for the audio callback ran meanwhile");
    require (offMessageThread == 0, "every event is sent on the message thread");
    require (sent.size() == 3, "the timer sends each event once, got " + juce::String (static_cast<int> (sent.size())));
    require (sent[0].event == bindings::events::event_ticked && sent[0].payload.getDynamicObject()->getProperties().isEmpty(),
             "first the event with no payload");
    const auto& everything = sent[1].payload;
    require (sent[1].event == bindings::events::event_everythingHappened && everything["flag"].isBool() && everything["flag"]
                 && everything["count"].isInt() && static_cast<int> (everything["count"]) == -7
                 && everything["ratio"].isDouble() && juce::exactlyEqual (static_cast<double> (everything["ratio"]), 0.125)
                 && everything["label"].toString() == juce::String::fromUTF8 ("héllo"),
             "then the event carrying exactly the values given: " + juce::JSON::toString (everything));
    require (sent[2].event == bindings::events::event_levelChanged && juce::exactlyEqual (static_cast<double> (sent[2].payload["level"]), 0.25),
             "then the level only Rust chose");
}

void aStoppedPumpSendsNothing()
{
    namespace bindings = dandrum::screen_bindings;
    auto sent = 0;
    {
        const dandrum::web::ScreenEventPump pump ([&] { bindings::drainEvents ([&] (const char*, const juce::var&) { ++sent; }); });
        bindings::dispatch (bindings::calls::call_flood, values ({ { "times", 2 } }));
    }
    juce::MessageManager::getInstance()->runDispatchLoopUntil (severalTicksMilliseconds);
    require (sent == 0, "a pump that is gone takes no events");
    bindings::drainEvents ([&] (const char*, const juce::var&) { ++sent; });
    require (sent == 2, "they wait in the queue for the next host that asks");
}
} // namespace

int main()
{
    const juce::ScopedJuceInitialiser_GUI juceLibrary;
    const std::pair<const char*, void (*)()> tests[] {
        { "events are sent by the timer on the message thread", eventsAreSentByTheTimerOnTheMessageThread },
        { "a stopped pump sends nothing", aStoppedPumpSendsNothing },
    };
    auto failures = 0;
    for (const auto& [name, test] : tests)
    {
        try
        {
            test();
            std::cout << "ok   " << name << '\n';
        }
        catch (const std::exception& error)
        {
            ++failures;
            std::cout << "FAIL " << name << ": " << error.what() << '\n';
        }
    }
    return failures == 0 ? 0 : 1;
}
