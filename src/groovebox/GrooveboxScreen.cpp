#include "GrooveboxScreen.h"

namespace groovebox::screen
{
namespace
{
bool isNumber (const juce::var& value)
{
    return value.isInt() || value.isInt64() || value.isDouble();
}

/// A key in a call, which JUCE may hold as an int or a double.
std::optional<int> keyOf (const juce::var& value)
{
    if (! isNumber (value))
        return {};
    const auto number = static_cast<double> (value);
    if (! juce::exactlyEqual (number, std::floor (number)) || number < 0.0 || number > midiMaximum)
        return {};
    return static_cast<int> (number);
}
} // namespace

juce::var state (const View& view)
{
    juce::DynamicObject::Ptr state = new juce::DynamicObject();
    state->setProperty (versionKey, version);
    state->setProperty (trackKey, view.track + 1);
    state->setProperty (playingKey, view.isPlaying);
    state->setProperty (recordingKey, view.isRecording);
    return juce::var (state.get());
}

std::optional<juce::var> StateFeed::next (const View& view)
{
    auto current = state (view);
    auto text = juce::JSON::toString (current, true);
    if (text == sent)
        return {};
    sent = std::move (text);
    return current;
}

NoteSession::NoteSession (juce::MidiKeyboardState& keysToPlay) : keys (keysToPlay) {}

NoteSession::~NoteSession()
{
    releaseAll();
}

juce::var NoteSession::noteOn (const juce::Array<juce::var>& arguments, double now)
{
    if (arguments.size() != 2)
        return "noteOn expects a MIDI note and a normalised velocity";
    const auto key = keyOf (arguments[0]);
    const auto velocity = isNumber (arguments[1]) ? static_cast<double> (arguments[1]) : 0.0;
    if (! key.has_value() || ! (velocity > 0.0 && velocity <= 1.0))
        return "noteOn requires a note from 0 to 127 and a velocity above 0 and up to 1";
    if (keys.isNoteOn (keyboardChannel, *key) && ! held.test (static_cast<std::size_t> (*key)))
        return "This note is held by something else";
    keys.noteOn (keyboardChannel, *key, static_cast<float> (velocity));
    held.set (static_cast<std::size_t> (*key));
    lastHeard = now;
    return {};
}

juce::var NoteSession::noteOff (const juce::Array<juce::var>& arguments, double now)
{
    if (arguments.size() != 1)
        return "noteOff expects a MIDI note";
    const auto key = keyOf (arguments[0]);
    if (! key.has_value())
        return "noteOff requires a note from 0 to 127";
    // Only a note this screen started is ended: another holder's stays.
    if (held.test (static_cast<std::size_t> (*key)))
    {
        held.reset (static_cast<std::size_t> (*key));
        keys.noteOff (keyboardChannel, *key, 0.0f);
    }
    lastHeard = now;
    return {};
}

juce::var NoteSession::heartbeat (const juce::Array<juce::var>&, double now)
{
    lastHeard = now;
    return {};
}

bool NoteSession::expire (double now)
{
    if (held.none() || now - lastHeard < noteLeaseMilliseconds)
        return false;
    releaseAll();
    return true;
}

void NoteSession::releaseAll()
{
    for (std::size_t key = 0; key < held.size(); ++key)
        if (held.test (key))
            keys.noteOff (keyboardChannel, static_cast<int> (key), 0.0f);
    held.reset();
}
} // namespace groovebox::screen
