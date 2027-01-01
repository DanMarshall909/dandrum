#include <array>
#include <functional>

#include "PatchPlayerProcessor.h"

namespace patch_player
{
namespace
{
constexpr int defaultWidth = 640;
constexpr int defaultHeight = 560;
constexpr int minimumWidth = 520;
constexpr int minimumHeight = 300;
constexpr int maximumSize = 2000;
constexpr int margin = 10;
constexpr int barHeight = 28;
constexpr int rowHeight = 30;
constexpr int headingHeight = 30;
constexpr int errorHeight = 90;
constexpr int nameWidth = 130;
constexpr int routeWidth = 140;
constexpr int learnWidth = 60;
constexpr int buttonWidth = 74;
constexpr int refreshHz = 30;
constexpr int menuColumnItems = 32;

const juce::Colour backgroundColour { 0xff1d2024 };
const juce::Colour headingColour { 0xffe0a458 };
const juce::Colour meterColour { 0xff6fb98f };
const juce::Colour errorColour { 0xffff8a80 };

/// Menu item numbers start at 1, as 0 means that nothing was chosen.
int itemFor (int code) { return code + 1; }
int codeFor (int item) { return item - 1; }

/// One port: its name, a control or meter in the middle, and its binding.
class Row : public juce::Component
{
public:
    explicit Row (const juce::String& name)
    {
        label.setText (name, juce::dontSendNotification);
        label.setMinimumHorizontalScale (0.7f);
        addAndMakeVisible (label);
        addAndMakeVisible (route);
    }

    virtual void refresh() {}

    void resized() override
    {
        auto area = getLocalBounds().reduced (0, 2);
        label.setBounds (area.removeFromLeft (nameWidth));
        if (auto* extra = extraButton())
            extra->setBounds (area.removeFromRight (learnWidth));
        else
            area.removeFromRight (learnWidth);
        area.removeFromRight (margin / 2);
        route.setBounds (area.removeFromRight (routeWidth));
        area.removeFromRight (margin / 2);
        layoutMiddle (area);
    }

protected:
    virtual juce::Component* extraButton() { return nullptr; }
    virtual void layoutMiddle (juce::Rectangle<int>) {}

    juce::Label label;
    juce::ComboBox route;
};

juce::PopupMenu numberedMenu (int count, const std::function<juce::String (int)>& name,
                              const std::function<int (int)>& item)
{
    juce::PopupMenu menu;
    for (int index = 0; index < count; ++index)
    {
        if (index > 0 && index % menuColumnItems == 0)
            menu.addColumnBreak();
        menu.addItem (item (index), name (index));
    }
    return menu;
}

class ControlInputRow final : public Row
{
public:
    ControlInputRow (PatchPlayerProcessor& owner, const PatchPlayerProcessor::ControlInputInfo& port,
                     std::size_t portIndex)
        : Row (port.name), processor (owner), info (port), index (portIndex)
    {
        slider.setSliderStyle (juce::Slider::LinearHorizontal);
        slider.setTextBoxStyle (juce::Slider::TextBoxRight, false, 74, rowHeight - 6);
        slider.setRange (0.0, 1.0);
        slider.textFromValueFunction = [this] (double value)
        { return info.range.format (info.range.fromNormalised (static_cast<float> (value))); };
        slider.valueFromTextFunction = [this] (const juce::String& text)
        { return static_cast<double> (info.range.toNormalised (text.getFloatValue())); };
        slider.setEnabled (info.source.kind == ControlSource::Kind::knob);
        slider.onDragStart = [this] { knob().beginChangeGesture(); };
        slider.onDragEnd = [this] { knob().endChangeGesture(); };
        slider.onValueChange = [this] { knob().setValueNotifyingHost (static_cast<float> (slider.getValue())); };
        addAndMakeVisible (slider);

        auto* menu = route.getRootMenu();
        const auto addSource = [&] (ControlSource source)
        { menu->addItem (itemFor (source.toCode()), describe (source)); };
        addSource ({});
        menu->addSubMenu ("Knob", numberedMenu (knobCount, [] (int number) { return describe (ControlSource::knob (number)); },
                                                [] (int number) { return itemFor (ControlSource::knob (number).toCode()); }));
        menu->addSubMenu ("MIDI CC",
                          numberedMenu (controllerCount, [] (int number) { return describe (ControlSource::controller (number)); },
                                        [] (int number) { return itemFor (ControlSource::controller (number).toCode()); }));
        addSource ({ ControlSource::Kind::pitchBend, 0 });
        addSource ({ ControlSource::Kind::pressure, 0 });
        route.setSelectedId (itemFor (info.source.toCode()), juce::dontSendNotification);
        route.onChange = [this]
        { processor.bindControlInput (info.name, ControlSource::fromCode (codeFor (route.getSelectedId()))); };

        learn.setClickingTogglesState (true);
        learn.setTooltip ("Then move a MIDI controller to bind it");
        learn.onClick = [this] { eventsBefore = processor.lastController().count; };
        addAndMakeVisible (learn);
        refresh();
        slider.updateText();
    }

