// Runs the groovebox without devices: real plugins in its chains, projects on
// disk, and its panel.
#include <atomic>
#include <cmath>
#include <cstdlib>
#include <iostream>
#include <stdexcept>

#include "GrooveboxScreen.h"
#include "GrooveboxView.h"
#include "MidiSender.h"

namespace
{
std::atomic<bool> countAllocations { false };
std::atomic<int> allocations { 0 };
} // namespace

#if defined(__GLIBC__)
extern "C"
{
void* __libc_malloc (std::size_t);
void* __libc_calloc (std::size_t, std::size_t);
void* __libc_realloc (void*, std::size_t);
void __libc_free (void*);

static thread_local bool isAudioThread = false;
static void countCall()
{
    if (isAudioThread && countAllocations.load())
        ++allocations;
}
void* malloc (std::size_t size) noexcept
{
    countCall();
    return __libc_malloc (size);
}
void* calloc (std::size_t count, std::size_t size) noexcept
{
    countCall();
    return __libc_calloc (count, size);
}
void* realloc (void* memory, std::size_t size) noexcept
{
    countCall();
    return __libc_realloc (memory, size);
}
void free (void* memory) noexcept
{
    if (memory != nullptr)
        countCall();
    __libc_free (memory);
}
}
#endif

namespace
{
using namespace groovebox;

constexpr double sampleRate = 48000.0;
constexpr int blockSize = 256;
constexpr int stepFrames = 6000; // a sixteenth at 120 beats per minute
constexpr int loopFrames = stepFrames * stepsPerPage;

juce::File clapFile, vst3File, evidence;

void expect (bool condition, const juce::String& reason)
{
    if (! condition)
        throw std::runtime_error (reason.toStdString());
}

void expectNear (double actual, double expected, double tolerance, const juce::String& what)
{
    expect (std::abs (actual - expected) <= tolerance,
            what + ": expected " + juce::String (expected) + ", got " + juce::String (actual));
}

/// The library outlives the engine, whose chains hold its plugins.
struct Rig
{
    PluginLibrary library;
    GrooveboxEngine engine { library };

    Rig() { engine.prepare (sampleRate, blockSize); }

    struct Output
    {
        juce::AudioBuffer<float> audio;
        juce::MidiBuffer midi;
        float peak() const { return audio.getMagnitude (0, audio.getNumSamples()); }
    };

    Output run (int frames, const juce::MidiBuffer& input = {}, int block = blockSize)
    {
        Output result { juce::AudioBuffer<float> (2, frames), {} };
        for (int start = 0; start < frames; start += block)
        {
            const auto count = juce::jmin (block, frames - start);
            juce::AudioBuffer<float> part (result.audio.getArrayOfWritePointers(), 2, start, count);
            juce::MidiBuffer in, out;
            in.addEvents (input, start, count, -start);
            engine.process (part, in, out);
            result.midi.addEvents (out, 0, count, start);
        }
        return result;
    }

