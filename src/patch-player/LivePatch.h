#pragma once

#include <array>
#include <atomic>
#include <deque>
#include <memory>
#include <vector>

#include <juce_audio_basics/juce_audio_basics.h>

#include "PatchBindings.h"
#include "RustEngineBindings.h"

namespace patch_player
{
/// The latest MIDI values, each scaled to 0..1. A value the host has not sent
/// yet is `unset`, and a control bound to it stays at its default.
struct MidiState
{
    static constexpr float unset = -1.0f;

    MidiState() { controllers.fill (unset); }
    float valueOf (ControlSource source) const noexcept;
    /// Updates from one raw MIDI message. Returns the source it changed.
    ControlSource apply (const juce::uint8* data, int size) noexcept;

    std::array<float, controllerCount> controllers;
    float pitchBend = unset;
    float pressure = unset;
};

/// The value of a control input frame by frame. It glides to where a knob puts it, or moves evenly over a length. A
/// ramp is a line from where the control was last sent, so one that comes with a jump starts where the jump goes. For
/// the time of a glide the control moves onto that line, and never outside what it moves between.
class ControlMotion
{
public:
    void prepare (double sampleRate) noexcept
    {
        glide.reset (sampleRate, smoothingSeconds);
        offLine.reset (sampleRate, smoothingSeconds);
    }
    void jumpTo (float value) noexcept;
    void glideTo (float value) noexcept;
    void rampTo (float value, int frames) noexcept;
    /// Stays where a ramp's line has come to. A glide goes on to its end.
    void endRamp() noexcept;
    float next() noexcept;

    static constexpr double smoothingSeconds = 0.01;

private:
    /// The value the next frame of a ramp has, or else the last frame's.
    float now() const noexcept;
    /// Where the line of the ramp under way is.
    float line() const noexcept;
    bool isRamping() const noexcept { return rampDone != rampFrames; }
    /// Ends a ramp and glides.
    void moveOn (float from, float to) noexcept;

    juce::SmoothedValue<float> glide;
    float rampStart = 0.0f, rampEnd = 0.0f;
    float before = 0.0f;                // what the control was as the ramp began
    juce::SmoothedValue<float> offLine; // how much of `before` is still in it, from 1 to 0
    int rampFrames = 0, rampDone = 0; // a ramp is under way while they differ
};

using KnobValues = std::array<float, knobCount>;

/// One prepared patch with everything needed to render it without allocating.
/// Ports and buffers are fixed at creation; only the atomic bindings change
/// while it plays.
class LivePatch
{
public:
    struct ControlInput
    {
        juce::String name;
        float defaultValue = 0.0f;
        ControlRange range;
        std::atomic<int> source { 0 };        // ControlSource::toCode
        std::atomic<float> current { 0.0f };  // for display
        ControlMotion motion;
        float sourceValue = 0.0f;             // what its source said last, to see it move
        std::vector<float> samples;
        std::vector<const float*> channels;
    };

    struct ControlOutput
    {
        juce::String name;
        std::atomic<int> controller { noController };
        std::atomic<float> current { 0.0f };
        int lastSent = -1;
        juce::AudioBuffer<float> buffer;
    };

    struct AudioInput
    {
        juce::String name;
        std::atomic<int> source { 0 }; // AudioSource
        juce::AudioBuffer<float> buffer;
    };

    struct AudioOutput
    {
        juce::String name;
        std::atomic<int> target { 0 }; // AudioTarget
        juce::AudioBuffer<float> buffer;
    };

    /// Host channels for one block. Unused or disabled buses have no channels.
    struct HostAudio
    {
        std::array<juce::AudioBuffer<float>, static_cast<std::size_t> (AudioSource::count)> inputs;
        std::array<juce::AudioBuffer<float>, 1 + auxOutputCount> outputs;
    };

    /// Null on failure, with the reason in `error`.
    static std::unique_ptr<LivePatch> create (const juce::String& yaml, const juce::File& baseDirectory,
                                              double sampleRate, int blockSize, juce::String& error);

