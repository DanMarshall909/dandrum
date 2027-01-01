#include "GrooveboxView.h"

#include <array>
#include <vector>

#include "DesignTokens.h"
#include "NativeUiFonts.h"
#include "PluginWindow.h"

namespace groovebox
{
namespace
{
namespace tokens = dandrum::ui::tokens;

constexpr int refreshHz = 30;
constexpr int margin = 14;
constexpr int gap = 6;
constexpr int groupGap = 10;
constexpr int stepsPerGroup = 4;
constexpr int headerHeight = 34;
constexpr int transportHeight = 38;
constexpr int trackHeight = 48;
constexpr int chainHeight = 32;
constexpr int knobHeight = 112;
constexpr int patternHeight = 28;
constexpr int songHeight = 28;
constexpr int stepHeight = 84;
constexpr int editHeight = 30;
constexpr int captionWidth = 70;
constexpr int meterHeight = 4;
constexpr int controllerCount = 128;
constexpr int menuColumnItems = 32;
constexpr int parametersPerMenu = 40;
constexpr int menuParameterName = 48;
constexpr int lowestShownKey = 36;
constexpr int channelMenuFirst = 1;
constexpr float meterFall = 0.85f;
constexpr double wholeStep = 1.0;

juce::Colour colour (std::uint32_t token) { return juce::Colour (token); }
const auto background = colour (tokens::dd_ink_1);
const auto surface = colour (tokens::dd_ink_3);
const auto raised = colour (tokens::dd_ink_5);
const auto line = colour (tokens::dd_line_3);
const auto brightText = colour (tokens::dd_paper_1);
const auto quietText = colour (tokens::dd_paper_3);
const auto accent = colour (tokens::dd_vermilion);
const auto playColour = colour (tokens::dd_ok);
const auto recordColour = colour (tokens::dd_error);
const auto lockColour = colour (tokens::dd_mod_a);
const auto queuedColour = colour (tokens::dd_warn);

/// Middle C, note 60, is C4.
juce::String noteName (int key) { return juce::MidiMessage::getMidiNoteName (key, true, true, 4); }

class Look final : public juce::LookAndFeel_V4
{
public:
    Look()
    {
        setColour (juce::ResizableWindow::backgroundColourId, background);
        setColour (juce::Label::textColourId, brightText);
        setColour (juce::PopupMenu::backgroundColourId, surface);
        setColour (juce::PopupMenu::textColourId, brightText);
        setColour (juce::PopupMenu::highlightedBackgroundColourId, accent);
        setColour (juce::PopupMenu::highlightedTextColourId, background);
        setColour (juce::ComboBox::backgroundColourId, surface);
        setColour (juce::ComboBox::outlineColourId, line);
        setColour (juce::ComboBox::textColourId, brightText);
        setColour (juce::ComboBox::arrowColourId, quietText);
        setColour (juce::Slider::backgroundColourId, surface);
        setColour (juce::Slider::trackColourId, line);
        setColour (juce::Slider::textBoxTextColourId, brightText);
        setColour (juce::Slider::textBoxOutlineColourId, juce::Colours::transparentBlack);
    }

    juce::Font getPopupMenuFont() override { return dandrum::ui::nativeFont (false, 15.0f); }
    juce::Font getComboBoxFont (juce::ComboBox&) override { return dandrum::ui::nativeFont (false, 14.0f); }
    juce::Font getLabelFont (juce::Label& label) override
    {
        return dandrum::ui::nativeFont (false, label.getFont().getHeight());
    }
};

/// A button like those on the hardware: a cap, a light and a label.
class Pad : public juce::Button
{
public:
    explicit Pad (const juce::String& label, juce::Colour lightColour = accent) : Button (label), light (lightColour)
    {
        setWantsKeyboardFocus (false);
        setMouseClickGrabsKeyboardFocus (false);
    }

    std::function<void()> onSecondary;

    /// A blinking light shows something that is waiting.
    void show (bool isLit, juce::Colour lightColour, bool shouldBlink = false)
    {
        const auto lit = isLit && (! shouldBlink || (juce::Time::getMillisecondCounter() / 200) % 2 == 0);
        if (lit != isLightOn || light != lightColour)
        {
            isLightOn = lit;
            light = lightColour;
            repaint();
        }
        setToggleState (isLit, juce::dontSendNotification);
    }
    void show (bool isLit) { show (isLit, light); }

    using Button::clicked;
    void clicked (const juce::ModifierKeys& modifiers) override
    {
        if (onSecondary != nullptr && (modifiers.isPopupMenu() || modifiers.isShiftDown()))
            onSecondary();
        else if (onPrimary != nullptr)
            onPrimary();
    }
    std::function<void()> onPrimary;

protected:
    void paintCap (juce::Graphics& g, juce::Rectangle<float> area, bool isOver, bool isDown) const
    {
        g.setColour (isDown ? line : isOver ? raised : surface);
        g.fillRoundedRectangle (area, tokens::radius_2);
        g.setColour (isLightOn ? light : line);
        g.drawRoundedRectangle (area.reduced (0.5f), tokens::radius_2, isLightOn ? 2.0f : 1.0f);
    }

    void paintButton (juce::Graphics& g, bool isOver, bool isDown) override
    {
        const auto area = getLocalBounds().toFloat();
        paintCap (g, area, isOver, isDown);
        g.setColour (! isEnabled() ? line : isLightOn ? light : brightText);
        g.setFont (dandrum::ui::nativeFont (false, 15.0f));
        g.drawFittedText (getButtonText(), getLocalBounds().reduced (gap, 2), juce::Justification::centred, 1);
    }

    juce::Colour light;
    bool isLightOn = false;
};

/// One of the sixteen step buttons.
class StepPad final : public Pad
{
public:
    using Pad::Pad;

    struct State
    {
        int number = 0;
        StepView step {};
        bool isUsed = true, isPlaying = false, isEditing = false;
    };

