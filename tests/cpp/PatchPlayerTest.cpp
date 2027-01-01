// Plays patches through the Patch Player's processor as a host would.
#include <algorithm>
#include <cmath>
#include <cstdlib>
#include <functional>
#include <iostream>
#include <new>
#include <optional>
#include <set>
#include <stdexcept>

#include <juce_audio_formats/juce_audio_formats.h>

#include "AllocationCounter.h"
#include "PatchPlayerProcessor.h"

namespace
{
using namespace patch_player;
using Kind = PatchPlayerProcessor::Kind;

constexpr double sampleRate = 48000.0;
constexpr int blockSize = 256;
constexpr int settledBlocks = 4; // longer than the 10 ms glide

// `level` multiplies the input; its value is also the control output `copy`.
const juce::String levelPatch = R"(metadata: { name: Level }
ports:
  - { name: in, direction: input, signal: audio, channels: 2, maps_to: amp.audio_in }
  - { name: level, direction: input, signal: control, channels: 1, default: 0.5, min: 0, max: 2, maps_to: [amp.gain, watch.offset] }
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: amp.audio_out }
  - { name: copy, direction: output, signal: control, channels: 1, maps_from: watch.value }
modules:
  - { id: amp, type: gain, static: { channels: 2 } }
  - { id: watch, type: curve_mapper }
connections: []
)";

// The track plus the sidechain, each with its own gain.
const juce::String sidechainPatch = R"(ports:
  - { name: key, direction: input, signal: audio, channels: 1, maps_to: b.audio_in }
  - { name: track, direction: input, signal: audio, channels: 1, maps_to: a.audio_in }
  - { name: left, direction: output, signal: audio, channels: 1, maps_from: a.audio_out }
  - { name: right, direction: output, signal: audio, channels: 1, maps_from: b.audio_out }
modules:
  - { id: a, type: gain }
  - { id: b, type: gain }
connections: []
)";

const juce::String impulsePatch = R"(metadata: { name: Space }
ports:
  - { name: in, direction: input, signal: audio, channels: 1, maps_to: space.audio_in }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: space.audio_out }
modules:
  - { id: space, type: convolution, static: { channels: 1, impulse_response: { kind: impulse_response, path: impulse.wav } } }
connections: []
)";

void require (bool condition, const juce::String& reason)
{
    if (! condition)
        throw std::runtime_error (reason.toStdString());
}

void requireNear (float actual, float expected, const juce::String& reason, float tolerance = 1.0e-5f)
{
    require (std::abs (actual - expected) <= tolerance,
             reason + ": expected " + juce::String (expected, 6) + ", got " + juce::String (actual, 6));
}

struct Folder
{
    Folder() { directory.createDirectory(); }
    ~Folder() { directory.deleteRecursively(); }
    juce::File write (const juce::String& name, const juce::String& text) const
    {
        const auto file = directory.getChildFile (name);
        file.replaceWithText (text, false, false, "\n");
        return file;
    }
    const juce::File directory = juce::File::getSpecialLocation (juce::File::tempDirectory)
                                     .getNonexistentChildFile ("patch-player-test", {});
};

/// A processor with all its buses on: main in 0-1, sidechain 2-3, main out 0-1, aux 2-7.
struct Host
{
    explicit Host (Kind kind = Kind::effect, int preparedBlock = blockSize) : Host (kind, std::nullopt, preparedBlock) {}
    Host (Kind kind, PatchPlayerProcessor::Product product) : Host (kind, std::optional (std::move (product)), blockSize) {}

    Host (Kind kind, std::optional<PatchPlayerProcessor::Product> product, int preparedBlock)
        : processor (kind, std::move (product))
    {
        processor.enableAllBuses();
        processor.setRateAndBufferSizeDetails (sampleRate, preparedBlock);
        processor.prepareToPlay (sampleRate, preparedBlock);
    }

    juce::AudioBuffer<float>& play (float track = 0.0f, float sidechain = 0.0f, int frames = blockSize)
    {
        buffer.setSize (juce::jmax (processor.getTotalNumInputChannels(), processor.getTotalNumOutputChannels()),
                        frames);
        buffer.clear();
        for (int channel = 0; channel < 4; ++channel)
            juce::FloatVectorOperations::fill (buffer.getWritePointer (channel), channel < 2 ? track : sidechain, frames);
        processor.processBlock (buffer, midi);
        midiOut = midi;
        midi.clear();
        return buffer;
    }

    float settled (float track = 0.0f, float sidechain = 0.0f, int channel = 0)
    {
        for (int block = 1; block < settledBlocks; ++block)
            play (track, sidechain);
        return play (track, sidechain).getSample (channel, blockSize - 1);
    }

    float peak (int blocks)
    {
        auto result = 0.0f;
        for (int block = 0; block < blocks; ++block)
            result = juce::jmax (result, play().getMagnitude (0, 0, blockSize));
        return result;
    }

    void send (const juce::MidiMessage& message, int frame = 0) { midi.addEvent (message, frame); }

    PatchPlayerProcessor processor;
    juce::AudioBuffer<float> buffer;
    juce::MidiBuffer midi, midiOut;
};

ControlSource sourceOf (const PatchPlayerProcessor& processor, const juce::String& name)
{
    for (const auto& port : processor.surface().controlInputs)
        if (port.name == name)
            return port.source;
    throw std::runtime_error ("no control input " + name.toStdString());
}

void knobDrivesAControlInput()
{
    const Folder folder;
    Host host;
    require (host.processor.openFile (folder.write ("level.yaml", levelPatch)), host.processor.errorText());
    require (sourceOf (host.processor, "level") == ControlSource::knob (0), "the first control takes the first knob");
    requireNear (host.settled (0.5f), 0.25f, "the knob starts at the port's default of 0.5");
    auto& knob = host.processor.knob (0);
    require (knob.getName (100) == "level", "the knob is named after its port, got " + knob.getName (100));
    require (knob.getText (0.75f, 0) == "1.500", "the knob shows the port's value, got " + knob.getText (0.75f, 0));
    requireNear (knob.getValueForText ("1.5"), 0.75f, "typing a value sets it");

    knob.setValueNotifyingHost (0.75f);
    const auto first = host.play (0.5f).getSample (0, 0);
    require (first > 0.25f && first < 0.3f, "a knob move glides instead of clicking, got " + juce::String (first));
    requireNear (host.settled (0.5f), 0.75f, "a knob at 0.75 of 0..2 multiplies by 1.5");
    requireNear (host.processor.controlOutputValue (0), 1.5f, "the control output shows the value");
}

void knobsKeepDefaultsAndSpreadWideRanges()
{
    Host host (Kind::instrument);
    host.settled();
    const auto ports = host.processor.surface().controlInputs;
    const std::map<juce::String, float> defaults { { "cutoff", 0.45f }, { "attack_ms", 5.0f }, { "decay_ms", 300.0f } };
    for (std::size_t index = 0; index < ports.size(); ++index)
        if (const auto found = defaults.find (ports[index].name); found != defaults.end())
            requireNear (host.processor.controlInputValue (index), found->second,
                         "a knob starts exactly at the default of " + found->first, found->second * 1.0e-4f);

    const Folder folder;
    host.processor.openFile (folder.write ("wide.yaml", levelPatch.replace ("min: 0, max: 2", "min: 0.01, max: 100")));
    const juce::AudioProcessorParameter& hostView = host.processor.knob (0);
    requireNear (hostView.getDefaultValue(), host.processor.knob (0).get(),
                 "the host resets a knob to its port's default");
    host.processor.knob (0).setValueNotifyingHost (0.5f);
    host.settled();
    requireNear (host.processor.controlInputValue (0), 1.0f, "half way through 0.01 to 100 is 1");
    require (host.processor.knob (0).getText (0.75f, 0) == "10.000", "and the knob shows the same scale, got "
                                                                        + host.processor.knob (0).getText (0.75f, 0));
    requireNear (host.processor.knob (0).getValueForText ("10"), 0.75f, "both ways");
}