    /// Renders any number of frames. The host's output channels may share
    /// memory with its input channels, as they do in most hosts.
    void render (HostAudio& host, int frames, const juce::MidiBuffer& midiIn, juce::MidiBuffer& midiOut,
                 const KnobValues& knobs, MidiState& midiState) noexcept;

    /// The control input of that name, or null.
    const ControlInput* findControl (const juce::String& controlName) const noexcept;
    /// See PatchPlayerProcessor::setControlAt. The frame counts from the next `render`.
    bool setControlAt (const juce::String& controlName, float value, int frame, int rampFrames) noexcept;
    /// See PatchPlayerProcessor::endRampAt. The frame counts from the next `render`.
    bool endRampAt (const juce::String& controlName, int frame) noexcept;

    /// Silences the patch at once and forgets its notes.
    void reset() noexcept;

    /// What went wrong in one of its scripts since the last call, or nothing. From one thread at a time, which may be
    /// another than the one that renders.
    juce::String takeScriptProblem() const;

    int latencySamples() const noexcept { return latency; }
    const juce::String& name() const noexcept { return patchName; }

    // A deque never moves its elements, so they can hold atomics.
    std::deque<ControlInput> controlInputs;
    std::deque<ControlOutput> controlOutputs;
    std::deque<AudioInput> audioInputs;
    std::deque<AudioOutput> audioOutputs;

    /// How often within a block a control output is checked for a new value.
    static constexpr int controllerInterval = 64;
    /// Outgoing MIDI stops here for one block, so that no buffer grows. JUCE's
    /// VST3 wrapper reserves the same size. What was left out is sent next.
    static constexpr int midiOutBytes = 2048;
    /// The most `setControlAt` and `endRampAt` hold together, as many as the note scheduler can give at once.
    static constexpr int controlEventCapacity = 4096;

private:
    using Kernel = std::unique_ptr<DandrumKernelInstrument, decltype (&dandrum_kernel_destroy)>;

    LivePatch (Kernel instrument, int blockSizeToUse);
    bool addPort (const DandrumPatchPort& port, double sampleRate);
    void connectBuffers();
    void chooseDefaultAudioRoutes();
    void renderChunk (HostAudio& host, int start, int frames, const juce::MidiBuffer& midiIn,
                      juce::MidiBuffer& midiOut, const KnobValues& knobs, MidiState& midiState) noexcept;
    void sendNotes (const juce::uint8* data, int size, std::size_t offset) noexcept;
    void fillControl (ControlInput& control, int start, int frames, const juce::MidiBuffer& midiIn,
                      const KnobValues& knobs, const MidiState& midiState) noexcept;
    /// What `setControlAt` or `endRampAt` was given.
    struct ControlEvent
    {
        enum class Kind { change, rampEnd };
        Kind kind;
        const ControlInput* control;
        float value;
        int frame;
        int rampFrames;
    };

    bool addControlEvent (const ControlEvent& added) noexcept;
    void forgetControlEventsBefore (int frame) noexcept;
    static void readInput (AudioInput& input, const HostAudio& host, int start, int frames) noexcept;
    static void addOutput (const AudioOutput& output, HostAudio& host, int start, int frames) noexcept;
    static void sendController (ControlOutput& output, float value, int frame, juce::MidiBuffer& midiOut) noexcept;

    Kernel kernel;
    juce::String patchName;
    const int blockSize;
    int latency = 0;
    bool started = false;
    std::array<bool, controllerCount> heldNotes {};

    std::vector<ControlEvent> controlEvents; // by frame, with room for all it may hold

    // The engine numbers audio and control ports of one direction together.
    struct PortOrder
    {
        bool isAudio;
        std::size_t index;
    };
    std::vector<PortOrder> inputOrder, outputOrder;
    std::vector<DandrumKernelInputBusView> inputViews;
    std::vector<DandrumKernelOutputBusView> outputViews;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (LivePatch)
};
} // namespace patch_player