    void set (const State& next)
    {
        const auto isSame = std::memcmp (&next.step, &state.step, sizeof (StepView)) == 0
                            && next.number == state.number && next.isUsed == state.isUsed
                            && next.isPlaying == state.isPlaying && next.isEditing == state.isEditing;
        if (isSame)
            return;
        state = next;
        setToggleState (state.step.notes > 0, juce::dontSendNotification);
        const auto contents = state.step.notes > 0 ? noteName (state.step.key) : juce::String ("empty");
        setTitle ("Step " + juce::String (state.number) + ", " + contents);
        repaint();
    }

private:
    void paintButton (juce::Graphics& g, bool isOver, bool isDown) override
    {
        const auto area = getLocalBounds().toFloat();
        const auto hasNotes = state.step.notes > 0;
        const auto dim = state.isUsed ? 1.0f : 0.3f;
        g.setColour ((isDown ? line : isOver ? raised : surface).withMultipliedAlpha (dim));
        g.fillRoundedRectangle (area, tokens::radius_2);
        if (hasNotes)
        {
            // Louder notes are brighter.
            const auto level = static_cast<float> (state.step.velocity) / static_cast<float> (midiMaximum);
            g.setColour (accent.withAlpha ((0.35f + 0.65f * level) * dim));
            g.fillRoundedRectangle (area.reduced (4.0f), tokens::radius_1);
        }
        const auto edge = state.isPlaying ? playColour : state.isEditing ? brightText : line;
        g.setColour (edge.withMultipliedAlpha (dim));
        g.drawRoundedRectangle (area.reduced (1.0f), tokens::radius_2, state.isPlaying || state.isEditing ? 3.0f : 1.0f);

        auto labels = getLocalBounds().reduced (8, 7);
        g.setColour ((hasNotes ? background : quietText).withMultipliedAlpha (dim));
        g.setFont (dandrum::ui::nativeFont (true, 11.0f));
        g.drawText (juce::String (state.number), labels, juce::Justification::topLeft);
        if (hasNotes)
        {
            g.setFont (dandrum::ui::nativeFont (false, 16.0f));
            const auto more = state.step.notes > 1 ? "+" + juce::String (state.step.notes - 1) : juce::String();
            g.drawText (noteName (state.step.key) + more, labels, juce::Justification::centred);
        }
        if (state.step.knobs != 0)
        {
            const auto dot = juce::Rectangle<float> (9.0f, 9.0f).withCentre (
                { area.getRight() - 13.0f, area.getY() + 13.0f });
            g.setColour (background);
            g.fillEllipse (dot.expanded (2.0f));
            g.setColour (lockColour.withMultipliedAlpha (dim));
            g.fillEllipse (dot);
        }
    }

    State state;
};

/// Shows a track's sound as a bar along the bottom of its button.
class TrackPad final : public Pad
{
public:
    using Pad::Pad;

    void setTrack (float newLevel, bool shouldBeMuted)
    {
        const auto shown = juce::jmax (newLevel, level * meterFall);
        if (shouldBeMuted == isMuted && std::abs (shown - level) < 0.005f)
            return;
        level = shown;
        isMuted = shouldBeMuted;
        repaint();
    }

private:
    void paintButton (juce::Graphics& g, bool isOver, bool isDown) override
    {
        Pad::paintButton (g, isOver, isDown);
        auto bar = getLocalBounds().reduced (8, 6).removeFromBottom (meterHeight).toFloat();
        g.setColour (raised);
        g.fillRect (bar);
        g.setColour (level > 1.0f ? recordColour : playColour);
        g.fillRect (bar.withWidth (bar.getWidth() * juce::jmin (1.0f, std::sqrt (level))));
        if (isMuted)
        {
            g.fillAll (background.withAlpha (0.6f));
            g.setColour (recordColour);
            g.setFont (dandrum::ui::nativeFont (false, 12.0f));
            g.drawText ("MUTED", getLocalBounds().reduced (8, 4), juce::Justification::topRight);
        }
    }

    float level = 0.0f;
    bool isMuted = false;
};

class Knob final : public juce::Slider
{
public:
    Knob()
    {
        setSliderStyle (juce::Slider::RotaryHorizontalVerticalDrag);
        setTextBoxStyle (juce::Slider::NoTextBox, true, 0, 0);
        setRange (0.0, midiMaximum, 1.0);
        setWantsKeyboardFocus (false);
        setMouseClickGrabsKeyboardFocus (false);
    }

    std::function<void()> onMenu;

    void set (int value, const juce::String& newLabel, bool newIsStored, bool newIsLearning)
    {
        const auto wasKnown = isKnown;
        isKnown = value != none;
        if (isKnown && ! isMouseButtonDown())
            setValue (value, juce::dontSendNotification);
        if (label != newLabel || isStored != newIsStored || isLearning != newIsLearning || wasKnown != isKnown)
        {
            label = newLabel;
            isStored = newIsStored;
            isLearning = newIsLearning;
            setTitle (label);
            repaint();
        }
    }

    void mouseDown (const juce::MouseEvent& event) override
    {
        if (event.mods.isPopupMenu())
            onMenu();
        else
            Slider::mouseDown (event);
    }
    void mouseDrag (const juce::MouseEvent& event) override
    {
        if (! event.mods.isPopupMenu())
            Slider::mouseDrag (event);
    }