void midiDrivesAControlInput()
{
    const Folder folder;
    Host host;
    host.processor.openFile (folder.write ("level.yaml", levelPatch));
    host.processor.bindControlInput ("level", ControlSource::controller (74));
    require (host.processor.knob (0).getName (100).contains ("unused"), "an unbound knob says so");
    requireNear (host.settled (0.5f), 0.25f, "the default holds until a controller arrives");

    host.send (juce::MidiMessage::controllerEvent (3, 74, 127), 100);
    const auto& block = host.play (0.5f);
    requireNear (block.getSample (0, 99), 0.25f, "nothing changes before the message");
    require (block.getSample (0, 101) > 0.25f, "the change starts at the message");
    requireNear (host.settled (0.5f), 1.0f, "controller 127 is the top of the range");
    require (host.processor.lastController().number == 74, "MIDI learn sees the controller");
    host.send (juce::MidiMessage::controllerEvent (1, 73, 0));
    requireNear (host.settled (0.5f), 1.0f, "another controller changes nothing");

    host.processor.bindControlInput ("level", { ControlSource::Kind::pitchBend, 0 });
    host.send (juce::MidiMessage::pitchWheel (1, 8192));
    requireNear (host.settled (0.5f), 0.5f, "a centred wheel is the middle of the range");
    host.send (juce::MidiMessage::pitchWheel (1, 16383));
    requireNear (host.settled (0.5f), 1.0f, "a raised wheel is the top");
    host.processor.bindControlInput ("level", { ControlSource::Kind::pressure, 0 });
    host.send (juce::MidiMessage::channelPressureChange (1, 0));
    requireNear (host.settled (0.5f), 0.0f, "no pressure is the bottom");
    host.processor.bindControlInput ("level", {});
    requireNear (host.settled (0.5f), 0.25f, "an unbound control returns to its default");
}

/// `level` frame by frame: the patch multiplies an input of 1 by it.
std::vector<float> levels (Host& host, int frames, int blockFrames = blockSize)
{
    std::vector<float> result;
    for (int left = frames; left > 0; left -= blockFrames)
    {
        const auto size = juce::jmin (left, blockFrames);
        const auto* samples = host.play (1.0f, 0.0f, size).getReadPointer (0);
        result.insert (result.end(), samples, samples + size);
    }
    return result;
}

constexpr int glideFrames = 480; // 10 ms

void requireGlide (const std::vector<float>& values, int start, float from, float to, const juce::String& reason)
{
    for (int frame = 0; frame < glideFrames; ++frame)
        requireNear (values[static_cast<std::size_t> (start + frame)],
                     from + (to - from) * static_cast<float> (frame + 1) / glideFrames,
                     reason + ", frame " + juce::String (frame) + " of the glide", 1.0e-4f);
}

void aControlGlidesEvenlyFromTheFrameItMoves()
{
    const Folder folder;
    Host host;
    host.processor.openFile (folder.write ("level.yaml", levelPatch));
    for (const auto value : levels (host, blockSize))
        requireNear (value, 0.5f, "a patch starts at its settings and does not glide to them");

    host.processor.knob (0).setValueNotifyingHost (0.75f);
    auto values = levels (host, 1000);
    requireGlide (values, 0, 0.5f, 1.5f, "a knob moves from the start of a block");
    requireNear (values[999], 1.5f, "and stays where it was put");

    host.processor.bindControlInput ("level", ControlSource::controller (74));
    requireNear (levels (host, 1000).back(), 0.5f, "a controller that has not arrived leaves the default");
    host.send (juce::MidiMessage::controllerEvent (1, 74, 127), 300);
    values = levels (host, 1000, 1000);
    requireNear (values[299], 0.5f, "a controller changes nothing before its frame");
    requireGlide (values, 300, 0.5f, 2.0f, "a controller moves from its frame");

    host.send (juce::MidiMessage::controllerEvent (1, 74, 0), 100);
    host.send (juce::MidiMessage::controllerEvent (1, 74, 127), 340);
    values = levels (host, 1000, 1000);
    requireNear (values[339], 1.0f, "half way down", 1.0e-4f);
    requireGlide (values, 340, 1.0f, 2.0f, "the next message in a block turns it round from where it is");
}

/// A host playing `levelPatch`, settled at the default of 0.5 or at 0.
struct LevelHost : Host
{
    explicit LevelHost (bool isAtZero = false, int preparedBlock = blockSize) : Host (Kind::effect, preparedBlock)
    {
        processor.openFile (folder.write ("level.yaml", levelPatch));
        if (isAtZero)
            processor.knob (0).setValueNotifyingHost (0.0f);
        levels (*this, 1000);
    }
    void set (float value, int frame, int rampFrames = 0)
    {
        require (processor.setControlAt ("level", value, frame, rampFrames), "the control is set");
    }
    const Folder folder;
};

void aControlSetFromAFrameGlidesThere()
{
    LevelHost host;
    host.set (1.5f, 300);
    auto values = levels (host, 512, 512);
    for (int frame = 0; frame < 300; ++frame)
        requireNear (values[static_cast<std::size_t> (frame)], 0.5f, "the old value holds up to the frame before");
    const auto rest = levels (host, 1000);
    values.insert (values.end(), rest.begin(), rest.end());
    requireGlide (values, 300, 0.5f, 1.5f, "it glides as a knob does");
    requireNear (values[300 + glideFrames - 1], 1.5f, "and is there within 10 ms");
    requireNear (levels (host, 48000).back(), 1.5f, "it stays there while the knob rests");

    host.set (0.0f, 100);
    host.set (1.0f, 340);
    values = levels (host, 1000, 1000);
    requireNear (values[339], 0.75f, "half way down", 1.0e-4f);
    requireGlide (values, 340, 0.75f, 1.0f, "a second change in the block goes on from there");
}

void aControlRampsEvenlyAcrossBlocks()
{
    for (const auto block : { 64, 256, 511, 4096 })
    {
        LevelHost host (true);
        host.set (1.0f, 0, 48000);
        const auto values = levels (host, 50000, block);
        auto furthest = 0.0f;
        for (int frame = 0; frame <= 48000; ++frame)
            furthest = juce::jmax (furthest, std::abs (values[static_cast<std::size_t> (frame)]
                                                       - static_cast<float> (frame) / 48000.0f));
        requireNear (furthest, 0.0f, "every frame is on the line in blocks of " + juce::String (block), 1.0e-6f);
        requireNear (values[24000], 0.5f, "half way");
        requireNear (values[49999], 1.0f, "it stays at the end of the ramp");
        requireNear (host.processor.controlInputValue (0), 1.0f, "which a screen is shown");
    }
}

void aRampGoesOnFromWhereTheControlIs()
{
    LevelHost host (true);
    host.set (1.0f, 0, 1000);
    host.set (1.0f, 500, 2000); // as when the tempo falls on the way
    auto values = levels (host, 3000, 256);
    requireNear (values[500], 0.5f, "half way");
    requireNear (values[1500], 0.75f, "a new ramp takes its own time from there");
    requireNear (values[2500], 1.0f, "to its end");

    host.set (0.0f, 0, 1000);
    host.set (2.0f, 500);
    values = levels (host, 2000, 256);
    requireGlide (values, 500, 0.5f, 2.0f, "a plain change ends a ramp and glides from it");

    host.set (0.0f, 0);
    host.set (1.0f, 240, 1000);
    values = levels (host, 2000, 256);
    requireNear (values[240], 1.0f, "a ramp takes over from a glide without a click", 1.0e-4f);
    requireNear (values[740], 0.5f, "and is a line from where the glide was going");
    requireNear (values[1999], 1.0f, "to its own value");
}