    void refresh() override
    {
        if (info.source.kind == ControlSource::Kind::knob)
        {
            if (! slider.isMouseButtonDown() && ! slider.hasKeyboardFocus (true))
                slider.setValue (knob().get(), juce::dontSendNotification);
        }
        else
        {
            slider.setValue (info.range.toNormalised (processor.controlInputValue (index)),
                             juce::dontSendNotification);
        }
        const auto event = processor.lastController();
        if (learn.getToggleState() && event.count != eventsBefore)
        {
            learn.setToggleState (false, juce::dontSendNotification);
            processor.bindControlInput (info.name, ControlSource::controller (event.number));
        }
    }

private:
    KnobParameter& knob() const { return processor.knob (info.source.number); }
    juce::Component* extraButton() override { return &learn; }
    void layoutMiddle (juce::Rectangle<int> area) override { slider.setBounds (area); }

    PatchPlayerProcessor& processor;
    const PatchPlayerProcessor::ControlInputInfo info;
    const std::size_t index;
    juce::Slider slider;
    juce::TextButton learn { "Learn" };
    std::uint32_t eventsBefore = 0;
};

class ControlOutputRow final : public Row
{
public:
    ControlOutputRow (PatchPlayerProcessor& owner, const PatchPlayerProcessor::ControlOutputInfo& port,
                      std::size_t portIndex)
        : Row (port.name), processor (owner), index (portIndex)
    {
        auto* menu = route.getRootMenu();
        menu->addItem (itemFor (0), "Meter only");
        menu->addSubMenu ("Send as MIDI CC",
                          numberedMenu (controllerCount, [] (int number) { return describe (ControlSource::controller (number)); },
                                        [] (int number) { return itemFor (number + 1); }));
        route.setSelectedId (itemFor (port.controller + 1), juce::dontSendNotification);
        route.onChange = [this, name = port.name]
        { processor.bindControlOutput (name, codeFor (route.getSelectedId()) - 1); };
    }

    void refresh() override
    {
        value = processor.controlOutputValue (index);
        repaint();
    }

    void paint (juce::Graphics& g) override
    {
        const auto text = ControlRange {}.format (value);
        auto area = meter.reduced (4, 6);
        g.setColour (juce::Colours::white);
        g.drawText (text, area.removeFromRight (74), juce::Justification::centred);
        g.setColour (juce::Colours::black);
        g.fillRect (area);
        g.setColour (meterColour);
        const auto amount = juce::jlimit (0.0f, 1.0f, value);
        g.fillRect (area.withWidth (juce::roundToInt (amount * static_cast<float> (area.getWidth()))));
    }

private:
    void layoutMiddle (juce::Rectangle<int> area) override { meter = area; }