    void paint (juce::Graphics& g) override
    {
        constexpr auto first = juce::MathConstants<float>::pi * 1.2f, last = juce::MathConstants<float>::pi * 2.8f;
        auto area = getLocalBounds();
        g.setFont (dandrum::ui::nativeFont (false, 14.0f));
        g.setColour (isLearning ? queuedColour : brightText);
        g.drawFittedText (isLearning ? "Move a controller" : label, area.removeFromBottom (18),
                          juce::Justification::centred, 1);
        const auto size = static_cast<float> (juce::jmin (area.getWidth(), area.getHeight())) - 10.0f;
        const auto dial = juce::Rectangle<float> (size, size).withCentre (area.toFloat().getCentre());
        const auto centre = dial.getCentre();
        const auto angle = first + (last - first) * static_cast<float> (getValue() / midiMaximum);
        const auto arc = [&] (float end, juce::Colour arcColour)
        {
            juce::Path path;
            path.addCentredArc (centre.x, centre.y, size / 2, size / 2, 0.0f, first, end, true);
            g.setColour (arcColour);
            g.strokePath (path, juce::PathStrokeType (4.0f));
        };
        arc (last, line);
        const auto valueColour = isStored ? lockColour : accent;
        if (isKnown)
            arc (angle, valueColour);
        g.setColour (isMouseOverOrDragging() ? raised.brighter (0.1f) : raised);
        g.fillEllipse (dial.reduced (7.0f));
        g.setColour (isKnown ? valueColour : quietText);
        g.drawLine ({ centre.getPointOnCircumference (size * 0.20f, angle),
                      centre.getPointOnCircumference (size * 0.36f, angle) }, 3.0f);
        g.setFont (dandrum::ui::nativeFont (true, 12.0f));
        g.setColour (brightText);
        g.drawText (isKnown ? juce::String (juce::roundToInt (getValue())) : juce::String ("-"),
                    dial.toNearestInt(), juce::Justification::centred);
    }

private:
    juce::String label;
    bool isKnown = false, isStored = false, isLearning = false;
};

/// A small labelled slider, for values that are set less often.
class Field final : public juce::Component
{
public:
    Field (const juce::String& name, double low, double high, double interval, const juce::String& unit)
    {
        caption.setText (name, juce::dontSendNotification);
        caption.setFont (juce::FontOptions (13.0f));
        caption.setColour (juce::Label::textColourId, quietText);
        slider.setSliderStyle (juce::Slider::LinearBar);
        slider.setRange (low, high, interval);
        slider.setTextValueSuffix (unit);
        slider.setTitle (name);
        slider.setMouseClickGrabsKeyboardFocus (false);
        slider.setWantsKeyboardFocus (false);
        addAndMakeVisible (caption);
        addAndMakeVisible (slider);
    }

    void set (double value)
    {
        if (! slider.isMouseButtonDown (true) && ! slider.hasKeyboardFocus (true))
            slider.setValue (value, juce::dontSendNotification);
    }

    void resized() override
    {
        auto area = getLocalBounds();
        caption.setBounds (area.removeFromLeft (juce::jmin (62, area.getWidth() / 2)));
        slider.setBounds (area.reduced (0, 3));
    }

    juce::Slider slider;

private:
    juce::Label caption;
};

/// Puts components side by side, all as wide, with wider gaps between groups.
template <typename Items>
void layOut (Items& items, juce::Rectangle<int> area, int groupSize)
{
    const auto count = static_cast<int> (items.size());
    const auto groupGaps = (count - 1) / groupSize * groupGap;
    const auto width = static_cast<float> (area.getWidth() - groupGaps - (count - 1) * gap) / static_cast<float> (count);
    for (int index = 0; index < count; ++index)
    {
        const auto left = static_cast<float> (area.getX() + index / groupSize * groupGap + index * gap)
                          + static_cast<float> (index) * width;
        items[static_cast<std::size_t> (index)]->setBounds (juce::Rectangle<float> (left, static_cast<float> (area.getY()), width,
                                                                        static_cast<float> (area.getHeight()))
                                                 .toNearestInt());
    }
}
} // namespace

class GrooveboxView::Panel
{
public:
    Panel (GrooveboxView& viewToFill, GrooveboxEngine& engineToUse, PluginLibrary& libraryToUse,
           juce::MidiKeyboardState& keys, GrooveboxActions actionsToUse)
        : view (viewToFill),
          engine (engineToUse),
          library (libraryToUse),
          actions (std::move (actionsToUse)),
          keyboard (keys, juce::MidiKeyboardComponent::horizontalKeyboard)
    {
        view.setLookAndFeel (&look);
        addHeader();
        addTransport();
        addTracks();
        addKnobs();
        addSteps();
        keyboard.setKeyPressBaseOctave (4);
        keyboard.setOctaveForMiddleC (4);
        keyboard.setColour (juce::MidiKeyboardComponent::keyDownOverlayColourId, accent);
        view.addAndMakeVisible (keyboard);
    }

    ~Panel() { view.setLookAndFeel (nullptr); }

    void refresh();
    void paint (juce::Graphics& g) const;
    void layOutAll();
    bool keyPressed (const juce::KeyPress& key);
    void keepKeyFocus();

    juce::String message;
    std::vector<std::unique_ptr<PluginWindow>> windows;

private:
    using Pads = std::vector<std::unique_ptr<Pad>>;

    void addHeader();
    void addTransport();
    void addTracks();
    void addKnobs();
    void addSteps();
    void add (Pad& pad, const juce::String& id, const juce::String& tip, std::function<void()> action);
    void send (Op op, int index = 0, double value = 0.0)
    {
        message.clear();
        engine.command (op, index, value);
        refresh();
    }

    void rebuildChain();
    void showFileMenu();
    void showAddMenu();
    void showSlotMenu (std::size_t index);
    void showKnobMenu (int knob);
    void showClearMenu();
    void choosePluginFile();
    void addPlugin (const juce::PluginDescription& description);
    void openEditor (std::size_t index);
    void closeRemovedPlugins();
    juce::String hint() const;
    juce::String arrangementText() const;
    int stepAt (int button) const { return page * stepsPerPage + button; }

    Look look;
    GrooveboxView& view;
    GrooveboxEngine& engine;
    PluginLibrary& library;
    const GrooveboxActions actions;
    View now {};
    int page = 0, shownTrack = none, shownPattern = none, followedStep = none;
    PluginChain::Slots shownSlots;
    std::vector<bool> shownBypass;