void aRampStartsWhereAJumpOnItsFrameGoes()
{
    LevelHost host;
    host.set (2.0f, 0);
    levels (host, 1000);
    host.set (0.0f, 300);
    host.set (1.0f, 300, 4800); // as at the end of a loop: shut at once, then open slowly
    auto values = levels (host, 6000, 256);
    requireNear (values[299], 2.0f, "nothing moves before the frame");
    for (int frame = 300; frame < 6000; ++frame)
        requireNear (values[static_cast<std::size_t> (frame)], values[static_cast<std::size_t> (frame - 1)], "no click at " + juce::String (frame), 0.005f);
    for (const auto frame : { 300 + glideFrames, 1500, 2700, 4000 })
        requireNear (values[static_cast<std::size_t> (frame)], static_cast<float> (frame - 300) / 4800.0f, "on the line from the jump's value");
    requireNear (values[5999], 1.0f, "to the ramp's own");

    host.set (2.0f, 0);
    levels (host, 1000);
    host.set (0.0f, 0);
    host.set (2.0f, 0, 100); // over before the jump would be
    values = levels (host, 1000, 256);
    for (const auto value : values)
        require (value >= 0.0f && value <= 2.0f, "it stays within the control's range: " + juce::String (value));
    requireNear (values.back(), 2.0f, "and gets there");

    host.set (0.0f, 0);
    host.set (2.0f, 0, 4800);
    require (host.processor.endRampAt ("level", 200), "the ramp is ended on the way to its line");
    requireNear (levels (host, 2000, 256).back(), 200.0f / 4800.0f * 2.0f, "it settles where the line was");
}

void aRampEndsWhereItIs()
{
    for (const auto block : { 64, 511, 4096 })
    {
        LevelHost host (true);
        host.set (1.0f, 0, 48000);
        require (host.processor.endRampAt ("level", 24000), "the ramp is ended");
        const auto values = levels (host, 50000, block);
        requireNear (values[23999], 23999.0f / 48000.0f, "it moves up to the frame before", 1.0e-6f);
        for (const auto frame : { 24000, 24001, 48000, 49999 })
            requireNear (values[static_cast<std::size_t> (frame)], 0.5f, "then it stays", 1.0e-6f);
    }

    LevelHost host;
    host.set (1.5f, 0);
    require (host.processor.endRampAt ("level", 100), "a control that does not ramp can be told so too");
    requireGlide (levels (host, 1000), 0, 0.5f, 1.5f, "but a glide goes on to its end");
    require (! host.processor.endRampAt ("levle", 0), "an unknown control is refused");
    require (! host.processor.endRampAt ("level", -1), "so is a frame before the block");
}

void aKnobTakesAControlBack()
{
    LevelHost host;
    host.set (2.0f, 0);
    requireNear (levels (host, 1000).back(), 2.0f, "the control is set");
    host.processor.knob (0).setValueNotifyingHost (0.1f);
    requireGlide (levels (host, 1000), 0, 2.0f, 0.2f, "a knob that is turned takes it back");

    host.set (2.0f, 0, 2000);
    levels (host, 1024);
    host.processor.knob (0).setValueNotifyingHost (0.5f);
    const auto values = levels (host, 2000);
    requireNear (values[glideFrames], 1.0f, "also out of a ramp, which does not go on");
    requireNear (values.back(), 1.0f, "afterwards");

    host.set (2.0f, 100);
    host.processor.knob (0).setValueNotifyingHost (0.0f);
    requireNear (levels (host, 1000).back(), 2.0f, "the last to move wins: here the change, later in the block");
}

void aMidiControllerTakesAControlBack()
{
    LevelHost host;
    host.processor.bindControlInput ("level", ControlSource::controller (74));
    host.send (juce::MidiMessage::controllerEvent (1, 74, 0));
    levels (host, 1000);
    host.set (2.0f, 100);
    host.send (juce::MidiMessage::controllerEvent (1, 74, 0), 340);
    auto values = levels (host, 1000, 1000);
    requireNear (values[339], 1.0f, "set half way", 1.0e-4f);
    requireGlide (values, 340, 1.0f, 0.0f, "a message takes it back from its frame, though its value is the old one");
    requireNear (levels (host, 1000).back(), 0.0f, "for good");

    host.send (juce::MidiMessage::controllerEvent (1, 74, 0), 100);
    host.set (1.0f, 340);
    requireNear (levels (host, 1000, 1000).back(), 1.0f, "a change after the message wins");
    host.set (2.0f, 50);
    host.send (juce::MidiMessage::controllerEvent (1, 73, 0), 60);
    requireNear (levels (host, 1000, 1000).back(), 2.0f, "another controller takes nothing back");
}

void aControlThatCannotBeSetIsRefused()
{
    const Folder folder;
    Host host;
    host.processor.openFile (folder.write (
        "two.yaml", levelPatch.replace ("  - { name: master", "  - { name: bias, direction: input, signal: control, "
                                                              "channels: 1, default: 0, maps_to: watch.bias }\n"
                                                              "  - { name: master")));
    require (host.processor.controlError ("level", 2.0f).isEmpty(), "the end of the range is in it");
    const auto unknown = host.processor.controlError ("levle", 1.0f);
    require (unknown.contains ("\"levle\"") && unknown.contains ("level, bias"),
             "the message names the control and lists those there are: " + unknown);
    for (const auto value : { -0.1f, 2.1f, std::nanf ("") })
    {
        const auto outside = host.processor.controlError ("level", value);
        require (outside.contains ("\"level\"") && outside.contains ("0.000 to 2.000"),
                 "the message names the control and its range: " + outside);
        require (! host.processor.setControlAt ("level", value, 0), "a value outside the range is refused");
    }
    require (! host.processor.setControlAt ("levle", 1.0f, 0), "an unknown control is refused");
    require (! host.processor.setControlAt ("level", 1.0f, -1), "so is a frame before the block");
    require (! host.processor.setControlAt ("level", 1.0f, 0, -1), "and a ramp of less than nothing");
    for (const auto value : levels (host, 1000))
        requireNear (value, 0.5f, "nothing changes");

    Host silent (Kind::effect, PatchPlayerProcessor::Product { "Broken", "modules: [" });
    require (silent.processor.controlError ("level", 1.0f).contains ("no patch"), "without a patch there is nothing to set");
    require (! silent.processor.setControlAt ("level", 1.0f, 0), "nor is anything set");
}

void changesWaitForTheirFrame()
{
    // The engine renders 32 frames at a time here, and the host asks for more and for less.
    LevelHost host (true, 32);
    host.set (1.0f, 200);
    auto values = levels (host, 1000, 1000);
    requireNear (values[199], 0.0f, "a change in a later part waits for its frame");
    requireGlide (values, 200, 0.0f, 1.0f, "and keeps it");
    host.set (2.0f, 700);
    host.set (0.0f, 90); // not in order
    values = levels (host, 2000, 64);
    requireNear (values[89], 1.0f, "a change past the end of a block waits for the block it is in");
    requireGlide (values, 90, 1.0f, 0.0f, "the earlier frame comes first, in whatever order they were set");
    requireGlide (values, 700, 0.0f, 2.0f, "then the later one");
}

void aBlockHoldsSoManyChanges()
{
    LevelHost host (true);
    for (int index = 0; index < LivePatch::controlEventCapacity; ++index)
        host.set (1.0f, 0);
    require (! host.processor.setControlAt ("level", 2.0f, 0), "a change that does not fit is refused");
    requireNear (levels (host, 1000).back(), 1.0f, "those that fit happen");
    host.set (2.0f, 0);
    requireNear (levels (host, 1000).back(), 2.0f, "and there is room again in the next block");
}

void controlOutputSendsMidi()
{
    const Folder folder;
    Host host;
    host.processor.openFile (folder.write ("level.yaml", levelPatch));
    host.settled();
    require (host.midiOut.isEmpty(), "nothing is sent until an output is bound");
    host.processor.bindControlOutput ("copy", 20);
    host.play();
    require (host.midiOut.getNumEvents() == 1, "binding an output sends its value");
    const auto message = (*host.midiOut.begin()).getMessage();
    require (message.isControllerOfType (20) && message.getControllerValue() == 64,
             "0.5 is controller value 64, got " + message.getDescription());
    host.play();
    require (host.midiOut.isEmpty(), "an unchanged value is not sent again");

    host.processor.knob (0).setValueNotifyingHost (1.0f);
    host.play (0.0f, 0.0f, 480 * 2);
    auto last = 64, events = 0;
    for (const auto metadata : host.midiOut)
    {
        const auto value = metadata.getMessage().getControllerValue();
        require (value > last, "a rise is sent in steps within the block, got " + juce::String (value));
        last = value;
        ++events;
    }
    require (events > 2 && last == 127, "up to controller value 127, the limit for 2.0");
}