    std::shared_ptr<ChainSlot> add (int track, const juce::File& file, bool isInstrument)
    {
        for (const auto& description : library.addFile (file))
            if (description.isInstrument == isInstrument)
            {
                const auto slot = library.load (description);
                expect (slot->instance != nullptr, description.name + " did not load: " + slot->error);
                expect (engine.chain (track).add (slot), "the chain should have room");
                return slot;
            }
        throw std::runtime_error (("no such plugin in " + file.getFullPathName()).toStdString());
    }
};

juce::AudioProcessorParameter& firstParameter (const ChainSlot& slot) { return *slot.instance->getParameters()[0]; }

juce::String idOfFirst (const ChainSlot& slot)
{
    return dynamic_cast<juce::HostedAudioProcessorParameter&> (firstParameter (slot)).getParameterID();
}

std::vector<int> framesOf (const juce::MidiBuffer& midi, bool (juce::MidiMessage::*matches) (bool) const)
{
    std::vector<int> frames;
    for (const auto item : midi)
        if ((item.getMessage().*matches) (false))
            frames.push_back (item.samplePosition);
    return frames;
}

void sendsMidiForEveryTrack()
{
    Rig rig;
    rig.engine.command (Op::setChannel, 1, 9);
    rig.engine.command (Op::toggleStep, 0);
    rig.engine.command (Op::selectTrack, 1);
    rig.engine.command (Op::toggleStep, 4);
    rig.engine.command (Op::play);
    // A device may ask for blocks that are larger than it said.
    const auto output = rig.run (loopFrames * 2, {}, blockSize * 3 + 1);
    expect (framesOf (output.midi, &juce::MidiMessage::isNoteOn)
                == std::vector<int> { 0, 4 * stepFrames, loopFrames, loopFrames + 4 * stepFrames },
            "both tracks should play each loop at their steps");
    for (const auto item : output.midi)
        if (item.getMessage().isNoteOn())
            expect (item.getMessage().getChannel() == (item.samplePosition % loopFrames == 0 ? 1 : 10),
                    "each track should send on its own channel");
    expect (output.peak() <= 0.0f, "tracks without plugins should make no sound");

    rig.engine.command (Op::setClick, 0, 1.0);
    expect (rig.run (loopFrames).peak() > 0.1f, "the click should be heard");
}

void playsClapInstrumentThroughClapEffect()
{
    Rig rig;
    const auto synth = rig.add (0, clapFile, true);
    const auto render = [&rig]
    {
        rig.engine.command (Op::stop);
        rig.run (loopFrames);
        rig.engine.command (Op::play);
        return rig.run (stepFrames * 4);
    };
    rig.engine.command (Op::setVolume, 0, 1.0);
    rig.engine.command (Op::toggleStep, 0);
    const auto dry = render();
    expect (dry.peak() > 1.0e-3f, "the CLAP instrument should be heard");

    const auto gain = rig.add (0, clapFile, false);
    expect (rig.engine.chain (0).slots().size() == 2, "the effect should follow the instrument");
    const auto wet = render();
    // Its default is half.
    expectNear (wet.peak() / dry.peak(), 0.5, 0.05, "the gain effect should halve the instrument");

    gain->isBypassed = true;
    expectNear (render().peak() / dry.peak(), 1.0, 0.1, "a bypassed effect should change nothing");
    gain->isBypassed = false;
    synth->isBypassed = true;
    expect (render().peak() <= 0.0f, "a bypassed instrument should be silent");
    synth->isBypassed = false;

    const auto second = rig.add (0, clapFile, false);
    rig.engine.chain (0).moveEarlier (2);
    expect (rig.engine.chain (0).slots() == PluginChain::Slots { synth, second, gain }, "effects should change places");
    rig.engine.chain (0).moveEarlier (1);
    expect (rig.engine.chain (0).slots().front() == synth, "no effect should come before the instrument");
    const auto replacement = rig.add (0, clapFile, true);
    expect (rig.engine.chain (0).slots() == PluginChain::Slots { replacement, second, gain },
            "a second instrument should replace the first");
    rig.engine.chain (0).remove (1);
    expect (rig.engine.chain (0).slots() == PluginChain::Slots { replacement, gain }, "a plugin should be removable");
    while (rig.engine.chain (0).slots().size() < static_cast<std::size_t> (maxPlugins))
        rig.add (0, clapFile, false);
    expect (! rig.engine.chain (0).add (rig.library.load (gain->entry)), "a full chain should refuse another plugin");
}

void playsVst3Instrument()
{
    Rig rig;
    rig.add (2, vst3File, true);
    rig.engine.command (Op::selectTrack, 2);
    rig.engine.command (Op::toggleStep, 0);
    rig.engine.command (Op::play);
    expect (rig.run (stepFrames * 4).peak() > 1.0e-3f, "the VST3 instrument should be heard");
    rig.engine.command (Op::toggleMute, 2);
    rig.run (loopFrames);
    expect (rig.run (loopFrames).peak() < 1.0e-3f, "a muted track should fall silent");
}

void bypassLeavesNoNoteSounding()
{
    Rig rig;
    const auto slot = rig.add (0, vst3File, true);
    const auto key = [] (bool isDown)
    {
        juce::MidiBuffer midi;
        midi.addEvent (isDown ? juce::MidiMessage::noteOn (1, 48, 0.8f) : juce::MidiMessage::noteOff (1, 48), 0);
        return midi;
    };
    rig.run (loopFrames, key (true));
    expect (rig.run (stepFrames).peak() > 1.0e-3f, "a held note should go on, or this test proves nothing");
    slot->isBypassed = true;
    rig.run (loopFrames, key (false));
    expect (rig.run (stepFrames, key (true)).peak() <= 0.0f, "a bypassed instrument should be silent");
    slot->isBypassed = false;
    rig.run (loopFrames);
    expect (rig.run (stepFrames).peak() < 1.0e-3f, "a note released during a bypass should have ended");
}

void missedBlocksLoseNoNoteEnds()
{
    Rig rig;
    const auto slot = rig.add (0, vst3File, true);
    juce::MidiBuffer on, off;
    on.addEvent (juce::MidiMessage::noteOn (1, 48, 0.8f), 0);
    off.addEvent (juce::MidiMessage::noteOff (1, 48), 0);
    rig.run (loopFrames, on);
    {
        // As when a plugin loads its settings while it plays.
        slot->instance->suspendProcessing (true);
        rig.run (blockSize, off);
        slot->instance->suspendProcessing (false);
    }
    rig.run (loopFrames);
    expect (rig.run (stepFrames).peak() < 1.0e-3f, "the end of the note should have waited for the plugin");
}

void knobMovesPluginParameter()
{
    Rig rig;
    const auto gain = rig.add (0, clapFile, false);
    auto& chain = rig.engine.chain (0);
    chain.assign (0, 0, idOfFirst (*gain));
    expect (chain.assignmentText (0).isNotEmpty(), "the knob should show the parameter's name");
    rig.engine.command (Op::turnKnob, 0, 0.0);
    rig.run (blockSize);
    expectNear (firstParameter (*gain).getValue(), 0.0, 1.0e-6, "the parameter should follow the knob");

    rig.engine.command (Op::editStep, 2);
    rig.engine.command (Op::turnKnob, 0, midiMaximum);
    rig.engine.command (Op::editStep, none);
    rig.engine.command (Op::play);
    rig.run (stepFrames * 2);
    expectNear (firstParameter (*gain).getValue(), 0.0, 1.0e-6, "before the step it should have the knob's own value");
    rig.run (stepFrames);
    expectNear (firstParameter (*gain).getValue(), 1.0, 1.0e-6, "on the step it should have the step's value");
    rig.run (stepFrames);
    expectNear (firstParameter (*gain).getValue(), 0.0, 1.0e-6, "after the step it should return");

    chain.unassign (0);
    expect (! chain.assignment (0).has_value(), "the assignment should be removable");
    chain.assign (0, 0, idOfFirst (*gain));
    chain.remove (0);
    expect (! chain.assignment (0).has_value(), "an assignment should go with its plugin");
}

void savesAndOpensProjects()
{
    const auto folder = juce::File::createTempFile ("groovebox");
    folder.createDirectory();
    const auto file = folder.getChildFile ("beat.yaml");
    juce::String text;
    {
        Rig rig;
        expect (! rig.engine.hasUnsavedChanges(), "a new project has nothing to save");
        rig.add (0, clapFile, true);
        const auto gain = rig.add (0, clapFile, false);
        firstParameter (*gain).setValue (0.25f);
        rig.engine.chain (0).assign (3, 1, idOfFirst (*gain));
        rig.engine.command (Op::toggleStep, 5);
        rig.engine.command (Op::setTempo, 0, 97.0);
        rig.run (blockSize);
        expect (rig.engine.hasUnsavedChanges(), "the changes should be noticed");
        juce::StringArray warnings;
        const auto result = rig.engine.save (file, warnings);
        expect (result.wasOk() && warnings.isEmpty(), "it should save: " + result.getErrorMessage());
        expect (! rig.engine.hasUnsavedChanges(), "nothing should be left to save");
        text = file.loadFileAsString();
        evidence.getChildFile ("project.yaml").replaceWithText (text);
    }
    {
        Rig rig;
        juce::StringArray warnings;
        const auto result = rig.engine.open (file, warnings);
        expect (result.wasOk(), "it should open: " + result.getErrorMessage());
        expect (warnings.isEmpty(), "nothing should be missing: " + warnings.joinIntoString ("; "));
        expect (! rig.engine.hasUnsavedChanges(), "an opened project has nothing to save");
        const auto view = rig.engine.view();
        expectNear (view.tempo, 97.0, 1.0e-9, "tempo");
        expect (view.steps[5].notes == 1 && view.steps[4].notes == 0, "the step should be back");
        const auto& slots = rig.engine.chain (0).slots();
        expect (slots.size() == 2 && slots[0]->isInstrument(), "the chain should be back");
        rig.run (blockSize);
        expectNear (firstParameter (*slots[1]).getValue(), 0.25, 1.0e-3, "the plugin's own settings");
        expect (rig.engine.chain (0).assignment (3) == std::pair { std::size_t { 1 }, idOfFirst (*slots[1]) },
                "the knob's parameter should be back");
        const auto again = folder.getChildFile ("beat.yaml");
        expect (rig.engine.save (again, warnings).wasOk() && again.loadFileAsString() == text, "saving again should change nothing");

        // A refused file leaves the open project as it was.
        const auto broken = folder.getChildFile ("broken.yaml");
        broken.replaceWithText ("groovebox: 1\ntempo: 9000\n");
        const auto refused = rig.engine.open (broken, warnings);
        expect (refused.failed() && refused.getErrorMessage().contains ("9000"),
                "the message should name the value: " + refused.getErrorMessage());
        expect (rig.engine.projectFile() == file && ! rig.engine.hasUnsavedChanges(), "the project should stay open");
        rig.engine.newProject();
        expect (rig.engine.chain (0).slots().empty() && rig.engine.view().steps[5].notes == 0,
                "a new project should be empty");
    }
    folder.deleteRecursively();
}

void keepsMissingPlugins()
{
    const auto folder = juce::File::createTempFile ("groovebox");
    folder.createDirectory();
    const auto file = folder.getChildFile ("missing.yaml");
    {
        Rig rig;
        rig.add (1, clapFile, false);
        juce::StringArray warnings;
        expect (rig.engine.save (file, warnings).wasOk(), "it should save");
    }
    const auto plugins = folder.getChildFile ("missing.plugins");
    const auto state = plugins.findChildFiles (juce::File::findFiles, false)[0];
    juce::MemoryBlock before, after;
    state.loadFileAsData (before);
    const auto text = file.loadFileAsString().replace (clapFile.getFullPathName(), "/not/here/Gone.clap");
    file.replaceWithText (text, false, false, "\n");

    Rig rig;
    juce::StringArray warnings;
    expect (rig.engine.open (file, warnings).wasOk(), "it should open without the plugin");
    const auto& slot = rig.engine.chain (1).slots().front();
    expect (warnings.size() == 1 && warnings[0].contains (slot->entry.name), "it should name the missing plugin");
    rig.engine.command (Op::play);
    rig.run (blockSize);
    expect (rig.engine.save (file, warnings).wasOk(), "it should save");
    state.loadFileAsData (after);
    expect (file.loadFileAsString() == text, "the plugin's entry should be unchanged");
    expect (! before.isEmpty() && before == after, "the plugin's settings should be unchanged");

    // Another copy of the same plugin on this computer will do.
    Rig other;
    other.library.addFile (clapFile);
    warnings.clear();
    expect (other.engine.open (file, warnings).wasOk() && warnings.isEmpty(), "it should be found elsewhere");
    expect (other.engine.chain (1).slots().front()->entry.file == "/not/here/Gone.clap", "the entry should stay");
    folder.deleteRecursively();
}

void opensProjectsWrittenByHand()
{
    const auto file = juce::File::createTempFile (".yaml");
    const juce::String text = "groovebox: 1\ntracks:\n- track: 1\n  plugins:\n  - name: Dandrum Experimental TB303\n"
                              "    format: CLAP\n    file: " + clapFile.getFullPathName() + "\n";
    file.replaceWithText (text, false, false, "\n");
    Rig rig;
    juce::StringArray warnings;
    const auto result = rig.engine.open (file, warnings);
    file.deleteFile();
    expect (result.wasOk() && warnings.isEmpty(),
            "a plugin's name should be enough: " + result.getErrorMessage() + warnings.joinIntoString ("; "));
    expect (rig.engine.chain (0).slots().front()->isInstrument(), "the named plugin should be loaded");
}

void savesChangesToPluginsThatDoNotPlay()
{
    const auto folder = juce::File::createTempFile ("groovebox");
    folder.createDirectory();
    const auto file = folder.getChildFile ("quiet.yaml");
    juce::StringArray warnings;
    for (const auto isRunning : { true, false })
    {
        Rig rig;
        const auto gain = rig.add (0, clapFile, false);
        gain->isBypassed = isRunning;
        firstParameter (*gain).setValue (1.0f);
        if (isRunning)
            rig.run (blockSize);
        expect (rig.engine.save (file, warnings).wasOk(), "it should save");
        Rig other;
        expect (other.engine.open (file, warnings).wasOk(), "it should open");
        expectNear (firstParameter (*other.engine.chain (0).slots().front()).getValue(), 1.0, 1.0e-3,
                    isRunning ? "a bypassed plugin" : "a plugin without a device");
    }
    folder.deleteRecursively();
}

void opensWhereItWasSaved()
{
    const auto folder = juce::File::createTempFile ("groovebox");
    folder.createDirectory();
    const auto file = folder.getChildFile ("beat.yaml");
    juce::StringArray warnings;
    {
        Rig rig;
        rig.engine.command (Op::toggleStep, 2);
        expect (rig.engine.save (file, warnings).wasOk(), "it should save");
        rig.engine.command (Op::selectTrack, 3);
        rig.engine.command (Op::selectPattern, 6);
        rig.engine.command (Op::setClick, 0, 1.0);
        expect (! rig.engine.hasUnsavedChanges(), "looking at another track is no reason to ask on quitting");
        expect (rig.engine.save (file, warnings).wasOk(), "it should save again");
    }
    Rig rig;
    expect (rig.engine.open (file, warnings).wasOk(), "it should open");
    const auto view = rig.engine.view();
    expect (view.track == 3, "the selected track should be back");
    expect (view.pattern == 6, "the selected pattern should be back");
    expect (view.click, "the metronome should be back on");
    expect (! rig.engine.hasUnsavedChanges(), "an opened project has nothing to save");
    folder.deleteRecursively();
}

void namesProjectFiles()
{
    const auto folder = juce::File::getSpecialLocation (juce::File::tempDirectory);
    const auto name = [&folder] (const juce::String& typed)
    { return GrooveboxEngine::withExtension (folder.getChildFile (typed)).getFileName(); };
    expect (name ("beat") == "beat.yaml", "a name should get the extension");
    expect (name ("beat.yaml") == "beat.yaml", "a full name should stay");
    expect (name ("song.v2") == "song.v2.yaml", "a dot in a name should not cut it short");
}

/// A plugin that can refuse to save.
class StubbornPlugin final : public juce::AudioPluginInstance, public StateSource
{
public:
    bool canSave = true;
    bool saveState (juce::MemoryBlock& block) override
    {
        block.replaceAll ("good", 4);
        return canSave;
    }
    void getStateInformation (juce::MemoryBlock& block) override { saveState (block); }
    void setStateInformation (const void*, int) override {}
    void fillInPluginDescription (juce::PluginDescription& description) const override { description.name = getName(); }
    const juce::String getName() const override { return "Stubborn"; }
    void prepareToPlay (double, int) override {}
    void releaseResources() override {}
    void processBlock (juce::AudioBuffer<float>&, juce::MidiBuffer&) override {}
    using AudioProcessor::processBlock;
    double getTailLengthSeconds() const override { return 0.0; }
    bool acceptsMidi() const override { return false; }
    bool producesMidi() const override { return false; }
    juce::AudioProcessorEditor* createEditor() override { return nullptr; }
    bool hasEditor() const override { return false; }
    int getNumPrograms() override { return 1; }
    int getCurrentProgram() override { return 0; }
    void setCurrentProgram (int) override {}
    const juce::String getProgramName (int) override { return {}; }
    void changeProgramName (int, const juce::String&) override {}
};

void keepsTheLastSettingsOfAPluginThatFails()
{
    const auto folder = juce::File::createTempFile ("groovebox");
    folder.createDirectory();
    const auto file = folder.getChildFile ("beat.yaml");
    Rig rig;
    auto owned = std::make_unique<StubbornPlugin>();
    auto& plugin = *owned;
    rig.engine.chain (0).add (
        std::make_shared<ChainSlot> (PluginEntry { "Stubborn", "Test", "none", "1" }, std::move (owned)));
    juce::StringArray warnings;
    expect (rig.engine.save (file, warnings).wasOk() && warnings.isEmpty(), "it should save");
    const auto state = folder.getChildFile ("beat.plugins").findChildFiles (juce::File::findFiles, false)[0];
    plugin.canSave = false;
    expect (rig.engine.save (file, warnings).wasOk(), "the rest should still be saved");
    expect (warnings.size() == 1 && warnings[0].contains ("Stubborn"), "the plugin should be named");
    expect (state.loadFileAsString() == "good", "its last settings should stay");
    expect (rig.engine.hasUnsavedChanges(), "settings that could not be read may have changed");
    plugin.canSave = true;
    expect (! rig.engine.hasUnsavedChanges(), "nothing else changed");
    folder.deleteRecursively();
}

void sendsMidiAtItsTime()
{
    struct Sent
    {
        double time;
        int note;
    };
    std::vector<Sent> sent;
    sent.reserve (16);
    const auto start = juce::Time::getMillisecondCounterHiRes() + 20.0;
    {
        MidiSender sender ([&sent] (const juce::MidiMessage& message)
                           { sent.push_back ({ juce::Time::getMillisecondCounterHiRes(), message.getNoteNumber() }); });
        juce::MidiBuffer midi;
        midi.addEvent (juce::MidiMessage::noteOn (1, 60, 0.5f), 0);
        midi.addEvent (juce::MidiMessage::noteOn (1, 61, 0.5f), static_cast<int> (sampleRate * 0.05));
        midi.addEvent (juce::MidiMessage::noteOn (1, 62, 0.5f), static_cast<int> (sampleRate * 60.0));
        isAudioThread = true;
        allocations = 0;
        countAllocations = true;
        sender.add (midi, start, sampleRate);
        countAllocations = false;
        isAudioThread = false;
        expect (allocations.load() == 0, "adding messages should allocate nothing");
        juce::Thread::sleep (150);
        sender.sendAllNow ([&sent] { sent.push_back ({ 0.0, none }); });
    }
    expect (sent.size() == 4 && sent[0].note == 60 && sent[1].note == 61 && sent[2].note == 62 && sent[3].note == none,
            "messages should be sent in order, and the late one when all are sent at once");
    // Never early. How late depends on how busy the computer is.
    expect (sent[0].time >= start && sent[1].time >= start + 49.9, "messages should wait for their time");
}

void aBypassedEffectNeverSilencesItsTrack()
{
    Rig rig;
    rig.add (0, clapFile, true);
    const auto gain = rig.add (0, clapFile, false);
    gain->isBypassed = true;
    juce::MidiBuffer note;
    note.addEvent (juce::MidiMessage::noteOn (1, 60, 0.8f), 0);
    expect (rig.run (blockSize * 4, note).peak() > 0.01f, "the instrument should sound");
    gain->instance->suspendProcessing (true);
    expect (rig.run (blockSize).peak() > 0.01f, "an effect that is off and busy should change nothing");
    gain->isBypassed = false;
    expect (rig.run (blockSize).peak() < 1.0e-6f, "an effect that is on and busy has no sound to give");
}

void aNewProjectReleasesExternalSynths()
{
    Rig rig;
    rig.engine.newProject();
    int pedals = 0, bends = 0, ends = 0;
    for (const auto item : rig.run (blockSize).midi)
    {
        const auto message = item.getMessage();
        pedals += message.isSustainPedalOff() ? 1 : 0;
        bends += message.isPitchWheel() && message.getPitchWheelValue() == 0x2000 ? 1 : 0;
        ends += message.isAllNotesOff() ? 1 : 0;
    }
    expect (pedals == channelCount && bends == channelCount && ends == channelCount,
            "every channel should be released");
}

void processAllocatesNothing()
{
    Rig rig;
    rig.add (0, clapFile, true);
    const auto gain = rig.add (0, clapFile, false);
    rig.add (1, vst3File, true)->isBypassed = true;
    rig.add (1, clapFile, false)->isBypassed = true;
    rig.engine.chain (0).assign (0, 1, idOfFirst (*gain));
    rig.engine.command (Op::setClick, 0, 1.0);
    rig.engine.command (Op::toggleRecord);
    rig.engine.command (Op::play);
    juce::AudioBuffer<float> audio (2, blockSize);
    juce::MidiBuffer in, out;
    out.ensureSize (midiBytes);
    in.addEvent (juce::MidiMessage::noteOn (1, 60, 0.8f), 3);
    in.addEvent (juce::MidiMessage::controllerEvent (1, 74, 90), 7);
    in.addEvent (juce::MidiMessage::noteOff (1, 60), 100);
    rig.run (blockSize);
    isAudioThread = true;
    allocations = 0;
    countAllocations = true;
    for (int block = 0; block < loopFrames * 2 / blockSize; ++block)
    {
        out.clear();
        rig.engine.process (audio, in, out);
    }
    countAllocations = false;
    isAudioThread = false;
    expect (allocations.load() == 0, "the audio callback allocated " + juce::String (allocations.load()) + " times");
}

// ---- A screen ----

/// Collects what a keyboard state sends, as the devices do for the engine.
struct HeardKeys final : juce::MidiKeyboardState::Listener
{
    juce::MidiKeyboardState keys;
    juce::MidiBuffer midi;
    HeardKeys() { keys.addListener (this); }
    ~HeardKeys() override { keys.removeListener (this); }
    void handleNoteOn (juce::MidiKeyboardState*, int channel, int note, float velocity) override
    {
        midi.addEvent (juce::MidiMessage::noteOn (channel, note, velocity), midi.getNumEvents());
    }
    void handleNoteOff (juce::MidiKeyboardState*, int channel, int note, float velocity) override
    {
        midi.addEvent (juce::MidiMessage::noteOff (channel, note, velocity), midi.getNumEvents());
    }
};

/// The arguments of a call, as the browser hands them over.
juce::Array<juce::var> args (std::initializer_list<juce::var> values)
{
    return juce::Array<juce::var> (values.begin(), static_cast<int> (values.size()));
}

std::vector<int> endedNotes (const juce::MidiBuffer& midi)
{
    std::vector<int> ended;
    for (const auto item : midi)
        if (item.getMessage().isNoteOff())
            ended.push_back (item.getMessage().getNoteNumber());
    return ended;
}

void screenIsToldTheState()
{
    Rig rig;
    auto state = screen::state (rig.engine.view());
    expect (static_cast<int> (state[screen::versionKey]) == screen::version, "the state should say its version");
    expect (static_cast<int> (state[screen::trackKey]) == 1, "tracks should count from 1");
    expect (state[screen::playingKey].isBool() && ! static_cast<bool> (state[screen::playingKey]),
            "a stopped groovebox should say so");
    expect (! static_cast<bool> (state[screen::recordingKey]), "record should be off");
    rig.engine.command (Op::selectTrack, 2);
    rig.engine.command (Op::toggleRecord);
    rig.engine.command (Op::play);
    state = screen::state (rig.engine.view());
    expect (static_cast<int> (state[screen::trackKey]) == 3, "a screen that asks should be told the selected track");
    expect (static_cast<bool> (state[screen::playingKey]) && static_cast<bool> (state[screen::recordingKey]),
            "playing and recording should be reported");
}

void screenHearsOfChanges()
{
    Rig rig;
    screen::StateFeed feed;
    const auto first = feed.next (rig.engine.view());
    expect (first.has_value() && static_cast<int> ((*first)[screen::trackKey]) == 1, "a new screen should be told the state");
    expect (! feed.next (rig.engine.view()).has_value(), "an unchanged state should not be sent again");
    rig.engine.command (Op::selectTrack, 4);
    const auto changed = feed.next (rig.engine.view());
    expect (changed.has_value() && static_cast<int> ((*changed)[screen::trackKey]) == 5,
            "selecting another track should send a state naming it");
    rig.engine.command (Op::setTempo, 0, 90.0);
    expect (! feed.next (rig.engine.view()).has_value(), "a change the screen is not told about should send nothing");
}

void screenCallsAreChecked()
{
    HeardKeys heard;
    screen::NoteSession session (heard.keys);
    for (const auto& wrong : { args ({}), args ({36}), args ({200, 0.8}), args ({-1, 0.8}), args ({36.5, 0.8}),
                               args ({"36", 0.8}), args ({36, 0.0}), args ({36, 1.5}), args ({36, -0.2}),
                               args ({36, "loud"}), args ({36, 0.8, 7}) })
    {
        const auto answer = session.noteOn (wrong, 0.0);
        expect (answer.isString() && answer.toString().isNotEmpty(),
                "a wrong noteOn should be answered with what was wrong: " + juce::JSON::toString (juce::var (wrong), true));
    }
    for (const auto& wrong : { args ({}), args ({200}), args ({36.5}), args ({"36"}), args ({36, 7}) })
        expect (session.noteOff (wrong, 0.0).isString(),
                "a wrong noteOff should be answered with what was wrong: " + juce::JSON::toString (juce::var (wrong), true));
    expect (heard.midi.isEmpty(), "nothing should sound for a call that makes no sense");

    expect (session.noteOn (args ({ 36, 0.5 }), 0.0).isVoid(), "a taken call should be answered with nothing, as Trigger's host does");
    expect (session.noteOff (args ({ 36 }), 0.0).isVoid(), "and so should its end");
    expect (session.noteOff (args ({ 36 }), 0.0).isVoid(), "ending a note twice should not be an error");
    expect (heard.midi.getNumEvents() == 2, "one note should have started and ended once");
    const auto started = (*heard.midi.begin()).getMessage();
    expect (started.isNoteOn() && started.getNoteNumber() == 36 && started.getChannel() == screen::keyboardChannel
                && started.getVelocity() == 64,
            "velocity 0.5 on the on-screen keyboard's channel should be MIDI velocity 64, got "
                + juce::String (started.getVelocity()));
}

void quietScreensNotesEnd()
{
    HeardKeys heard;
    screen::NoteSession session (heard.keys);
    session.noteOn (args ({ 36, 0.8 }), 0.0);
    session.noteOn (args ({ 42, 0.8 }), 500.0);
    expect (! session.expire (500.0 + screen::noteLeaseMilliseconds - 1.0), "a screen heard from lately should keep its notes");
    expect (session.heartbeat (args ({}), 2400.0).isVoid(), "a heartbeat should be answered");
    expect (! session.expire (4300.0), "a heartbeat should keep the notes for another lease");
    heard.midi.clear();
    expect (session.expire (2400.0 + screen::noteLeaseMilliseconds), "a quiet screen's notes should end");
    expect (endedNotes (heard.midi) == std::vector<int> { 36, 42 }, "both held notes should end");
    heard.midi.clear();
    expect (! session.expire (99999.0) && heard.midi.isEmpty(), "and they should end once");
    session.heartbeat (args ({}), 100000.0);
    expect (! session.expire (200000.0), "a heartbeat with no note held should leave nothing to end");
}

void closingAScreenEndsItsNotes()
{
    HeardKeys heard;
    heard.keys.noteOn (screen::keyboardChannel, 60, 0.8f); // a key of the on-screen keyboard
    {
        screen::NoteSession session (heard.keys);
        session.noteOn (args ({ 36, 0.8 }), 0.0);
        session.noteOn (args ({ 42, 0.8 }), 0.0);
        heard.midi.clear();
        session.releaseAll();
        expect (endedNotes (heard.midi) == std::vector<int> { 36, 42 }, "every note a screen holds should end when it closes");
        heard.midi.clear();
        session.noteOn (args ({ 38, 0.8 }), 0.0);
    }
    expect (endedNotes (heard.midi) == std::vector<int> { 38 }, "a screen that goes away should end what it held");
    expect (heard.keys.isNoteOn (screen::keyboardChannel, 60), "a note the screen does not hold should still sound");

    // The same pitch as the held key: the screen cannot take it over, so it cannot end it either.
    heard.midi.clear();
    {
        screen::NoteSession session (heard.keys);
        const auto answer = session.noteOn (args ({ 60, 0.8 }), 0.0);
        expect (answer.isString() && answer.toString().isNotEmpty(), "a note something else holds should be refused, with the reason");
        expect (session.noteOff (args ({ 60 }), 0.0).isVoid(), "its end is answered");
        expect (! session.expire (screen::noteLeaseMilliseconds * 2.0), "and there is nothing of the screen's to expire");
    }
    expect (heard.midi.isEmpty() && heard.keys.isNoteOn (screen::keyboardChannel, 60),
            "the key's note should be neither struck again nor ended by the screen");
}

void padsArePlayedAndRecorded()
{
    HeardKeys heard;
    screen::NoteSession session (heard.keys);
    expect (session.noteOn (args ({ 36, 1.0 }), 0.0).isVoid(), "the hit should be taken");
    expect (session.noteOff (args ({ 36 }), 0.0).isVoid(), "the release should be taken");
    expect (heard.midi.getNumEvents() == 2, "a pad should start and end one note");

    Rig rig;
    rig.engine.command (Op::selectTrack, 1);
    rig.engine.command (Op::toggleRecord);
    rig.engine.command (Op::play);
    rig.run (stepFrames * 4);
    juce::MidiBuffer hit;
    for (const auto item : heard.midi)
        hit.addEvent (item.getMessage(), item.getMessage().isNoteOn() ? 10 : stepFrames / 2);
    const auto output = rig.run (stepFrames, hit);
    auto started = 0, ended = 0;
    for (const auto item : output.midi)
    {
        const auto message = item.getMessage();
        if (message.getNoteNumber() != 36 || message.getChannel() != 2)
            continue;
        started += message.isNoteOn() && message.getVelocity() == 127 ? 1 : 0;
        ended += message.isNoteOff() ? 1 : 0;
    }
    expect (started == 1 && ended == 1, "the pad's note should start and end on the selected track's channel");
    const auto step = rig.engine.view().steps[4];
    expect (step.notes == 1 && step.key == 36 && step.velocity == 127, "the hit should be stored on the playing step");
}

// ---- The panel ----

struct PanelRig : Rig
{
    juce::MidiKeyboardState keys;
    GrooveboxView view { engine, library, keys, { [] {}, [] {}, [] {}, [] {}, [] {}, [] {}, {} } };