    PatchPlayerProcessor& processor;
    const std::size_t index;
    juce::Rectangle<int> meter;
    float value = 0.0f;
};

template <typename Route>
class AudioRow final : public Row
{
public:
    AudioRow (const juce::String& name, Route selected, std::function<void (Route)> bind) : Row (name)
    {
        for (int index = 0; index < static_cast<int> (Route::count); ++index)
            route.addItem (describe (static_cast<Route> (index)), itemFor (index));
        route.setSelectedId (itemFor (static_cast<int> (selected)), juce::dontSendNotification);
        route.onChange = [this, bind = std::move (bind)]
        { bind (static_cast<Route> (codeFor (route.getSelectedId()))); };
    }
};

class PatchPlayerEditor final : public juce::AudioProcessorEditor, private juce::Timer
{
public:
    explicit PatchPlayerEditor (PatchPlayerProcessor& owner) : AudioProcessorEditor (owner), processor (owner)
    {
        title.setFont (juce::FontOptions (18.0f, juce::Font::bold));
        path.setMinimumHorizontalScale (0.6f);
        path.setColour (juce::Label::textColourId, juce::Colours::lightgrey);
        error.setMultiLine (true);
        error.setReadOnly (true);
        error.setColour (juce::TextEditor::textColourId, errorColour);
        open.onClick = [this] { chooseFile (false); };
        saveAs.onClick = [this] { chooseFile (true); };
        edit.onClick = [this] { processor.surface().file.startAsProcess(); };
        reload.onClick = [this] { processor.reload(); };
        autoReload.onClick = [this] { processor.setAutoReload (autoReload.getToggleState()); };
        saveAs.setTooltip ("Save this patch as a new file and edit that");
        edit.setTooltip ("Open the patch in your text editor");
        for (auto* component : std::initializer_list<juce::Component*> { &title, &viewport })
            addAndMakeVisible (component);
        // A product always plays its own patch, so it has no file to show or choose.
        for (auto* component : fileControls())
        {
            addChildComponent (component);
            component->setVisible (! processor.isProduct());
        }
        addChildComponent (error);
        viewport.setViewedComponent (&content, false);
        viewport.setScrollBarsShown (true, false);
        rebuild();
        setResizable (true, true);
        setResizeLimits (minimumWidth, minimumHeight, maximumSize, maximumSize);
        setSize (defaultWidth, defaultHeight);
        startTimerHz (refreshHz);
    }

    void paint (juce::Graphics& g) override { g.fillAll (backgroundColour); }

    void resized() override
    {
        auto area = getLocalBounds().reduced (margin);
        title.setBounds (area.removeFromTop (barHeight));
        if (! processor.isProduct())
        {
            path.setBounds (area.removeFromTop (barHeight - 6));
            auto bar = area.removeFromTop (barHeight);
            for (auto* button : { &open, &saveAs, &edit, &reload })
                button->setBounds (bar.removeFromLeft (buttonWidth).reduced (2));
            autoReload.setBounds (bar.reduced (2));
        }
        area.removeFromTop (margin / 2);
        if (error.isVisible())
            error.setBounds (area.removeFromTop (errorHeight));
        viewport.setBounds (area);
        layoutRows();
    }

private:
    void timerCallback() override
    {
        // A rebuild would close an open menu or take a slider from under the mouse.
        if (shownVersion != processor.surfaceVersion() && ! juce::ModifierKeys::currentModifiers.isAnyMouseButtonDown())
        {
            rebuild();
            resized();
        }
        for (auto& row : rows)
            row->refresh();
        if (const auto problem = processor.takeScriptProblem(); problem.isNotEmpty() && problem != error.getText())
        {
            error.setText (problem, false); // until the patch is loaded again
            error.setVisible (true);
            resized();
        }
    }