void audioPortsReachHostBuses()
{
    const Folder folder;
    Host host;
    host.processor.openFile (folder.write ("sidechain.yaml", sidechainPatch.replace ("name: key", "name: sidechain")));
    requireNear (host.settled (0.25f, -0.5f, 0), 0.25f, "the port `track` reads the main input");
    requireNear (host.play (0.25f, -0.5f).getSample (1, 0), -0.5f, "the port `sidechain` reads the sidechain");
    host.processor.bindAudioInput ("track", AudioSource::sidechain);
    host.processor.bindAudioInput ("sidechain", AudioSource::none);
    requireNear (host.settled (0.25f, -0.5f, 0), -0.5f, "an input can be moved to the sidechain");
    requireNear (host.play (0.25f, -0.5f).getSample (1, 0), 0.0f, "and another to silence");
    host.processor.bindAudioOutput ("left", static_cast<AudioTarget> (static_cast<int> (AudioTarget::firstAux) + 1));
    const auto& block = host.play (0.25f, -0.5f);
    requireNear (block.getSample (0, 0), 0.0f, "a moved output leaves the main bus");
    requireNear (block.getSample (4, 0), -0.5f, "and reaches the second aux bus on the left");
    requireNear (block.getSample (5, 0), -0.5f, "and on the right");
}

void notesPlayTheStarter()
{
    Host host (Kind::instrument);
    require (host.peak (10) <= 0.0f, "the synth is silent before a note");
    host.send (juce::MidiMessage::noteOn (1, 60, 0.8f), 30);
    const auto& block = host.play();
    require (block.getMagnitude (0, 0, 30) <= 0.0f, "the note does not start early");
    require (host.peak (20) > 0.02f, "the note sounds");
    host.send (juce::MidiMessage::noteOff (1, 60));
    host.peak (400);
    require (host.peak (10) < 1.0e-4f, "its note off releases it");
    host.send (juce::MidiMessage::noteOn (1, 60, 0.8f));
    require (host.peak (20) > 0.02f, "it sounds again");
    host.send (juce::MidiMessage::allNotesOff (1));
    host.peak (400);
    require (host.peak (10) < 1.0e-4f, "all notes off releases it");
    host.send (juce::MidiMessage::noteOn (1, 60, 0.8f));
    host.peak (10);
    host.send (juce::MidiMessage::allSoundOff (1));
    require (host.peak (10) <= 0.0f, "all sound off cuts it at once");
    host.send (juce::MidiMessage::noteOn (1, 60, 0.8f));
    host.peak (10);
    host.processor.reset();
    require (host.peak (10) <= 0.0f, "a host reset cuts it too");
}

/// The blocks of `host` as one run of the left channel's samples.
std::vector<float> rendered (Host& host, int blocks)
{
    std::vector<float> samples;
    for (int block = 0; block < blocks; ++block)
    {
        const auto& buffer = host.play();
        samples.insert (samples.end(), buffer.getReadPointer (0), buffer.getReadPointer (0) + blockSize);
    }
    return samples;
}

void aScreenNotePlaysAsAMidiNoteDoes()
{
    Host screen (Kind::instrument), midi (Kind::instrument);
    const auto bothPlay = [&] (int blocks, const juce::String& when)
    {
        const auto fromScreen = rendered (screen, blocks);
        const auto fromMidi = rendered (midi, blocks);
        require (fromScreen == fromMidi, when + ": a note from a screen sounds sample for sample as the same MIDI note");
        return juce::FloatVectorOperations::findMinAndMax (fromScreen.data(), fromScreen.size());
    };
    const auto loudest = [] (juce::Range<float> range) { return juce::jmax (-range.getStart(), range.getEnd()); };

    screen.processor.playScreenNote (60, 0.8f);
    midi.send (juce::MidiMessage::noteOn (1, 60, 0.8f));
    require (loudest (bothPlay (20, "held")) > 0.02f, "the note sounds");

    screen.processor.playScreenNote (60, 0.0f);
    midi.send (juce::MidiMessage::noteOff (1, 60));
    bothPlay (400, "released");
    require (loudest (bothPlay (10, "after the release")) < 1.0e-4f, "a velocity of 0 ends the note");

    // Ended and struck again between two blocks: the audio callback sees one change and plays both.
    screen.processor.playScreenNote (64, 0.5f);
    midi.send (juce::MidiMessage::noteOn (1, 64, 0.5f));
    bothPlay (10, "second note");
    screen.processor.playScreenNote (64, 0.0f);
    screen.processor.playScreenNote (64, 1.0f);
    midi.send (juce::MidiMessage::noteOff (1, 64));
    midi.send (juce::MidiMessage::noteOn (1, 64, 1.0f));
    require (loudest (bothPlay (20, "struck again")) > 0.02f, "a note struck again between two blocks starts again");

    // A screen's note and the host's MIDI in one block: both are heard, in the order MIDI then screen would give.
    Host mixed (Kind::instrument), both (Kind::instrument);
    mixed.processor.playScreenNote (60, 0.8f);
    mixed.send (juce::MidiMessage::noteOn (1, 67, 0.8f), 5);
    both.send (juce::MidiMessage::noteOn (1, 60, 0.8f));
    both.send (juce::MidiMessage::noteOn (1, 67, 0.8f), 5);
    require (rendered (mixed, 20) == rendered (both, 20), "a screen's note starts its block, and the host's MIDI keeps its place");
}

void effectStarterFiltersItsInput()
{
    Host host (Kind::effect);
    require (host.peak (10) <= 0.0f, "the effect is silent without input");
    require (host.settled (0.25f) > 0.05f, "the input comes through");
}

void editsReloadAndKeepBindings()
{
    const Folder folder;
    Host host;
    const auto file = folder.write ("level.yaml", levelPatch);
    host.processor.openFile (file);
    host.processor.bindControlInput ("level", ControlSource::knob (4));
    host.processor.knob (4).setValueNotifyingHost (1.0f);
    requireNear (host.settled (0.5f), 1.0f, "the bound knob is used");

    const auto edit = [&] (const juce::String& text)
    {
        file.replaceWithText (text, false, false, "\n");
        for (int poll = 0; poll < InstrumentFileWatcher::kStableChecksRequired; ++poll)
            host.processor.pollFile();
    };
    edit (levelPatch.replace ("type: gain", "type: gian"));
    require (host.processor.errorText().contains ("gian"), "the error names the mistake: " + host.processor.errorText());
    requireNear (host.settled (0.5f), 1.0f, "the last good version plays on");
    host.processor.prepareToPlay (sampleRate, blockSize);
    requireNear (host.settled (0.5f), 1.0f, "also after the host prepares again");
    require (host.processor.errorText().contains ("gian"), "and the error stays while the file is broken");

    edit (levelPatch.replace ("max: 2", "max: 4")
              .replace ("  - { name: master", "  - { name: extra, direction: input, signal: control, channels: 1, "
                                              "default: 0.25, maps_to: watch.bias }\n  - { name: master"));
    require (host.processor.errorText().isEmpty(), "a corrected file clears it: " + host.processor.errorText());
    require (sourceOf (host.processor, "level") == ControlSource::knob (4), "the binding is kept");
    requireNear (host.settled (0.5f), 2.0f, "with the new range");
    require (sourceOf (host.processor, "extra") == ControlSource::knob (0), "a new port takes a free knob");
    requireNear (host.processor.knob (0).get(), 0.25f, "at its default");

    host.processor.setAutoReload (false);
    edit (levelPatch);
    requireNear (host.settled (0.5f), 2.0f, "nothing reloads while it is off");
    require (host.processor.reload(), "but Reload does");
    requireNear (host.settled (0.5f), 1.0f, "with the file's range");
}

void aFileThatFailsToOpenLoadsOnceCorrected()
{
    const Folder folder;
    Host host;
    const auto before = host.processor.surface().patchName;
    const auto file = folder.write ("new.yaml", "ports: [");
    require (! host.processor.openFile (file), "a broken file does not open");
    require (host.processor.surface().patchName == before, "the current patch stays");
    file.replaceWithText (levelPatch);
    for (int poll = 0; poll < InstrumentFileWatcher::kStableChecksRequired; ++poll)
        host.processor.pollFile();
    require (host.processor.surface().patchName == "Level", "correcting the file loads it");
    require (! host.processor.openFile (folder.directory.getChildFile ("missing.yaml")), "a missing file does not open");
    require (host.processor.errorText().contains ("missing.yaml"), "and the error names it");
}

