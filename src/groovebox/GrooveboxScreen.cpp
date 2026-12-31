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
    const auto key = wholeNumber (parsed[noteKey]), velocity = wholeNumber (parsed[velocityKey]);
    const auto& on = parsed[onKey];
    if (! key.has_value() || ! velocity.has_value() || ! on.isBool())
        return {};
    const Note note { *key, *velocity, static_cast<bool> (on) };
    if (note.key < 0 || note.velocity < (note.on ? 1 : 0))
        return {};
    return note;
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
} // namespace groovebox::screen
