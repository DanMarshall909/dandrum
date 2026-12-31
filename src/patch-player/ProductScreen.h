#pragma once

#include <functional>
#include <map>
#include <optional>
#include <vector>

#include "PatchPlayerProcessor.h"
#include "ScreenCalls.h"
#include "ScreenNotes.h"

namespace patch_player
{
/// Answers the calls Dandrum gives every product's screen (`src/juce-web/screen-bindings.json`) for one page
/// shown by one processor: notes, the note lease, the product's state and its controls. A control is a control
/// input of the patch that a knob drives, named for its port; setting one moves the knob as a host's own editor
/// would, so the host hears of it and can record it. Everything here runs on the message thread.
class ProductScreen final : public dandrum::screen_calls::Handler
{
public:
    /// Milliseconds from any fixed start.
    using Clock = std::function<double()>;
    /// Sends an event to the page: a web view's `emitEventIfBrowserIsVisible`.
    using Emit = std::function<void (const char* event, const juce::var& payload)>;

    explicit ProductScreen (PatchPlayerProcessor& processorToPlay, Clock clockToRead = juce::Time::getMillisecondCounterHiRes);

    /// What the host's UI timer does for the page: ends its notes if it has gone quiet for a lease, and tells
    /// it of each control whose value it does not have yet. A page that is not showing receives no events, so
    /// it is told nothing and hears of each control when it next shows.
    void tick (const Emit& emit, bool pageIsShowing = true);
    /// Ends every note the page holds, as when its window closes.
    void releaseNotes() { notes.releaseAll(); }

    static constexpr const char* instrumentKind = "instrument";
    static constexpr const char* effectKind = "effect";
    static constexpr const char* appKind = "app";

    dandrum::screen_calls::Outcome<dandrum::screen_calls::NoteOnReply> call_noteOn (const dandrum::screen_calls::NoteOnArgs& args) override;
    dandrum::screen_calls::Outcome<dandrum::screen_calls::NoteOffReply> call_noteOff (const dandrum::screen_calls::NoteOffArgs& args) override;
    dandrum::screen_calls::Outcome<dandrum::screen_calls::NoteHeartbeatReply> call_noteHeartbeat (const dandrum::screen_calls::NoteHeartbeatArgs& args) override;
    dandrum::screen_calls::Outcome<dandrum::screen_calls::GetStateReply> call_getState (const dandrum::screen_calls::GetStateArgs& args) override;
    dandrum::screen_calls::Outcome<dandrum::screen_calls::GetControlReply> call_getControl (const dandrum::screen_calls::GetControlArgs& args) override;
    dandrum::screen_calls::Outcome<dandrum::screen_calls::SetControlReply> call_setControl (const dandrum::screen_calls::SetControlArgs& args) override;

private:
    struct Control
    {
        juce::String name;
        ControlRange range;
        int knob;
    };
    struct Reading
    {
        double normalised;
        double value;
        juce::String text;
    };

    const std::vector<Control>& controls();
    /// The control of that name, or the refusal that lists the controls there are.
    std::variant<Control, dandrum::screen_calls::Refusal> control (const juce::String& name);
    Reading read (const Control& control) const;

    PatchPlayerProcessor& processor;
    const Clock clock;
    dandrum::web::NoteLease notes;
    std::vector<Control> known;
    std::optional<std::uint32_t> knownVersion;
    std::map<juce::String, float> told; // the value of each control as the page last heard it
};
} // namespace patch_player