void aFailedOpenLeavesTheCurrentFileFollowed()
{
    const Folder folder;
    Host host;
    const auto poll = [&]
    {
        for (int count = 0; count < InstrumentFileWatcher::kStableChecksRequired; ++count)
            host.processor.pollFile();
    };
    const auto current = folder.write ("current.yaml", levelPatch);
    const auto broken = folder.write ("broken.yaml", "ports: [");
    host.processor.openFile (current);
    host.processor.openFile (broken);
    require (host.processor.errorText().startsWith ("broken.yaml"), "the error names the file that failed");
    folder.write ("current.yaml", levelPatch.replace ("name: Level", "name: Edited"));
    require (! host.processor.reload(), "Reload tries the broken file again");
    require (host.processor.surface().patchName == "Edited", "and still reloads the one that plays");
    require (host.processor.errorText().startsWith ("broken.yaml"), "without hiding the error");
    folder.write ("current.yaml", levelPatch.replace ("name: Level", "name: Again"));
    poll();
    require (host.processor.surface().patchName == "Again", "saving the playing file reloads it");
    require (host.processor.errorText().isEmpty(), "which ends the failed attempt");
}

void aProjectThatCannotLoadIsNotOverwritten()
{
    const Folder folder;
    const auto file = folder.write ("level.yaml", levelPatch);
    juce::MemoryBlock state;
    {
        Host host;
        host.processor.openFile (file);
        host.processor.bindControlInput ("level", ControlSource::knob (7));
        host.processor.knob (7).setValueNotifyingHost (0.75f);
        host.processor.getStateInformation (state);
    }
    // The same length, so that the state stays well formed: a module that this build lacks.
    juce::MemoryBlock unusable (state);
    auto* bytes = static_cast<char*> (unusable.getData());
    const std::string known = "type: gain";
    auto* found = std::search (bytes, bytes + unusable.getSize(), known.begin(), known.end());
    require (found != bytes + unusable.getSize(), "the state holds the patch text");
    std::copy_n ("type: gian", known.size(), found);
    file.deleteFile();

    Host host;
    host.processor.setStateInformation (unusable.getData(), static_cast<int> (unusable.getSize()));
    require (host.processor.errorText().contains ("gian"), "the reason is shown");
    host.processor.prepareToPlay (sampleRate, blockSize);
    juce::MemoryBlock saved;
    host.processor.getStateInformation (saved);
    require (saved == unusable, "saving the project keeps what could not be loaded");

    folder.write ("level.yaml", levelPatch);
    for (int poll = 0; poll < InstrumentFileWatcher::kStableChecksRequired; ++poll)
        host.processor.pollFile();
    require (sourceOf (host.processor, "level") == ControlSource::knob (7), "the returned file gets its bindings");
    requireNear (host.settled (0.5f), 0.75f, "and its knob values");
    saved.reset();
    host.processor.getStateInformation (saved);
    require (saved == state, "and is saved as usual again");
}

// Hosts restore a project before they say at which rate it runs.
void aProjectRestoresAtItsOwnSampleRate()
{
    constexpr double projectRate = 44100.0;
    const Folder folder;
    {
        juce::AudioBuffer<float> impulse (1, 1);
        impulse.setSample (0, 0, 0.5f);
        auto stream = std::make_unique<juce::FileOutputStream> (folder.directory.getChildFile ("impulse.wav"));
        const std::unique_ptr<juce::AudioFormatWriter> writer (
            juce::WavAudioFormat().createWriterFor (stream.get(), projectRate, 1, 16, {}, 0));
        require (writer != nullptr, "the impulse response is written");
        juce::ignoreUnused (stream.release()); // the writer owns it
        writer->writeFromAudioSampleBuffer (impulse, 0, 1);
    }
    const auto file = folder.write ("space.yaml", impulsePatch);
    juce::MemoryBlock state;
    {
        Host host;
        host.processor.prepareToPlay (projectRate, blockSize);
        require (host.processor.openFile (file), host.processor.errorText());
        host.processor.getStateInformation (state);
    }
    Host host;
    host.processor.setStateInformation (state.getData(), static_cast<int> (state.getSize()));
    require (host.processor.surface().patchName != "Space", "this patch does not play at another rate");
    host.processor.prepareToPlay (projectRate, blockSize);
    require (host.processor.surface().patchName == "Space", "it loads once the rate is known: "
                                                                + host.processor.errorText());
    require (host.processor.errorText().isEmpty(), "and the error is gone");
}

void savedProjectsRestore()
{
    const Folder folder;
    juce::MemoryBlock state;
    const auto file = folder.write ("level.yaml", levelPatch);
    {
        Host host;
        host.processor.openFile (file);
        host.processor.bindControlInput ("level", ControlSource::knob (7));
        host.processor.bindControlOutput ("copy", 20);
        host.processor.bindAudioInput ("in", AudioSource::sidechain);
        host.processor.knob (7).setValueNotifyingHost (0.75f);
        host.processor.getStateInformation (state);
    }
    const auto check = [&] (const juce::String& when)
    {
        Host host;
        host.processor.setStateInformation (state.getData(), static_cast<int> (state.getSize()));
        requireNear (host.play (0.1f, 0.5f).getSample (0, 0), 0.75f, "sound, knob and routing restore " + when);
        require (host.midiOut.getNumEvents() == 1, "the control output restores " + when);
        return host.processor.errorText();
    };
    require (check ("from the file").isEmpty(), "with no message");
    file.replaceWithText ("ports: [");
    require (check ("from the saved copy of a broken file").isNotEmpty(), "with the reason");
    file.deleteFile();
    require (check ("without the file").contains ("missing"), "with a note that it is missing");

    Host host;
    host.processor.setStateInformation ("nonsense", 8);
    require (host.processor.errorText().isEmpty() && host.settled (0.25f) > 0.05f, "unknown state is ignored");
}

void anySizeOfBlockPlays()
{
    const Folder folder;
    Host host (Kind::effect, 32);
    host.processor.openFile (folder.write ("level.yaml", levelPatch));
    host.processor.bindControlInput ("level", ControlSource::controller (1));
    host.send (juce::MidiMessage::controllerEvent (1, 1, 127), 200);
    const auto& block = host.play (0.5f, 0.0f, 1000);
    requireNear (block.getSample (0, 199), 0.25f, "a message in a later part waits for its frame");
    requireNear (block.getSample (1, 999), 1.0f, "and the block is rendered to its end");
}

void theCallbackDoesNotAllocate()
{
    for (const auto kind : { Kind::instrument, Kind::effect })
    {
        Host host (kind);
        host.processor.bindControlInput ("cutoff", ControlSource::controller (1));
        for (const auto& port : host.processor.surface().controlOutputs)
            host.processor.bindControlOutput (port.name, 20);
        host.midi.ensureSize (4096);
        host.play();
        host.midi.addEvent (juce::MidiMessage::noteOn (1, 60, 0.8f), 3);
        host.midi.addEvent (juce::MidiMessage::controllerEvent (1, 1, 90), 9);
        const juce::uint8 sysex[] { 0xf0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 0xf7 };
        host.midi.addEvent (sysex, sizeof (sysex), 12);
        host.processor.playScreenNote (64, 0.5f);
        const juce::String cutoff ("cutoff"); // a control of both starters
        allocations = 0;
        countAllocations = true;
        const auto isSet = host.processor.setControlAt (cutoff, 0.5f, 20)
                           && host.processor.setControlAt (cutoff, 0.6f, 10, 1000)
                           && host.processor.endRampAt (cutoff, 30)
                           && ! host.processor.setControlAt (cutoff, -1.0f, 0);
        host.processor.processBlock (host.buffer, host.midi);
        countAllocations = false;
        require (isSet, "a control can be set from the callback");
        require (allocations == 0, "the audio callback allocated " + juce::String (allocations.load()) + " times");
    }
}

