#include "ProductScreen.h"

namespace patch_player
{
namespace
{
namespace calls = dandrum::screen_calls;

/// As much of `text` as fits in `bytes` of UTF-8, cut between characters.
juce::String fitting (juce::String text, int bytes)
{
    while (static_cast<int> (text.getNumBytesAsUTF8()) > bytes)
        text = text.dropLastCharacters (1);
    return text;
}
} // namespace

ProductScreen::ProductScreen (PatchPlayerProcessor& processorToPlay, Clock clockToRead)
    : processor (processorToPlay),
      clock (std::move (clockToRead)),
      notes ([this] (int note, float velocity) { processor.playScreenNote (note, velocity); })
{
}

void ProductScreen::tick (const Emit& emit, bool pageIsShowing)
{
    notes.expire (clock());
    if (! pageIsShowing)
        return;
    for (const auto& each : controls())
    {
        const auto reading = read (each);
        const auto normalised = static_cast<float> (reading.normalised);
        if (const auto found = told.find (each.name); found != told.end() && juce::exactlyEqual (found->second, normalised))
            continue;
        told[each.name] = normalised;
        if (const auto payload = calls::payloadOf (calls::ControlChangedEvent { each.name, reading.normalised, reading.value, reading.text }))
            emit (calls::events::event_controlChanged, *payload);
    }
}

const std::vector<ProductScreen::Control>& ProductScreen::controls()
{
    if (const auto version = processor.surfaceVersion(); knownVersion != version)
    {
        knownVersion = version;
        known.clear();
        for (const auto& port : processor.surface().controlInputs)
            if (port.source.kind == ControlSource::Kind::knob)
                known.push_back ({ port.name, port.range, port.source.number });
    }
    return known;
}

std::variant<ProductScreen::Control, calls::Refusal> ProductScreen::control (const juce::String& name)
{
    juce::StringArray names;
    for (const auto& each : controls())
    {
        if (each.name == name)
            return each;
        names.add (each.name);
    }
    return calls::Refusal { "'" + name + "' is not a control of this product; its controls are: "
                            + (names.isEmpty() ? juce::String ("none") : names.joinIntoString (", ")) };
}

ProductScreen::Reading ProductScreen::read (const Control& control) const
{
    const auto& knob = processor.knob (control.knob);
    const auto normalised = juce::jlimit (0.0f, 1.0f, knob.get());
    return { static_cast<double> (normalised),
             juce::jlimit (calls::limits::result_getControl_value_min, calls::limits::result_getControl_value_max,
                           static_cast<double> (control.range.fromNormalised (normalised))),
             fitting (knob.getText (normalised, 0), calls::limits::result_getControl_text) };
}

calls::Outcome<calls::NoteOnReply> ProductScreen::call_noteOn (const calls::NoteOnArgs& args)
{
    notes.noteOn (args.v_note, static_cast<float> (args.v_velocity), clock());
    return calls::NoteOnReply {};
}

calls::Outcome<calls::NoteOffReply> ProductScreen::call_noteOff (const calls::NoteOffArgs& args)
{
    notes.noteOff (args.v_note, clock());
    return calls::NoteOffReply {};
}

calls::Outcome<calls::NoteHeartbeatReply> ProductScreen::call_noteHeartbeat (const calls::NoteHeartbeatArgs&)
{
    notes.heartbeat (clock());
    return calls::NoteHeartbeatReply {};
}

calls::Outcome<calls::GetStateReply> ProductScreen::call_getState (const calls::GetStateArgs&)
{
    const auto error = processor.errorText();
    const auto* kind = processor.standsAlone() ? appKind
                     : processor.kind() == PatchPlayerProcessor::Kind::instrument ? instrumentKind : effectKind;
    return calls::GetStateReply { fitting (processor.getName(), calls::limits::result_getState_title),
                                  kind,
                                  error.isEmpty(),
                                  fitting (error, calls::limits::result_getState_error) };
}

calls::Outcome<calls::GetControlReply> ProductScreen::call_getControl (const calls::GetControlArgs& args)
{
    const auto found = control (args.v_name);
    if (const auto* refused = std::get_if<calls::Refusal> (&found))
        return *refused;
    const auto reading = read (std::get<Control> (found));
    return calls::GetControlReply { reading.normalised, reading.value, reading.text };
}

calls::Outcome<calls::SetControlReply> ProductScreen::call_setControl (const calls::SetControlArgs& args)
{
    const auto found = control (args.v_name);
    if (const auto* refused = std::get_if<calls::Refusal> (&found))
        return *refused;
    const auto& target = std::get<Control> (found);
    // One whole gesture for each value, as a host expects of a control moved from an editor.
    auto& knob = processor.knob (target.knob);
    knob.beginChangeGesture();
    knob.setValueNotifyingHost (static_cast<float> (args.v_normalised));
    knob.endChangeGesture();
    const auto reading = read (target);
    return calls::SetControlReply { reading.normalised, reading.value, reading.text };
}
} // namespace patch_player
