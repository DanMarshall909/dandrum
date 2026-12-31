#pragma once

#include <bitset>
#include <optional>

#include <juce_audio_utils/juce_audio_utils.h>

#include "GrooveboxBindings.h"
#include "../juce-web/ScreenNotes.h"

/// What a screen and the groovebox say to each other: named calls, each
/// answered, and named events. The names, arguments and answers are the ones
/// Trigger's screens use with a JUCE host (`InstrumentHostWebBridge`), so one
/// page-side contract serves both. `web/groovebox/src/engine/contract.mjs`
/// holds the same names, and a test keeps the two equal.
///
/// Calls from the screen:
///   noteOn (note, velocity)   note 0 to 127, velocity above 0 and up to 1;
///                             refused while that note is down on the
///                             on-screen keyboard
///   noteOff (note)
///   noteHeartbeat ()          keeps held notes sounding; see noteLeaseMilliseconds
///   getGrooveboxState ()      answered with the state
/// A note call is answered with nothing when taken, and with a string saying
/// what was wrong when refused.
///
/// Event from the groovebox:
///   grooveboxStateChanged     {"groovebox":1,"track":1,"playing":false,"recording":false}
namespace groovebox::screen
{
/// The `groovebox` number of a state. It changes when a screen written for the
/// old contract would misread the new one.
constexpr int version = 1;
constexpr const char* versionKey = "groovebox";
constexpr const char* trackKey = "track";
constexpr const char* playingKey = "playing";
constexpr const char* recordingKey = "recording";
constexpr const char* noteOnCall = "noteOn";
constexpr const char* noteOffCall = "noteOff";
constexpr const char* noteHeartbeatCall = "noteHeartbeat";
constexpr const char* stateCall = "getGrooveboxState";
constexpr const char* stateChangedEvent = "grooveboxStateChanged";
/// A screen's notes end when it has sent no note call and no heartbeat for
/// this long: the value every Dandrum host keeps.
using dandrum::web::noteLeaseMilliseconds;
/// Notes from a screen arrive as the on-screen keyboard's do.
constexpr int keyboardChannel = 1;

/// The state as a JSON object. Tracks count from 1.
juce::var state (const View& view);

/// Decides when a screen needs a state event: at first and when the state changes.
class StateFeed final
{
public:
    /// The state to send now, or nothing if the screen already has it.
    std::optional<juce::var> next (const View& view);

private:
    juce::String sent;
};

/// The notes one screen holds. They play on `keys`, the state the on-screen
/// keyboard plays, so they are heard and recorded the same way. `keys` knows
/// only whether a note is down, not who holds it, so a note already down on
/// it is refused here, as Trigger's hosts refuse a note another editor holds.
/// Notes from a MIDI controller do not pass through `keys` and are not seen. Times are in
/// milliseconds from any fixed start.
class NoteSession final
{
public:
    explicit NoteSession (juce::MidiKeyboardState& keysToPlay);
    ~NoteSession();

    juce::var noteOn (const juce::Array<juce::var>& arguments, double now);
    juce::var noteOff (const juce::Array<juce::var>& arguments, double now);
    juce::var heartbeat (const juce::Array<juce::var>& arguments, double now);
    /// Ends the notes if the screen has been quiet for a lease. True if any ended.
    bool expire (double now);
    /// Ends every note this screen holds, and no other.
    void releaseAll();

private:
    juce::MidiKeyboardState& keys;
    std::bitset<midiMaximum + 1> held;
    double lastHeard = 0.0;
};
} // namespace groovebox::screen