    juce::Button& button (const juce::String& id)
    {
        auto* found = dynamic_cast<juce::Button*> (view.findChildWithID (id));
        expect (found != nullptr, "the panel should have " + id);
        return *found;
    }

    void click (const juce::String& id)
    {
        button (id).triggerClick();
        juce::MessageManager::getInstance()->runDispatchLoopUntil (20);
        view.refresh();
    }

    juce::Image picture() { return view.createComponentSnapshot (view.getLocalBounds()); }

    void save (const juce::String& name)
    {
        const auto file = evidence.getChildFile (name + ".png");
        file.deleteFile();
        juce::FileOutputStream stream (file);
        juce::PNGImageFormat().writeImageToStream (picture(), stream);
    }

    /// How a step button looks, to compare its lights.
    juce::Colour edgeOf (int index)
    {
        const auto bounds = button (GrooveboxView::stepId (index)).getBounds();
        return picture().getPixelAt (bounds.getCentreX(), bounds.getY() + 1);
    }
};

void programsABeat()
{
    PanelRig rig;
    rig.save ("empty");
    for (const auto step : { 0, 4, 8, 12 })
        rig.click (GrooveboxView::stepId (step));
    for (int step = 0; step < stepsPerPage; ++step)
        expect (rig.button (GrooveboxView::stepId (step)).getToggleState() == (step % 4 == 0),
                "only the clicked steps should be lit, but step " + juce::String (step + 1) + " is wrong");
    rig.click (GrooveboxView::stepId (12));
    expect (! rig.button (GrooveboxView::stepId (12)).getToggleState(), "a second click should turn a step off");

    const auto dark = rig.edgeOf (1);
    rig.click (GrooveboxView::playId);
    const auto output = rig.run (stepFrames + blockSize);
    rig.view.refresh();
    expect (rig.edgeOf (1) != dark, "a light should be on the playing step");
    expect (rig.edgeOf (2) == dark, "and only there");
    expect (framesOf (output.midi, &juce::MidiMessage::isNoteOn) == std::vector<int> { 0 }, "its note should play");
    rig.run (stepFrames);
    rig.view.refresh();
    expect (rig.edgeOf (1) == dark && rig.edgeOf (2) != dark, "the light should move on");
    rig.click (GrooveboxView::stopId);
    expect (! rig.engine.view().isPlaying, "stop should stop");

    rig.view.keyPressed (juce::KeyPress (juce::KeyPress::spaceKey));
    expect (rig.engine.view().isPlaying, "space should play");
    rig.click (GrooveboxView::patternId (3));
    expect (rig.engine.view().queued == 3 && rig.engine.view().pattern == 0, "the next pattern should wait");
    rig.click (GrooveboxView::trackId (5));
    expect (rig.engine.view().track == 5, "a click should select a track");
}

void buildsAndPlaysASong()
{
    PanelRig rig;
    const auto shown = [&rig]
    {
        const auto* label = dynamic_cast<juce::Label*> (rig.view.findChildWithID (GrooveboxView::arrangementId));
        expect (label != nullptr, "the panel should show the arrangement");
        return label->getText();
    };
    rig.click (GrooveboxView::stepId (0));
    rig.click (GrooveboxView::patternId (1));
    rig.click (GrooveboxView::addSectionId);
    rig.click (GrooveboxView::addSectionId);
    rig.click (GrooveboxView::patternId (4));
    rig.click (GrooveboxView::addSectionId);
    auto view = rig.engine.view();
    expect (view.sectionCount == 2 && view.sections[0].pattern == 1 && view.sections[0].repeats == 2
                && view.sections[1].pattern == 4 && view.sections[1].repeats == 1,
            "the arrangement should be pattern 2 twice, then pattern 5");
    expect (shown() == "2 x2   5", "the panel should show it, not " + shown());
    expect (rig.engine.hasUnsavedChanges(), "a new section is a change to save");

    const auto file = juce::File::createTempFile (".yaml");
    juce::StringArray warnings;
    expect (rig.engine.save (file, warnings).wasOk(), "it should save");
    expect (! rig.button (GrooveboxView::songId).getToggleState(), "the arrangement should start off");
    rig.click (GrooveboxView::songId);
    expect (rig.button (GrooveboxView::songId).getToggleState() && rig.engine.view().isFollowing, "SONG should turn it on");
    expect (! rig.engine.hasUnsavedChanges(), "turning it on is no reason to ask on quitting");
    expect (rig.engine.save (file, warnings).wasOk(), "it should save again");

    rig.click (GrooveboxView::playId);
    rig.run (stepFrames);
    rig.view.refresh();
    expect (rig.engine.view().pattern == 1 && shown() == "[2 x2]   5", "the first section should play and be marked, not " + shown());
    rig.save ("song");
    rig.run (loopFrames * 2);
    rig.view.refresh();
    expect (rig.engine.view().pattern == 4 && shown() == "2 x2   [5]", "the second section should follow, not " + shown());
    rig.run (loopFrames);
    rig.view.refresh();
    expect (! rig.engine.view().isPlaying && shown() == "2 x2   5", "playing should stop after the last section");

    rig.engine.command (Op::clearArrangement);
    rig.view.refresh();
    expect (shown().containsIgnoreCase ("add"), "an empty arrangement should say how to start one, not " + shown());
    expect (rig.engine.open (file, warnings).wasOk(), "it should open");
    rig.view.refresh();
    expect (shown() == "2 x2   5" && rig.engine.view().isFollowing, "the arrangement should be back, and on");
    file.deleteFile();
}

void showsPages()
{
    PanelRig rig;
    expect (! rig.button (GrooveboxView::pageId (1)).isEnabled(), "a short track has one page");
    rig.engine.command (Op::setLength, 32);
    rig.view.refresh();
    rig.click (GrooveboxView::pageId (1));
    rig.click (GrooveboxView::stepId (2));
    expect (rig.engine.view().steps[18].notes == 1, "the third button of the second page should be step 19");
    expect (rig.button (GrooveboxView::stepId (2)).getTitle().startsWith ("Step 19"), "and it should say so");
    rig.click (GrooveboxView::pageId (0));
    expect (! rig.button (GrooveboxView::stepId (2)).getToggleState(), "the first page should show its own steps");
}

void offersPadsOnlyWithAScreen()
{
    PanelRig without;
    expect (without.view.findChildWithID (GrooveboxView::padsId) == nullptr,
            "a build with no screen to show should have no Pads button");

    Rig rig;
    juce::MidiKeyboardState keys;
    auto opened = 0;
    GrooveboxActions actions { [] {}, [] {}, [] {}, [] {}, [] {}, [] {}, {} };
    actions.showPads = [&opened] { ++opened; };
    GrooveboxView view (rig.engine, rig.library, keys, std::move (actions));
    view.setSize (GrooveboxView::minimumWidth, GrooveboxView::minimumHeight);
    auto* pads = dynamic_cast<juce::Button*> (view.findChildWithID (GrooveboxView::padsId));
    expect (pads != nullptr, "the panel should have a Pads button when there is a screen to show");
    expect (view.getLocalBounds().contains (pads->getBounds()) && ! pads->getBounds().isEmpty(),
            "the Pads button should fit the smallest window");
    pads->triggerClick();
    juce::MessageManager::getInstance()->runDispatchLoopUntil (20);
    expect (opened == 1, "a click on Pads should open the pad screen");
}

void looksRight()
{
    PanelRig rig;
    rig.add (0, clapFile, true);
    const auto gain = rig.add (0, clapFile, false);
    rig.engine.chain (0).assign (1, 1, idOfFirst (*gain));
    for (const auto step : { 0, 3, 6, 8, 11, 14 })
        rig.engine.command (Op::toggleStep, step);
    rig.engine.command (Op::toggleMute, 3);
    rig.engine.command (Op::turnKnob, 0, 40.0);
    rig.engine.command (Op::editStep, 6);
    rig.engine.command (Op::turnKnob, 0, 110.0);
    rig.engine.command (Op::setStepVelocity, 0, 50.0);
    rig.engine.command (Op::play);
    rig.run (stepFrames * 2 + blockSize);
    rig.view.refresh();
    rig.save ("playing");
    rig.view.setSize (GrooveboxView::minimumWidth, GrooveboxView::minimumHeight);
    rig.save ("small");
    for (auto* child : rig.view.getChildren())
        if (child->isVisible() && child->getComponentID().isNotEmpty())
            expect (rig.view.getLocalBounds().contains (child->getBounds()) && ! child->getBounds().isEmpty(),
                    child->getComponentID() + " should fit the smallest window");
}
} // namespace