    void rebuild()
    {
        shownVersion = processor.surfaceVersion();
        const auto surface = processor.surface();
        const auto hasFile = surface.file != juce::File();
        title.setText (processor.isProduct() ? processor.getName()
                                             : surface.patchName.isEmpty() ? juce::String ("Untitled patch") : surface.patchName,
                       juce::dontSendNotification);
        path.setText (hasFile ? surface.file.getFullPathName() : juce::String ("Built-in starter: use Save as to edit it"),
                      juce::dontSendNotification);
        edit.setEnabled (hasFile);
        autoReload.setToggleState (processor.isAutoReload(), juce::dontSendNotification);
        const auto message = processor.errorText();
        error.setText (message, false);
        error.setVisible (message.isNotEmpty());

        rows.clear();
        headings.clear();
        layout.clear();
        addHeading ("Controls", ! surface.controlInputs.empty());
        for (std::size_t index = 0; index < surface.controlInputs.size(); ++index)
            addRow (std::make_unique<ControlInputRow> (processor, surface.controlInputs[index], index));
        addHeading ("Control outputs", ! surface.controlOutputs.empty());
        for (std::size_t index = 0; index < surface.controlOutputs.size(); ++index)
            addRow (std::make_unique<ControlOutputRow> (processor, surface.controlOutputs[index], index));
        addHeading ("Audio inputs", ! surface.audioInputs.empty());
        for (const auto& port : surface.audioInputs)
            addRow (std::make_unique<AudioRow<AudioSource>> (
                port.name, port.source,
                [this, name = port.name] (AudioSource source) { processor.bindAudioInput (name, source); }));
        addHeading ("Audio outputs", ! surface.audioOutputs.empty());
        for (const auto& port : surface.audioOutputs)
            addRow (std::make_unique<AudioRow<AudioTarget>> (
                port.name, port.target,
                [this, name = port.name] (AudioTarget target) { processor.bindAudioOutput (name, target); }));
    }

    void addHeading (const juce::String& text, bool wanted)
    {
        if (! wanted)
            return;
        auto heading = std::make_unique<juce::Label> (juce::String(), text);
        heading->setColour (juce::Label::textColourId, headingColour);
        heading->setFont (juce::FontOptions (15.0f, juce::Font::bold));
        content.addAndMakeVisible (*heading);
        layout.push_back ({ heading.get(), headingHeight });
        headings.push_back (std::move (heading));
    }

    void addRow (std::unique_ptr<Row> row)
    {
        content.addAndMakeVisible (*row);
        layout.push_back ({ row.get(), rowHeight });
        rows.push_back (std::move (row));
    }

    void layoutRows()
    {
        const auto width = viewport.getWidth() - viewport.getScrollBarThickness();
        auto y = 0;
        for (const auto& [component, height] : layout)
        {
            component->setBounds (0, y, width, height);
            y += height;
        }
        content.setSize (width, y);
    }

    void chooseFile (bool saving)
    {
        const auto current = processor.surface().file;
        const auto start = current != juce::File() ? current
                                                   : juce::File::getSpecialLocation (juce::File::userDocumentsDirectory)
                                                         .getChildFile ("patch.yaml");
        chooser = std::make_unique<juce::FileChooser> (saving ? "Save patch as" : "Open patch", start, "*.yaml;*.yml");
        using Flags = juce::FileBrowserComponent;
        const auto browserFlags = saving ? Flags::saveMode | Flags::canSelectFiles | Flags::warnAboutOverwriting
                                         : Flags::openMode | Flags::canSelectFiles;
        chooser->launchAsync (browserFlags, [this, saving] (const juce::FileChooser& finished)
        {
            const auto file = finished.getResult();
            if (file == juce::File())
                return;
            if (saving)
                processor.saveCopyAndOpen (file);
            else
                processor.openFile (file);
        });
    }

    PatchPlayerProcessor& processor;
    std::uint32_t shownVersion = 0;
    std::array<juce::Component*, 6> fileControls() { return { &path, &open, &saveAs, &edit, &reload, &autoReload }; }

    juce::Label title, path;
    juce::TextButton open { "Open" }, saveAs { "Save as" }, edit { "Edit" }, reload { "Reload" };
    juce::ToggleButton autoReload { "Reload when the file is saved" };
    juce::TextEditor error;
    juce::Component content;
    juce::Viewport viewport;
    std::vector<std::unique_ptr<juce::Label>> headings;
    std::vector<std::unique_ptr<Row>> rows;
    std::vector<std::pair<juce::Component*, int>> layout;
    std::unique_ptr<juce::FileChooser> chooser;
    juce::TooltipWindow tooltips { this };

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (PatchPlayerEditor)
};
} // namespace

juce::AudioProcessorEditor* createPatchPlayerEditor (PatchPlayerProcessor& processor)
{
    return new PatchPlayerEditor (processor);
}
} // namespace patch_player
