#pragma once

#include <optional>

#include <juce_audio_utils/juce_audio_utils.h>

#include "GrooveboxBindings.h"

/// The messages between the groovebox and a screen. A screen sees and commands
/// the groovebox through these alone, so one made without React can use them
/// too. `web/groovebox/src/pads.mjs` holds the same names.
///
/// State, from the groovebox:  {"groovebox":1,"track":1,"playing":false,"recording":false}
/// Note, from the screen:      {"note":36,"velocity":100,"on":true}
namespace groovebox::screen
{
/// The `groovebox` number of a state message. It changes when a screen written
/// for the old messages would misread the new ones.
constexpr int version = 1;
constexpr const char* versionKey = "groovebox";
constexpr const char* trackKey = "track";
constexpr const char* playingKey = "playing";
constexpr const char* recordingKey = "recording";
constexpr const char* noteKey = "note";
constexpr const char* velocityKey = "velocity";
constexpr const char* onKey = "on";
/// The names the messages travel under in the browser.
constexpr const char* stateEvent = "grooveboxState";
constexpr const char* noteEvent = "grooveboxNote";
constexpr const char* readyEvent = "grooveboxReady";
/// Notes from a screen arrive as the on-screen keyboard's do.
constexpr int keyboardChannel = 1;

struct Note
{
    int key, velocity;
    bool on;
};

/// Tracks count from 1. The same state always gives the same text.
juce::String stateMessage (const View& view);
/// Decides when a screen needs the state: at first, when it changes, and when
/// the screen asks.
class StateFeed final
{
public:
    /// The state message to send now, or nothing if the screen already has it.
    std::optional<juce::String> next (const View& view);
    /// Makes `next` send the state again, as a screen asks when it is ready.
    void resend() { sent.clear(); }

private:
    juce::String sent;
};

/// Nothing for text that is not a note message or has a value out of range. The
/// velocity of a note's end is not looked at, and may be left out.
std::optional<Note> readNote (const juce::String& message);
/// Plays a note message on `keys`, the state the on-screen keyboard plays, so
/// that it is heard and recorded the same way. False if it was refused.
bool receive (const juce::String& message, juce::MidiKeyboardState& keys);
/// Ends every note a screen holds on `keys`, as when it closes.
void releaseAll (juce::MidiKeyboardState& keys);
} // namespace groovebox::screen