void theEditorShowsEveryPort (const juce::File& pictures)
{
    const Folder folder;
    for (const auto kind : { Kind::instrument, Kind::effect })
    {
        Host host (kind);
        const std::unique_ptr<juce::AudioProcessorEditor> editor (host.processor.createEditor());
        const auto draw = [&] (const juce::String& name)
        {
            juce::MessageManager::getInstance()->runDispatchLoopUntil (120);
            const auto picture = editor->createComponentSnapshot (editor->getLocalBounds());
            if (pictures == juce::File())
                return;
            pictures.createDirectory();
            juce::FileOutputStream stream (pictures.getChildFile (host.processor.getName() + name + ".png"));
            juce::PNGImageFormat().writeImageToStream (picture, stream);
        };
        host.settled (0.25f);
        draw ("");
        std::set<juce::String> labels;
        const std::function<void (juce::Component&)> collect = [&] (juce::Component& component)
        {
            if (const auto* label = dynamic_cast<juce::Label*> (&component))
                labels.insert (label->getText());
            for (auto* child : component.getChildren())
                collect (*child);
        };
        collect (*editor);
        const auto surface = host.processor.surface();
        for (const auto& port : surface.controlInputs)
            require (labels.contains (port.name), "the editor has a row for " + port.name);
        for (const auto& port : surface.controlOutputs)
            require (labels.contains (port.name), "the editor has a row for " + port.name);
        for (const auto& port : surface.audioInputs)
            require (labels.contains (port.name), "the editor has a row for " + port.name);
        for (const auto& port : surface.audioOutputs)
            require (labels.contains (port.name), "the editor has a row for " + port.name);

        host.processor.openFile (folder.write ("broken.yaml", levelPatch.replace ("type: gain", "type: gian")));
        draw (" error");
    }
}

/// Gives the velocity of each note as a control, and fails for note 61.
const char* const scriptedPatch = R"(ports:
  - { name: velocity, direction: output, signal: control, channels: 1, maps_from: map.velocity }
module_definitions:
  - type: mapper
    implementation: script
    static_params:
      - { name: language, type: enum, default: rhai, allowed_values: [rhai] }
      - { name: source, type: string }
    ports:
      - { name: notes, direction: input, signal: event, channels: 1 }
      - { name: velocity, direction: output, signal: control, channels: 1 }
modules:
  - { id: midi, type: midi_input }
  - id: map
    type: mapper
    static:
      source: |
        fn process(ctx) {
          for event in ctx.events {
            if event.note == 61 { loop {} }
            ctx.state_set("velocity", event.velocity / 127.0);
          }
          ctx.control("velocity", ctx.state_get("velocity"));
        }
connections:
  - { from: midi.events, to: map.notes }
)";

void aScriptPlaysWithoutAllocatingAndItsFailureIsShown()
{
    const Folder folder;
    Host host (Kind::instrument);
    host.processor.openFile (folder.write ("scripted.yaml", scriptedPatch));
    require (host.processor.errorText().isEmpty(), host.processor.errorText());
    host.processor.bindControlOutput ("velocity", 20);
    host.midi.ensureSize (4096);
    host.play();
    const auto playNote = [&] (int note, juce::uint8 velocity)
    {
        host.midi.addEvent (juce::MidiMessage::noteOn (1, note, velocity), 0);
        allocations = 0;
        countAllocations = true;
        host.processor.processBlock (host.buffer, host.midi);
        countAllocations = false;
        require (allocations == 0, "the script allocated " + juce::String (allocations.load()) + " times");
        int sent = -1;
        for (const auto message : host.midi)
            if (message.getMessage().isControllerOfType (20))
                sent = message.getMessage().getControllerValue();
        host.midi.clear();
        return sent;
    };
    require (playNote (60, 100) == 100, "its output is in the block of the note");
    require (host.processor.takeScriptProblem().isEmpty(), "nothing went wrong");

    const std::unique_ptr<juce::AudioProcessorEditor> editor (host.processor.createEditor());
    playNote (61, 100);
    juce::MessageManager::getInstance()->runDispatchLoopUntil (200);
    const std::function<bool (juce::Component&)> tells = [&] (juce::Component& component)
    {
        const auto* text = dynamic_cast<juce::TextEditor*> (&component);
        if (text != nullptr && text->isVisible() && text->getText().contains ("'map'") && text->getText().contains ("10000"))
            return true;
        const auto& children = component.getChildren();
        return std::any_of (children.begin(), children.end(), [&] (auto* child) { return tells (*child); });
    };
    require (tells (*editor), "the editor names the module and its limit");
    require (playNote (60, 50) == 50, "and it plays on");
}

// The filter effect of spikes/filter-ui, as the product that rebuilds it.
const char* const filterTitle = "Filter";
const char* const filterPatchName = "Filter UI Spike";
const char* const lowPassPort = "lp_frequency";

PatchPlayerProcessor::Product filterProduct()
{
    return { filterTitle, juce::File (DANDRUM_SOURCE_ROOT "/spikes/filter-ui/filter.yaml").loadFileAsString() };
}

/// Plays one frame of `left` and `right` after silence, and returns that frame's output.
std::pair<float, float> impulseThrough (Host& host, float left, float right)
{
    host.settled();
    auto& buffer = host.buffer;
    buffer.clear();
    buffer.setSample (0, 0, left);
    buffer.setSample (1, 0, right);
    host.processor.processBlock (buffer, host.midi);
    return { buffer.getSample (0, 0), buffer.getSample (1, 0) };
}

void aProductPlaysItsOwnPatch()
{
    Host host (Kind::effect, filterProduct());
    require (host.processor.getName() == filterTitle, "a host sees the product under its own title");
    require (host.processor.surface().patchName == filterPatchName, "the product starts with its own patch");
    require (host.processor.errorText().isEmpty(), "the product's patch loads: " + host.processor.errorText());

    // The values spikes/filter-ui asserts in FilterSpikeEngineTest.cpp: the first
    // sample of an RBJ high-pass at 100 Hz into a low-pass at 8 kHz, 48 kHz, Q of
    // sqrt(0.5), with the bell at no gain.
    const auto omega = 2.0 * std::acos (-1.0) * 100.0 / sampleRate;
    const auto highPass = (1.0 + std::cos (omega)) * 0.5 / (1.0 + std::sin (omega) / (2.0 * std::sqrt (0.5)));
    const auto lowPass = 0.25 / (1.0 + std::sqrt (3.0 / 8.0));
    const auto [left, right] = impulseThrough (host, 0.5f, -0.25f);
    requireNear (left, static_cast<float> (0.5 * highPass * lowPass), "the left impulse is filtered as the spike's");
    requireNear (right, static_cast<float> (-0.25 * highPass * lowPass), "the right impulse keeps its sign");
}

void aProductKeepsItsPatch()
{
    const Folder folder;
    Host host (Kind::effect, filterProduct());
    require (! host.processor.openFile (folder.write ("level.yaml", levelPatch)), "a product opens no other patch");
    require (! host.processor.saveCopyAndOpen (folder.directory.getChildFile ("copy.yaml")),
             "a product is not saved as another file");
    require (! folder.directory.getChildFile ("copy.yaml").existsAsFile(), "and writes no file");
    require (host.processor.surface().patchName == filterPatchName, "its own patch still plays");
}

void aProductRestoresItsControlsOnItsOwnPatch()
{
    juce::MemoryBlock saved, foreign;
    {
        Host host (Kind::effect, filterProduct());
        const auto ports = host.processor.surface().controlInputs;
        const auto port = std::find_if (ports.begin(), ports.end(), [] (const auto& each) { return each.name == lowPassPort; });
        require (port != ports.end() && port->source.kind == ControlSource::Kind::knob, "a knob drives the low-pass");
        static_cast<juce::AudioProcessorParameter&> (host.processor.knob (port->source.number)).setValue (0.25f);
        host.processor.getStateInformation (saved);
        const auto [open, ignored] = impulseThrough (host, 0.5f, 0.0f);
        juce::ignoreUnused (ignored);

        Host restored (Kind::effect, filterProduct());
        restored.processor.setStateInformation (saved.getData(), static_cast<int> (saved.getSize()));
        requireNear (restored.processor.knob (port->source.number).get(), 0.25f, "the saved control value returns");
        requireNear (impulseThrough (restored, 0.5f, 0.0f).first, open, "and the restored product sounds the same");
    }
    Host player (Kind::effect);
    const Folder folder;
    require (player.processor.openFile (folder.write ("level.yaml", levelPatch)), "the Patch Player opens a patch");
    player.processor.getStateInformation (foreign);
    Host host (Kind::effect, filterProduct());
    host.processor.setStateInformation (foreign.getData(), static_cast<int> (foreign.getSize()));
    require (host.processor.surface().patchName == filterPatchName, "state holding another patch does not replace a product's");
    require (host.processor.errorText().isEmpty(), "and is no error");
}