    juce::Label title, project;
    Pad file { "File" }, plugins { "Scan plugins" }, devices { "Audio & MIDI" }, pads { "Pads" };
    Field tempo { "Tempo", minimumTempo, maximumTempo, 0.1, " BPM" };
    Field swing { "Swing", minimumSwing, maximumSwing, 1.0, "%" };
    Pad play { "PLAY", playColour }, stop { "STOP" }, record { "REC", recordColour };
    Pad click { "CLICK" }, quantise { "QUANTISE" }, undo { "UNDO" }, rest { "REST" }, clear { "CLEAR" };
    Pad song { "FOLLOW", playColour }, addSection { "+ ADD" };
    juce::Label arrangement;
    std::vector<std::unique_ptr<TrackPad>> tracks;
    Pads mutes, patterns, pages, slotPads;
    Pad addSlot { "+ Plugin" };
    juce::ComboBox channel;
    Field volume { "Volume", 0.0, 1.0, 0.01, {} };
    std::vector<std::unique_ptr<Knob>> knobs;
    std::vector<std::unique_ptr<StepPad>> steps;
    Field length { "Steps", 1.0, maxSteps, 1.0, {} };
    Field velocity { "Velocity", 1.0, midiMaximum, 1.0, {} };
    Field noteLength { "Length", 0.25, maxSteps, 0.25, " steps" };
    juce::Label status;
    juce::MidiKeyboardComponent keyboard;
    std::unique_ptr<juce::FileChooser> chooser;
    juce::TooltipWindow tooltips { &view };
};

void GrooveboxView::Panel::add (Pad& pad, const juce::String& id, const juce::String& tip,
                                std::function<void()> action)
{
    pad.setComponentID (id);
    pad.setTooltip (tip);
    pad.onPrimary = std::move (action);
    view.addAndMakeVisible (pad);
}

void GrooveboxView::Panel::addHeader()
{
    title.setText ("DANDRUM GROOVEBOX", juce::dontSendNotification);
    title.setFont (juce::FontOptions (22.0f));
    title.setColour (juce::Label::textColourId, accent);
    project.setFont (juce::FontOptions (16.0f));
    project.setColour (juce::Label::textColourId, quietText);
    status.setFont (juce::FontOptions (15.0f));
    for (auto* label : { &title, &project, &status })
    {
        label->setMinimumHorizontalScale (0.7f);
        view.addAndMakeVisible (label);
    }
    add (file, "file", "New, open and save", [this] { showFileMenu(); });
    add (plugins, "plugins", "Find the CLAP and VST3 plugins on this computer", [this] { actions.scanPlugins(); });
    add (devices, "devices", "Choose the sound card and the MIDI inputs and output", [this] { actions.showDevices(); });
    if (actions.showPads != nullptr)
        add (pads, padsId, "Play the selected track's drums on 16 pads", [this] { actions.showPads(); });
    tempo.slider.onValueChange = [this] { send (Op::setTempo, 0, tempo.slider.getValue()); };
    swing.slider.onValueChange = [this] { send (Op::setSwing, 0, swing.slider.getValue()); };
    for (auto* field : { &tempo, &swing, &volume, &length, &velocity, &noteLength })
        view.addAndMakeVisible (field);
}

void GrooveboxView::Panel::addTransport()
{
    add (play, playId, "Play from the start (space)", [this] { send (Op::play); });
    add (stop, stopId, "Stop (space)", [this] { send (Op::stop); });
    add (record, recordId, "While playing: record keys and knobs over the loop. While stopped: one step at a time (R)",
         [this] { send (Op::toggleRecord); });
    add (click, "click", "Metronome", [this] { send (Op::setClick, 0, now.click ? 0.0 : 1.0); });
    add (quantise, "quantise", "Move recorded notes to the nearest step",
         [this] { send (Op::setQuantise, 0, now.quantise ? 0.0 : 1.0); });
    add (undo, undoId, "Undo the last recording or change to this pattern. Again to redo",
         [this] { send (Op::undo); });
    add (rest, "rest", "Leave this step empty and move on (return)", [this] { send (Op::rest); });
    add (clear, "clear", "Clear the track, the pattern, a knob or the song", [this] { showClearMenu(); });
    add (song, songId, "Play goes through the song from its first section and stops at its end. Choose a pattern to take over",
         [this] { send (Op::followArrangement, 0, now.isFollowing ? 0.0 : 1.0); });
    add (addSection, addSectionId, "Add this pattern to the end of the song. Again to play it once more",
         [this] { send (Op::addSection); });
    arrangement.setComponentID (arrangementId);
    arrangement.setFont (juce::FontOptions (15.0f));
    arrangement.setMinimumHorizontalScale (0.5f);
    view.addAndMakeVisible (arrangement);
}

void GrooveboxView::Panel::addTracks()
{
    for (int index = 0; index < trackCount; ++index)
    {
        tracks.push_back (std::make_unique<TrackPad> ("Track " + juce::String (index + 1)));
        add (*tracks.back(), trackId (index), "Select this track: its steps, knobs and plugins",
             [this, index] { send (Op::selectTrack, index); });
        mutes.push_back (std::make_unique<Pad> ("M", recordColour));
        add (*mutes.back(), "mute" + juce::String (index), "Mute", [this, index] { send (Op::toggleMute, index); });
    }
    add (addSlot, "add-plugin", "Add an instrument or effect to this track", [this] { showAddMenu(); });
    for (int index = 0; index < channelCount; ++index)
        channel.addItem ("MIDI channel " + juce::String (index + 1), index + channelMenuFirst);
    channel.setTooltip ("The channel this track sends to MIDI devices");
    channel.setMouseClickGrabsKeyboardFocus (false);
    channel.setWantsKeyboardFocus (false);
    channel.onChange = [this] { send (Op::setChannel, now.track, channel.getSelectedId() - channelMenuFirst); };
    volume.slider.onValueChange = [this] { send (Op::setVolume, now.track, volume.slider.getValue()); };
    view.addAndMakeVisible (channel);
    for (int index = 0; index < patternCount; ++index)
    {
        patterns.push_back (std::make_unique<Pad> (juce::String (index + 1)));
        add (*patterns.back(), patternId (index), "Pattern. While playing, it starts when this one ends",
             [this, index] { send (Op::selectPattern, index); });
    }
}

void GrooveboxView::Panel::addKnobs()
{
    for (int index = 0; index < knobCount; ++index)
    {
        auto knob = std::make_unique<Knob>();
        knob->setComponentID (knobId (index));
        knob->setTooltip ("Right-click to learn a controller or assign a plugin parameter");
        knob->onValueChange = [this, index, slider = knob.get()] { send (Op::turnKnob, index, slider->getValue()); };
        knob->onMenu = [this, index] { showKnobMenu (index); };
        view.addAndMakeVisible (*knob);
        knobs.push_back (std::move (knob));
    }
}

void GrooveboxView::Panel::addSteps()
{
    for (int index = 0; index < stepsPerPage; ++index)
    {
        steps.push_back (std::make_unique<StepPad> ("Step"));
        add (*steps.back(), stepId (index), "Click to turn on or off. Right-click to edit this step alone",
             [this, index] { send (Op::toggleStep, stepAt (index)); });
        steps.back()->onSecondary = [this, index]
        { send (Op::editStep, now.editing == stepAt (index) ? none : stepAt (index)); };
    }
    for (int index = 0; index < pageCount; ++index)
    {
        const auto first = index * stepsPerPage + 1;
        pages.push_back (std::make_unique<Pad> (juce::String (first) + "-" + juce::String (first + stepsPerPage - 1)));
        add (*pages.back(), pageId (index), "Show these steps",
             [this, index]
             {
                 page = index;
                 refresh();
             });
    }
    length.slider.onValueChange = [this] { send (Op::setLength, juce::roundToInt (length.slider.getValue())); };
    velocity.slider.onValueChange = [this] { send (Op::setStepVelocity, 0, velocity.slider.getValue()); };
    noteLength.slider.onValueChange = [this]
    { send (Op::setStepTicks, 0, noteLength.slider.getValue() * ticksPerStep); };
}

// ---- Showing the engine ----

void GrooveboxView::Panel::refresh()
{
    now = engine.view();
    if (now.track != shownTrack || now.pattern != shownPattern)
    {
        // The other pattern may be shorter.
        page = juce::jmin (page, (now.lengths[now.track] - 1) / stepsPerPage);
        shownTrack = now.track;
        shownPattern = now.pattern;
    }
    if (now.editing != followedStep && now.editing != none)
        page = now.editing / stepsPerPage;
    followedStep = now.editing;

    const auto& path = engine.projectFile();
    project.setText (path == juce::File() ? juce::String ("New project") : path.getFileNameWithoutExtension(),
                     juce::dontSendNotification);
    tempo.set (now.tempo);
    swing.set (now.swing);
    play.show (now.isPlaying);
    record.show (now.isRecording);
    click.show (now.click);
    quantise.show (now.quantise);
    song.show (now.isFollowing);
    arrangement.setText (arrangementText(), juce::dontSendNotification);
    arrangement.setColour (juce::Label::textColourId, now.section != none ? queuedColour : quietText);
    undo.setEnabled (now.canUndo);
    const auto isStepRecording = now.isRecording && ! now.isPlaying;
    rest.setEnabled (now.editing != none);

    for (int index = 0; index < trackCount; ++index)
    {
        const auto at = static_cast<std::size_t> (index);
        const auto& slots = engine.chain (index).slots();
        const auto name = slots.empty() ? juce::String ("MIDI ") + juce::String (now.channels[index] + 1)
                                        : slots.front()->entry.name;
        tracks[at]->setButtonText (juce::String (index + 1) + "  " + name);
        tracks[at]->show (now.track == index);
        tracks[at]->setTrack (engine.takeLevel (index), now.muted[index]);
        mutes[at]->show (now.muted[index]);
    }
    for (int index = 0; index < patternCount; ++index)
    {
        const auto isUsed = (now.usedPatterns >> index & 1u) != 0;
        auto& pad = *patterns[static_cast<std::size_t> (index)];
        if (index == now.queued)
            pad.show (true, queuedColour, true);
        else if (index == now.pattern)
            pad.show (true, accent);
        else
            pad.show (isUsed, quietText);
    }
    for (int index = 0; index < pageCount; ++index)
    {
        auto& pad = *pages[static_cast<std::size_t> (index)];
        const auto step = now.playingStep[now.track];
        const auto isPlayingHere = step != none && step / stepsPerPage == index;
        pad.show (index == page || isPlayingHere, isPlayingHere ? playColour : accent);
        pad.setEnabled (index * stepsPerPage < now.lengths[now.track]);
    }
    for (int index = 0; index < stepsPerPage; ++index)
    {
        const auto step = stepAt (index);
        steps[static_cast<std::size_t> (index)]->set ({ step + 1, now.steps[step], step < now.lengths[now.track],
                                                        step == now.playingStep[now.track], step == now.editing });
    }
    const auto shownStep = now.editing != none ? now.editing : now.playingStep[now.track];
    for (int index = 0; index < knobCount; ++index)
    {
        const auto parameter = engine.chain (now.track).assignmentText (index);
        const auto isStored = shownStep != none && (now.steps[shownStep].knobs >> index & 1) != 0;
        knobs[static_cast<std::size_t> (index)]->set (
            now.knobValues[index], parameter.isNotEmpty() ? parameter : "CC " + juce::String (now.controllers[index]),
            isStored, now.learning == index);
    }
    channel.setSelectedId (now.channels[now.track] + channelMenuFirst, juce::dontSendNotification);
    volume.set (now.volumes[now.track]);
    length.set (now.lengths[now.track]);
    const auto canEditNote = now.editing != none && now.steps[now.editing].notes > 0;
    velocity.setVisible (canEditNote);
    noteLength.setVisible (canEditNote);
    if (canEditNote)
    {
        velocity.set (now.steps[now.editing].velocity);
        noteLength.set (now.steps[now.editing].ticks / static_cast<double> (ticksPerStep) * wholeStep);
    }
    status.setText (message.isNotEmpty() ? message : hint(), juce::dontSendNotification);
    status.setColour (juce::Label::textColourId, message.isNotEmpty() || isStepRecording ? queuedColour : quietText);
    closeRemovedPlugins();
    rebuildChain();
}

/// Each section is its pattern's number, with its plays when more than one. The playing one is in brackets.
juce::String GrooveboxView::Panel::arrangementText() const
{
    if (now.sectionCount == 0)
        return "Select a pattern and press + ADD to start a song.";
    juce::StringArray sections;
    for (int index = 0; index < now.sectionCount; ++index)
    {
        const auto& section = now.sections[index];
        const auto text = juce::String (section.pattern + 1) + (section.repeats > 1 ? " x" + juce::String (section.repeats) : "");
        sections.add (index == now.section ? "[" + text + "]" : text);
    }
    return sections.joinIntoString ("   ");
}

juce::String GrooveboxView::Panel::hint() const
{
    if (now.learning != none)
        return "Move a knob on your controller.";
    if (now.isRecording && ! now.isPlaying)
        return "Step " + juce::String (now.editing + 1) + ": play a note or chord, or press REST.";
    if (now.isRecording)
        return "Recording. Play keys and turn knobs.";
    if (now.editing != none)
        return "Editing step " + juce::String (now.editing + 1) + ": turn knobs or play its notes. Esc to finish.";
    return "Click a step to turn it on. Right-click to edit that step alone.";
}

void GrooveboxView::Panel::rebuildChain()
{
    const auto& slots = engine.chain (now.track).slots();
    std::vector<bool> bypass;
    for (const auto& slot : slots)
        bypass.push_back (slot->isBypassed.load());
    if (slots == shownSlots && bypass == shownBypass && slotPads.size() == slots.size())
        return;
    shownSlots = slots;
    shownBypass = bypass;
    slotPads.clear();
    for (std::size_t index = 0; index < slots.size(); ++index)
    {
        const auto& slot = *slots[index];
        const auto isMissing = slot.instance == nullptr;
        const auto suffix = isMissing ? " (missing)" : bypass[index] ? " (off)" : "";
        slotPads.push_back (std::make_unique<Pad> (slot.entry.name + suffix, isMissing ? recordColour : lockColour));
        add (*slotPads.back(), "plugin" + juce::String (index),
             isMissing ? slot.entry.name + ": " + slot.error
                       : juce::String ("Click to open. Right-click to bypass, move or remove"),
             [this, index] { openEditor (index); });
        slotPads.back()->onSecondary = [this, index] { showSlotMenu (index); };
        slotPads.back()->show (isMissing || ! bypass[index]);
    }
    layOutAll();
}

void GrooveboxView::Panel::paint (juce::Graphics& g) const
{
    g.fillAll (background);
    g.setColour (quietText);
    g.setFont (dandrum::ui::nativeFont (false, 13.0f));
    const auto caption = [&] (const juce::String& name, const juce::Component& beside)
    { g.drawText (name, margin, beside.getY(), captionWidth, beside.getHeight(), juce::Justification::centredLeft); };
    caption ("TRACKS", *tracks.front());
    caption ("PLUGINS", addSlot);
    caption ("KNOBS", *knobs.front());
    caption ("PATTERN", *patterns.front());
    caption ("SONG", song);
    caption ("STEPS", *steps.front());
}

void GrooveboxView::Panel::layOutAll()
{
    auto area = view.getLocalBounds().reduced (margin);
    const auto row = [&area] (int height)
    {
        const auto result = area.removeFromTop (height);
        area.removeFromTop (gap + 2);
        return result;
    };
    const auto left = [] (juce::Rectangle<int>& from, int width, juce::Component& component)
    {
        component.setBounds (from.removeFromLeft (width));
        from.removeFromLeft (gap);
    };
    const auto right = [] (juce::Rectangle<int>& from, int width, juce::Component& component)
    {
        component.setBounds (from.removeFromRight (width));
        from.removeFromRight (gap);
    };

    auto header = row (headerHeight);
    left (header, 210, title);
    right (header, 110, devices);
    right (header, 110, plugins);
    right (header, 60, file);
    if (actions.showPads != nullptr)
        right (header, 60, pads);
    project.setBounds (header);

    auto transport = row (transportHeight);
    for (auto* pad : { &record, &play, &stop })
        left (transport, 74, *pad);
    transport.removeFromLeft (groupGap);
    for (auto* pad : { &click, &quantise, &undo, &rest, &clear })
        left (transport, pad == &quantise ? 86 : 62, *pad);
    transport.removeFromLeft (groupGap);
    left (transport, transport.getWidth() / 2, tempo);
    swing.setBounds (transport);

    const auto labelled = [&row] (int height)
    {
        auto result = row (height);
        result.removeFromLeft (captionWidth);
        return result;
    };
    layOut (tracks, labelled (trackHeight), trackCount);
    for (std::size_t index = 0; index < tracks.size(); ++index)
    {
        auto bounds = tracks[index]->getBounds();
        mutes[index]->setBounds (bounds.removeFromRight (26));
        tracks[index]->setBounds (bounds.withTrimmedRight (2));
    }

    auto chain = labelled (chainHeight);
    right (chain, 160, volume);
    right (chain, 140, channel);
    right (chain, 80, addSlot);
    if (! slotPads.empty())
    {
        const auto each = juce::jmin (180, chain.getWidth() / static_cast<int> (slotPads.size()) - gap);
        for (auto& pad : slotPads)
            left (chain, each, *pad);
    }

    layOut (knobs, labelled (knobHeight), knobCount);
    layOut (patterns, labelled (patternHeight), stepsPerGroup);
    auto songRow = labelled (songHeight);
    left (songRow, 74, song);
    left (songRow, 62, addSection);
    arrangement.setBounds (songRow);
    layOut (steps, labelled (stepHeight), stepsPerGroup);

    auto edit = labelled (editHeight);
    for (auto& pad : pages)
        left (edit, 58, *pad);
    left (edit, 130, length);
    right (edit, 170, noteLength);
    right (edit, 150, velocity);
    status.setBounds (edit);
    keyboard.setBounds (area);
    keyboard.setKeyWidth (juce::jmax (18.0f, static_cast<float> (area.getWidth()) / 42.0f));
    keyboard.setLowestVisibleKey (lowestShownKey);
}

// ---- Keys ----

/// The keyboard takes the letter keys, and passes on the ones it has no use for.
void GrooveboxView::Panel::keepKeyFocus()
{
    const auto* window = dynamic_cast<const juce::TopLevelWindow*> (view.getTopLevelComponent());
    const auto isTyping = dynamic_cast<juce::TextEditor*> (juce::Component::getCurrentlyFocusedComponent()) != nullptr;
    if (window != nullptr && window->isActiveWindow() && ! isTyping
        && juce::Component::getNumCurrentlyModalComponents() == 0 && ! keyboard.hasKeyboardFocus (false))
        keyboard.grabKeyboardFocus();
}

bool GrooveboxView::Panel::keyPressed (const juce::KeyPress& key)
{
    const auto command = juce::ModifierKeys::commandModifier;
    if (key == juce::KeyPress::spaceKey)
        send (now.isPlaying ? Op::stop : Op::play);
    else if (key == juce::KeyPress ('r'))
        send (Op::toggleRecord);
    else if (key == juce::KeyPress::returnKey)
        send (Op::rest);
    else if (key == juce::KeyPress::escapeKey)
        send (now.isRecording ? Op::toggleRecord : Op::editStep, none);
    else if (now.editing != none && (key == juce::KeyPress::leftKey || key == juce::KeyPress::rightKey))
    {
        const auto count = now.lengths[now.track];
        send (Op::editStep, (now.editing + (key == juce::KeyPress::leftKey ? count - 1 : 1)) % count);
    }
    else if (key == juce::KeyPress ('z', command, 0))
        send (Op::undo);
    else if (key == juce::KeyPress ('n', command, 0))
        actions.newProject();
    else if (key == juce::KeyPress ('o', command, 0))
        actions.open();
    else if (key == juce::KeyPress ('s', command, 0))
        actions.save();
    else if (key == juce::KeyPress ('s', command | juce::ModifierKeys::shiftModifier, 0))
        actions.saveAs();
    else
        return false;
    return true;
}

// ---- Menus. Each action checks again, as the project can change while a menu is open. ----

void GrooveboxView::Panel::showFileMenu()
{
    juce::PopupMenu menu;
    menu.addItem ("New", actions.newProject);
    menu.addItem ("Open...", actions.open);
    menu.addItem ("Save", actions.save);
    menu.addItem ("Save as...", actions.saveAs);
    menu.showMenuAsync (juce::PopupMenu::Options().withTargetComponent (file));
}

void GrooveboxView::Panel::showClearMenu()
{
    juce::PopupMenu menu, stored;
    menu.addItem ("Clear this track", [this] { send (Op::clearTrack); });
    menu.addItem ("Clear the whole pattern", [this] { send (Op::clearPattern); });
    for (int index = 0; index < knobCount; ++index)
        stored.addItem ("Knob " + juce::String (index + 1), [this, index] { send (Op::clearKnob, index); });
    menu.addSubMenu ("Clear stored values of", stored);
    menu.addItem ("Clear the song", [this] { send (Op::clearArrangement); });
    menu.showMenuAsync (juce::PopupMenu::Options().withTargetComponent (clear));
}

void GrooveboxView::Panel::showAddMenu()
{
    juce::PopupMenu menu;
    const auto types = library.known.getTypes();
    juce::Array<juce::PluginDescription> instruments, effects;
    for (const auto& type : types)
        (type.isInstrument ? instruments : effects).add (type);
    const auto addAll = [this, &menu] (const juce::String& heading, const juce::Array<juce::PluginDescription>& list)
    {
        if (list.isEmpty())
            return;
        menu.addSectionHeader (heading);
        for (const auto& type : list)
            menu.addItem (type.name + "  (" + type.pluginFormatName + ")", [this, type] { addPlugin (type); });
    };
    addAll ("Instruments", instruments);
    addAll ("Effects", effects);
    if (types.isEmpty())
        menu.addItem ("No plugins found yet", false, false, nullptr);
    menu.addSeparator();
    menu.addItem ("Find plugins...", actions.scanPlugins);
    menu.addItem ("Choose a plugin file...", [this] { choosePluginFile(); });
    menu.showMenuAsync (juce::PopupMenu::Options().withTargetComponent (addSlot));
}

void GrooveboxView::Panel::choosePluginFile()
{
    chooser = std::make_unique<juce::FileChooser> (
        "Choose a CLAP or VST3 plugin", juce::File::getSpecialLocation (juce::File::userHomeDirectory), "*.clap;*.vst3");
    // A VST3 plugin is a folder on most systems.
    const auto flags = juce::FileBrowserComponent::openMode | juce::FileBrowserComponent::canSelectFiles
                       | juce::FileBrowserComponent::canSelectDirectories;
    chooser->launchAsync (flags,
                          [this] (const juce::FileChooser& closed)
                          {
                              const auto chosen = closed.getResult();
                              if (chosen == juce::File())
                                  return;
                              const auto found = library.addFile (chosen);
                              if (found.size() == 1)
                                  addPlugin (found[0]);
                              else
                                  message = found.isEmpty() ? chosen.getFileName() + " has no plugin that can be loaded."
                                                            : juce::String ("Choose one of its plugins from the menu.");
                              refresh();
                              if (found.size() > 1)
                                  showAddMenu();
                          });
}

void GrooveboxView::Panel::addPlugin (const juce::PluginDescription& description)
{
    const auto slot = library.load (description);
    if (slot->instance == nullptr)
        message = description.name + " did not load: " + slot->error;
    else if (! engine.chain (now.track).add (slot))
        message = "A track holds up to " + juce::String (maxPlugins) + " plugins.";
    else
        message.clear();
    refresh();
}

void GrooveboxView::Panel::showSlotMenu (std::size_t index)
{
    const auto& slots = engine.chain (now.track).slots();
    if (index >= slots.size())
        return;
    const auto slot = slots[index];
    // Finds the plugin again when an item is chosen.
    const auto withSlot = [this, track = now.track, slot] (std::function<void (PluginChain&, std::size_t)> action)
    {
        return [this, track, slot, action = std::move (action)]
        {
            auto& chain = engine.chain (track);
            const auto found = std::find (chain.slots().begin(), chain.slots().end(), slot);
            if (found != chain.slots().end())
                action (chain, static_cast<std::size_t> (found - chain.slots().begin()));
            refresh();
        };
    };
    const auto isLoaded = slot->instance != nullptr;
    juce::PopupMenu menu;
    menu.addItem ("Open", isLoaded, false, withSlot ([this] (PluginChain&, std::size_t at) { openEditor (at); }));
    menu.addItem ("Bypass", isLoaded, slot->isBypassed.load(),
                  withSlot ([slot] (PluginChain&, std::size_t) { slot->isBypassed = ! slot->isBypassed.load(); }));
    menu.addItem ("Move earlier", index > 0 && ! slots[index - 1]->isInstrument(), false,
                  withSlot ([] (PluginChain& chain, std::size_t at) { chain.moveEarlier (at); }));
    menu.addItem ("Remove", withSlot (
                                [this] (PluginChain& chain, std::size_t at)
                                {
                                    const auto* removed = chain.slots()[at].get();
                                    std::erase_if (windows, [removed] (const auto& window)
                                                   { return window->shownSlot() == removed; });
                                    chain.remove (at);
                                }));
    menu.showMenuAsync (juce::PopupMenu::Options().withTargetComponent (*slotPads[index]));
}

void GrooveboxView::Panel::showKnobMenu (int knob)
{
    const auto track = now.track;
    juce::PopupMenu menu, controllers, parameters;
    menu.addItem ("Learn a MIDI controller", [this, knob] { send (Op::learnController, knob); });
    for (int number = 0; number < controllerCount; ++number)
    {
        if (number > 0 && number % menuColumnItems == 0)
            controllers.addColumnBreak();
        controllers.addItem ("CC " + juce::String (number), true, now.controllers[knob] == number,
                             [this, knob, number] { send (Op::setController, knob, number); });
    }
    menu.addSubMenu ("MIDI controller", controllers);

    const auto& slots = engine.chain (track).slots();
    for (std::size_t at = 0; at < slots.size(); ++at)
    {
        if (slots[at]->instance == nullptr)
            continue;
        juce::PopupMenu list, part;
        auto firstName = juce::String();
        const auto& all = slots[at]->instance->getParameters();
        for (int index = 0; index < all.size(); ++index)
        {
            const auto* parameter = dynamic_cast<const juce::HostedAudioProcessorParameter*> (all[index]);
            if (parameter == nullptr || ! parameter->isAutomatable())
                continue;
            const auto name = parameter->getName (menuParameterName);
            if (part.getNumItems() == 0)
                firstName = name;
            part.addItem (name,
                          [this, track, knob, at, id = parameter->getParameterID()]
                          {
                              engine.chain (track).assign (knob, at, id);
                              refresh();
                          });
            if (part.getNumItems() == parametersPerMenu)
            {
                list.addSubMenu (firstName + " ...", part);
                part.clear();
            }
        }
        if (list.getNumItems() == 0)
            list = part;
        else if (part.getNumItems() > 0)
            list.addSubMenu (firstName + " ...", part);
        parameters.addSubMenu (slots[at]->entry.name, list, list.getNumItems() > 0);
    }
    menu.addSubMenu ("Plugin parameter", parameters, parameters.getNumItems() > 0);
    menu.addItem ("Remove the plugin parameter", engine.chain (track).assignment (knob).has_value(), false,
                  [this, track, knob]
                  {
                      engine.chain (track).unassign (knob);
                      refresh();
                  });
    menu.addSeparator();
    menu.addItem ("Clear its stored values", [this, knob] { send (Op::clearKnob, knob); });
    menu.showMenuAsync (juce::PopupMenu::Options().withTargetComponent (*knobs[static_cast<std::size_t> (knob)]));
}

void GrooveboxView::Panel::openEditor (std::size_t index)
{
    const auto& slots = engine.chain (now.track).slots();
    if (index >= slots.size())
        return;
    const auto slot = slots[index];
    if (slot->instance == nullptr)
    {
        message = slot->entry.name + " did not load: " + slot->error;
        refresh();
        return;
    }
    for (const auto& window : windows)
        if (window->shownSlot() == slot.get())
        {
            window->toFront (true);
            return;
        }
    windows.push_back (std::make_unique<PluginWindow> (
        slot, [safe = juce::Component::SafePointer<GrooveboxView> (&view), closed = slot.get()]
        {
            if (safe != nullptr)
                std::erase_if (safe->panel->windows,
                               [closed] (const auto& window) { return window->shownSlot() == closed; });
        }));
}

void GrooveboxView::Panel::closeRemovedPlugins()
{
    std::erase_if (windows,
                   [this] (const auto& window)
                   {
                       for (int track = 0; track < trackCount; ++track)
                           for (const auto& slot : engine.chain (track).slots())
                               if (slot.get() == window->shownSlot())
                                   return false;
                       return true;
                   });
}

GrooveboxView::GrooveboxView (GrooveboxEngine& engineToUse, PluginLibrary& libraryToUse, juce::MidiKeyboardState& keys,
                              GrooveboxActions actionsToUse)
    : panel (std::make_unique<Panel> (*this, engineToUse, libraryToUse, keys, std::move (actionsToUse)))
{
    setSize (defaultWidth, defaultHeight);
    refresh();
    startTimerHz (refreshHz);
}

GrooveboxView::~GrooveboxView() = default;

void GrooveboxView::refresh() { panel->refresh(); }
void GrooveboxView::timerCallback()
{
    refresh();
    panel->keepKeyFocus();
}
void GrooveboxView::closePluginWindows() { panel->windows.clear(); }
void GrooveboxView::paint (juce::Graphics& g) { panel->paint (g); }
void GrooveboxView::resized()
{
    if (panel != nullptr)
        panel->layOutAll();
}
bool GrooveboxView::keyPressed (const juce::KeyPress& key) { return panel->keyPressed (key); }
void GrooveboxView::showMessage (const juce::String& message)
{
    panel->message = message;
    refresh();
}
} // namespace groovebox