int main (int argc, char** argv)
{
    if (argc != 4)
    {
        std::cerr << "usage: dandrum-groovebox-test <plugin.clap> <instrument.vst3> <evidence folder>\n";
        return 2;
    }
    const juce::ScopedJuceInitialiser_GUI juceLibrary;
    clapFile = juce::File (argv[1]);
    vst3File = juce::File (argv[2]);
    evidence = juce::File (argv[3]);
    evidence.createDirectory();
    auto failures = 0;
    const auto run = [&failures] (const char* name, void (*test)())
    {
        try
        {
            test();
            std::cout << "ok   " << name << std::endl;
        }
        catch (const std::exception& error)
        {
            ++failures;
            std::cerr << "FAIL " << name << ": " << error.what() << std::endl;
        }
    };
    run ("sends MIDI for every track", sendsMidiForEveryTrack);
    run ("plays a CLAP instrument through a CLAP effect", playsClapInstrumentThroughClapEffect);
    run ("plays a VST3 instrument", playsVst3Instrument);
    run ("a bypass leaves no note sounding", bypassLeavesNoNoteSounding);
    run ("a missed block loses no note ends", missedBlocksLoseNoNoteEnds);
    run ("a knob moves a plugin parameter", knobMovesPluginParameter);
    run ("saves and opens projects", savesAndOpensProjects);
    run ("keeps missing plugins", keepsMissingPlugins);
    run ("opens projects written by hand", opensProjectsWrittenByHand);
    run ("saves changes to plugins that do not play", savesChangesToPluginsThatDoNotPlay);
    run ("keeps the last settings of a plugin that fails", keepsTheLastSettingsOfAPluginThatFails);
    run ("opens where it was saved", opensWhereItWasSaved);
    run ("names project files", namesProjectFiles);
    run ("sends MIDI at its time", sendsMidiAtItsTime);
    run ("a bypassed effect never silences its track", aBypassedEffectNeverSilencesItsTrack);
    run ("a new project releases external synths", aNewProjectReleasesExternalSynths);
    run ("the audio callback allocates nothing", processAllocatesNothing);
    run ("a screen is told the state", screenIsToldTheState);
    run ("a screen hears of changes", screenHearsOfChanges);
    run ("calls from a screen are checked", screenCallsAreChecked);
    run ("a quiet screen's notes end", quietScreensNotesEnd);
    run ("closing a screen ends its notes", closingAScreenEndsItsNotes);
    run ("pads are played and recorded", padsArePlayedAndRecorded);
    run ("programs a beat on the panel", programsABeat);
    run ("builds and plays a song on the panel", buildsAndPlaysASong);
    run ("shows pages of steps", showsPages);
    run ("offers pads only with a screen", offersPadsOnlyWithAScreen);
    run ("the panel fits its window", looksRight);
    return failures == 0 ? 0 : 1;
}
