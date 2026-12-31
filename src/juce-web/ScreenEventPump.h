#pragma once

#include <functional>

#include <juce_events/juce_events.h>

/// How a host gives a page the events its product has raised.
namespace dandrum::web
{
/// How often a host looks for events to send and for a page that has gone quiet.
inline constexpr int screenChecksPerSecond = 30;

/// Calls `drain` on a timer. JUCE runs timers on the message thread, so the events a product's Rust has queued
/// are taken and sent there and never in the audio callback. `drain` is the generated
/// `dandrum::screen_bindings::drainEvents`, given the web view's `emitEventIfBrowserIsVisible`.
class ScreenEventPump final : private juce::Timer
{
public:
    explicit ScreenEventPump (std::function<void()> drainToCall) : drain (std::move (drainToCall))
    {
        startTimerHz (screenChecksPerSecond);
    }

    ~ScreenEventPump() override { stopTimer(); }

private:
    void timerCallback() override { drain(); }

    const std::function<void()> drain;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (ScreenEventPump)
};
} // namespace dandrum::web