// `levelPatch` with a second control, `trim`, declared before `level`. It drives a module nothing listens to.
juce::String grownLevelPatch()
{
    return levelPatch
        .replace ("  - { name: level,",
                  "  - { name: trim, direction: input, signal: control, channels: 1, default: 1, min: 0, max: 2, maps_to: spare.offset }\n"
                  "  - { name: level,")
        .replace ("  - { id: watch, type: curve_mapper }", "  - { id: watch, type: curve_mapper }\n  - { id: spare, type: curve_mapper }");
}

std::size_t indexOf (const PatchPlayerProcessor& processor, const juce::String& name)
{
    const auto ports = processor.surface().controlInputs;
    for (std::size_t index = 0; index < ports.size(); ++index)
        if (ports[index].name == name)
            return index;
    throw std::runtime_error ("no control input " + name.toStdString());
}

void aControlAddedToAProductTakesAFreeKnob()
{
    juce::MemoryBlock saved;
    {
        Host before (Kind::effect, PatchPlayerProcessor::Product { "Level", levelPatch });
        require (sourceOf (before.processor, "level") == ControlSource::knob (0), "the only control takes the first knob");
        static_cast<juce::AudioProcessorParameter&> (before.processor.knob (0)).setValue (0.75f);
        before.processor.getStateInformation (saved);
    }
    Host host (Kind::effect, PatchPlayerProcessor::Product { "Level", grownLevelPatch() });
    require (host.processor.errorText().isEmpty(), host.processor.errorText());
    require (sourceOf (host.processor, "trim") == ControlSource::knob (0)
                 && sourceOf (host.processor, "level") == ControlSource::knob (1),
             "with no project, knobs go to controls in the order the patch declares them");

    host.processor.setStateInformation (saved.getData(), static_cast<int> (saved.getSize()));
    require (sourceOf (host.processor, "level") == ControlSource::knob (0), "a control the project saved keeps its knob");
    require (sourceOf (host.processor, "trim") == ControlSource::knob (1),
             "a control the project never saw takes the next free knob, not one in use");
    requireNear (host.settled (0.5f), 0.75f, "the saved level of 1.5 still multiplies the input");
    requireNear (host.processor.controlInputValue (indexOf (host.processor, "trim")), 1.0f,
                 "the new control starts at its port's default");
}

void controlsBeyondTheKnobsStayAtTheirDefaults()
{
    juce::String ports, modules;
    for (int index = 0; index <= knobCount; ++index)
    {
        const auto number = juce::String (index);
        ports << "  - { name: extra" << number << ", direction: input, signal: control, channels: 1, default: 0.25, "
              << "min: 0, max: 1, maps_to: spare" << number << ".offset }\n";
        modules << "  - { id: spare" << number << ", type: curve_mapper }\n";
    }
    // `level` is declared after one control more than there are knobs.
    const auto patch = levelPatch.replace ("  - { name: level,", ports + "  - { name: level,")
                           .replace ("  - { id: watch, type: curve_mapper }\n", "  - { id: watch, type: curve_mapper }\n" + modules);
    Host host (Kind::effect, PatchPlayerProcessor::Product { "Many", patch });
    require (host.processor.errorText().isEmpty(), host.processor.errorText());
    const auto lastKnob = knobCount - 1;
    require (sourceOf (host.processor, "extra" + juce::String (lastKnob)) == ControlSource::knob (lastKnob),
             "the last knob goes to the control declared in its place");
    require (host.processor.knob (lastKnob).getName (100) == "extra" + juce::String (lastKnob), "and is named for it");
    for (const auto& unbound : { "extra" + juce::String (knobCount), juce::String ("level") })
        require (sourceOf (host.processor, unbound).kind == ControlSource::Kind::portDefault,
                 unbound + " has no knob left to take");
    requireNear (host.settled (0.5f), 0.25f, "a control with no knob plays its port's default: 0.5 of the input");
}

void aProductWhosePatchCannotLoadIsSilentAndSaysWhy()
{
    Host host (Kind::effect, PatchPlayerProcessor::Product { "Broken", "ports: [" });
    require (host.processor.errorText().isNotEmpty(), "a product whose patch does not load says why");
    const auto surface = host.processor.surface();
    require (surface.patchName.isEmpty() && surface.controlInputs.empty() && surface.audioOutputs.empty(),
             "it shows no ports");
    host.send (juce::MidiMessage::noteOn (1, 60, 0.8f));
    auto& played = host.play (0.5f);
    requireNear (played.getMagnitude (0, blockSize), 0.0f, "and it is silent, input included");
    require (host.midiOut.isEmpty(), "and sends no MIDI");
    host.processor.bindControlInput ("level", ControlSource::knob (3));
    require (host.processor.surface().controlInputs.empty(), "binding a control it does not have changes nothing");
    juce::MemoryBlock saved;
    host.processor.getStateInformation (saved);
    require (saved.getSize() > 0, "its state can still be saved");

    const auto inputOnly = juce::String ("ports:\n  - { name: in, direction: input, signal: audio, channels: 2, maps_to: amp.audio_in }\n"
                                         "modules:\n  - { id: amp, type: gain, static: { channels: 2 } }\nconnections: []\n");
    Host mute (Kind::effect, PatchPlayerProcessor::Product { "Mute", inputOnly });
    require (mute.processor.errorText().contains ("kernel.document.no_output"),
             "a patch with nothing to hear or send is refused by the engine's own rule, got: " + mute.processor.errorText());
}

void aHostIsToldTheNameAndAnUnknownTail()
{
    Host player (Kind::effect), synth (Kind::instrument), product (Kind::effect, filterProduct());
    require (player.processor.getName() == PatchPlayerProcessor::effectName, "the effect player has its own name");
    require (synth.processor.getName() == PatchPlayerProcessor::instrumentName, "and the instrument player its own");
    for (auto* processor : { &player.processor, &synth.processor, &product.processor })
        require (std::isinf (processor->getTailLengthSeconds()),
                 "a patch may hold any delay or reverb, so a host is told the tail has no known end");
}

/// An editor a test can tell from the Patch Player's own.
struct PageEditor final : juce::AudioProcessorEditor
{
    explicit PageEditor (juce::AudioProcessor& processor) : AudioProcessorEditor (processor) { setSize (100, 100); }
};

void aProductWithAPageShowsItAndOneWithoutShowsTheKnobs()
{
    auto product = filterProduct();
    PatchPlayerProcessor* shown = nullptr;
    product.screen = [&shown] (PatchPlayerProcessor& processor) -> juce::AudioProcessorEditor*
    {
        shown = &processor;
        return new PageEditor (processor);
    };
    Host withPage (Kind::effect, std::move (product)), without (Kind::effect, filterProduct());
    const std::unique_ptr<juce::AudioProcessorEditor> page (withPage.processor.createEditor()), knobs (without.processor.createEditor());
    require (dynamic_cast<PageEditor*> (page.get()) != nullptr && shown == &withPage.processor,
             "a product with a page shows the editor its page makes, for its own processor");
    require (knobs != nullptr && dynamic_cast<PageEditor*> (knobs.get()) == nullptr, "a product without one shows the Patch Player's knobs");
    require (withPage.processor.hasEditor() && without.processor.hasEditor(), "either way a host is told there is an editor");
}

