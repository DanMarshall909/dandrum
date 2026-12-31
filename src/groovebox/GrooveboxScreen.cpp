#include "GrooveboxScreen.h"

namespace groovebox::screen
{
namespace
{
/// A whole number in a JSON message, which JUCE may hold as an int or a double.
std::optional<int> wholeNumber (const juce::var& value)
{
    if (! value.isInt() && ! value.isInt64() && ! value.isDouble())
        return {};
    const auto number = static_cast<double> (value);
    if (! juce::exactlyEqual (number, std::floor (number)) || std::abs (number) > midiMaximum)
        return {};
    return static_cast<int> (number);
}
} // namespace

juce::String stateMessage (const View& view)
{
    juce::DynamicObject::Ptr state = new juce::DynamicObject();
    state->setProperty (versionKey, version);
    state->setProperty (trackKey, view.track + 1);
    state->setProperty (playingKey, view.isPlaying);
    state->setProperty (recordingKey, view.isRecording);
    return juce::JSON::toString (juce::var (state.get()), true);
}

std::optional<juce::String> StateFeed::next (const View& view)
{
    auto state = stateMessage (view);
    if (state == sent)
        return {};
    sent = state;
    return state;
}

std::optional<Note> readNote (const juce::String& message)
{
    juce::var parsed;
    if (juce::JSON::parse (message, parsed).failed() || parsed.getDynamicObject() == nullptr)
        return {};
    const auto key = wholeNumber (parsed[noteKey]);
    const auto& on = parsed[onKey];
    if (! key.has_value() || *key < 0 || ! on.isBool())
        return {};
    if (! static_cast<bool> (on))
        return Note { *key, 0, false }; // an end has no use for a velocity
    const auto velocity = wholeNumber (parsed[velocityKey]);
    if (! velocity.has_value() || *velocity < 1)
        return {};
    return Note { *key, *velocity, true };
}

bool receive (const juce::String& message, juce::MidiKeyboardState& keys)
{
    const auto note = readNote (message);
    if (! note.has_value())
        return false;
    if (note->on)
        keys.noteOn (keyboardChannel, note->key, static_cast<float> (note->velocity) / static_cast<float> (midiMaximum));
    else
        keys.noteOff (keyboardChannel, note->key, 0.0f);
    return true;
}

void releaseAll (juce::MidiKeyboardState& keys)
{
    for (int key = 0; key <= midiMaximum; ++key)
        if (keys.isNoteOn (keyboardChannel, key))
            keys.noteOff (keyboardChannel, key, 0.0f);
}
} // namespace groovebox::screen