void aProductEditorOffersNoFile()
{
    Host host (Kind::effect, filterProduct());
    const std::unique_ptr<juce::AudioProcessorEditor> editor (host.processor.createEditor());
    juce::MessageManager::getInstance()->runDispatchLoopUntil (120);
    std::set<juce::String> buttons, labels;
    const std::function<void (juce::Component&)> collect = [&] (juce::Component& component)
    {
        if (const auto* button = dynamic_cast<juce::Button*> (&component); button != nullptr && button->isVisible())
            buttons.insert (button->getButtonText());
        if (const auto* label = dynamic_cast<juce::Label*> (&component); label != nullptr && label->isVisible())
            labels.insert (label->getText());
        for (auto* child : component.getChildren())
            collect (*child);
    };
    collect (*editor);
    require (labels.contains (filterTitle), "a product's editor is headed by its title");
    require (! labels.contains ("Built-in starter: use Save as to edit it"), "and shows no file path");
    for (const auto* fileControl : { "Open", "Save as", "Edit", "Reload", "Reload when the file is saved" })
        require (! buttons.contains (fileControl), juce::String ("a product's editor has no ") + fileControl);
    require (labels.contains (lowPassPort), "it still has a row for each control");
}

void theTb303Plays (const juce::File& patch)
{
    constexpr auto lowC = 36;
    constexpr auto octaveUp = 48;
    constexpr juce::uint8 plainVelocity = 99; // from 100 up it is an accent
    const auto open = [&patch] (Host& host)
    { require (host.processor.openFile (patch), "the TB-303 opens: " + host.processor.errorText()); };
    Host host (Kind::instrument);
    open (host);
    auto knob = 0;
    for (const auto* name : { "tune", "waveform", "cutoff", "resonance", "env_mod", "decay", "accent", "slide_ms", "level",
                              "drift", "noise", "variation", "unit" })
        require (sourceOf (host.processor, name) == ControlSource::knob (knob++), juce::String (name) + " takes a knob in order");
    require (host.peak (10) <= 0.0f, "it is silent before a note");

    // The loudest sample of a low C's first 50 ms.
    const auto strike = [&open] (juce::uint8 velocity)
    {
        Host fresh (Kind::instrument);
        open (fresh);
        fresh.send (juce::MidiMessage::noteOn (1, lowC, velocity));
        const auto left = fresh.peak (10);
        require (fresh.buffer.getMagnitude (0, 0, blockSize) > 0.0f
                     && std::equal (fresh.buffer.getReadPointer (0), fresh.buffer.getReadPointer (0) + blockSize,
                                    fresh.buffer.getReadPointer (1)),
                 "both sides play the same");
        return left;
    };
    const auto plain = strike (plainVelocity);
    require (plain > 0.05f && plain < 0.5f, "a note sounds at a sane level, got " + juce::String (plain));
    require (strike (plainVelocity + 1) > plain * 1.2f, "velocity 100 accents it");

    host.send (juce::MidiMessage::noteOn (1, lowC, plainVelocity));
    host.peak (10);
    host.send (juce::MidiMessage::noteOn (1, octaveUp, plainVelocity));
    host.send (juce::MidiMessage::noteOff (1, lowC), 10);
    require (host.peak (40) > 0.02f, "the note a slide leads to plays on after the first ends");
    host.send (juce::MidiMessage::noteOff (1, octaveUp));
    host.peak (20);
    require (host.peak (10) < 1.0e-4f, "its note off ends it");
}

/// Every checked-in example either plays or gives a reason.
void theExamplesOpen (const juce::File& examples)
{
    auto playable = 0;
    for (const auto& file : examples.findChildFiles (juce::File::findFiles, false, "*.yaml"))
    {
        Host host (Kind::instrument);
        const auto opened = host.processor.openFile (file);
        require (opened == host.processor.errorText().isEmpty(), file.getFileName() + " opens or says why not");
        host.send (juce::MidiMessage::noteOn (1, 60, 0.8f));
        host.play();
        playable += opened ? 1 : 0;
    }
    require (playable > 30, "most examples play, got " + juce::String (playable));
}
} // namespace

int main (int argc, char** argv)
{
    const juce::ScopedJuceInitialiser_GUI juceLibrary;
    const auto pictures = argc > 1 ? juce::File::getCurrentWorkingDirectory().getChildFile (argv[1]) : juce::File();
    const std::pair<const char*, std::function<void()>> tests[] {
        { "a knob drives a control input", knobDrivesAControlInput },
        { "knobs keep defaults and spread wide ranges", knobsKeepDefaultsAndSpreadWideRanges },
        { "MIDI drives a control input", midiDrivesAControlInput },
        { "a control glides evenly from the frame it moves", aControlGlidesEvenlyFromTheFrameItMoves },
        { "a control set from a frame glides there", aControlSetFromAFrameGlidesThere },
        { "a control ramps evenly across blocks", aControlRampsEvenlyAcrossBlocks },
        { "a ramp goes on from where the control is", aRampGoesOnFromWhereTheControlIs },
        { "a ramp starts where a jump on its frame goes", aRampStartsWhereAJumpOnItsFrameGoes },
        { "a ramp ends where it is", aRampEndsWhereItIs },
        { "a knob takes a control back", aKnobTakesAControlBack },
        { "a MIDI controller takes a control back", aMidiControllerTakesAControlBack },
        { "a control that cannot be set is refused", aControlThatCannotBeSetIsRefused },
        { "changes wait for their frame", changesWaitForTheirFrame },
        { "a block holds so many changes", aBlockHoldsSoManyChanges },
        { "a control output sends MIDI", controlOutputSendsMidi },
        { "audio ports reach host buses", audioPortsReachHostBuses },
        { "notes play the starter synth", notesPlayTheStarter },
        { "a screen note plays as a MIDI note does", aScreenNotePlaysAsAMidiNoteDoes },
        { "the starter effect filters its input", effectStarterFiltersItsInput },
        { "edits reload and keep bindings", editsReloadAndKeepBindings },
        { "a file that fails to open loads once corrected", aFileThatFailsToOpenLoadsOnceCorrected },
        { "a failed open leaves the current file followed", aFailedOpenLeavesTheCurrentFileFollowed },
        { "a project that cannot load is not overwritten", aProjectThatCannotLoadIsNotOverwritten },
        { "a project restores at its own sample rate", aProjectRestoresAtItsOwnSampleRate },
        { "saved projects restore", savedProjectsRestore },
        { "any size of block plays", anySizeOfBlockPlays },
        { "the callback does not allocate", theCallbackDoesNotAllocate },
        { "a script plays without allocating and its failure is shown", aScriptPlaysWithoutAllocatingAndItsFailureIsShown },
        { "the editor shows every port", [&] { theEditorShowsEveryPort (pictures); } },
        { "a product plays its own patch", aProductPlaysItsOwnPatch },
        { "a product keeps its patch", aProductKeepsItsPatch },
        { "a product restores its controls on its own patch", aProductRestoresItsControlsOnItsOwnPatch },
        { "a control added to a product takes a free knob", aControlAddedToAProductTakesAFreeKnob },
        { "controls beyond the knobs stay at their defaults", controlsBeyondTheKnobsStayAtTheirDefaults },
        { "a product whose patch cannot load is silent and says why", aProductWhosePatchCannotLoadIsSilentAndSaysWhy },
        { "a host is told the name and an unknown tail", aHostIsToldTheNameAndAnUnknownTail },
        { "a product with a page shows it and one without shows the knobs", aProductWithAPageShowsItAndOneWithoutShowsTheKnobs },
        { "a product's editor offers no file", aProductEditorOffersNoFile },
        { "the TB-303 plays", [] { theTb303Plays (juce::File (DANDRUM_SOURCE_ROOT "/examples/patches/tb303.yaml")); } },
        { "the examples open", [] { theExamplesOpen (juce::File (DANDRUM_SOURCE_ROOT "/examples/patches")); } },
    };
    auto failures = 0;
    for (const auto& [name, test] : tests)
    {
        try
        {
            test();
            std::cout << "ok   " << name << '\n';
        }
        catch (const std::exception& error)
        {
            countAllocations = false;
            ++failures;
            std::cout << "FAIL " << name << ": " << error.what() << '\n';
        }
    }
    return failures == 0 ? 0 : 1;
}
