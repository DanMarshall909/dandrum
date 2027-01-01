#pragma once

#include <cstddef>
#include <cstdint>

/// The C interface of the Rust crate `src/groovebox-core`. `src/ffi.rs` there
/// defines the same types and says who owns what.
namespace groovebox
{
constexpr int trackCount = 8;
constexpr int patternCount = 16;
constexpr int stepsPerPage = 16;
constexpr int maxSteps = 64;
constexpr int maxSections = 64;
constexpr int pageCount = maxSteps / stepsPerPage;
constexpr int knobCount = 8;
constexpr int channelCount = 16;
constexpr int ticksPerStep = 96;
constexpr int maxPlugins = 8;
constexpr int stereo = 2;
/// The most events in one block, as in `midi.rs`.
constexpr int maxMidiEvents = 4096;
/// Room for the MIDI of one block.
constexpr int midiBytes = 65536;
/// Used until a device says what it wants.
constexpr double startRate = 48000.0;
constexpr int startBlock = 512;
constexpr int midiMaximum = 127;
constexpr double minimumTempo = 20.0;
constexpr double maximumTempo = 300.0;
constexpr double minimumSwing = 50.0;
constexpr double maximumSwing = 75.0;
constexpr int none = -1;
constexpr std::uint8_t clickTrack = trackCount;
constexpr std::uint8_t noKnob = 255;

/// The numbers match `command` in `ffi.rs`. Comments name the index and value.
enum class Op : std::uint32_t
{
    play = 0,
    stop = 1,
    toggleRecord = 2,
    selectTrack = 3,   // track
    selectPattern = 4, // pattern
    toggleStep = 5,    // step
    editStep = 6,      // step or none
    setLength = 7,     // steps
    clearTrack = 8,
    clearPattern = 9,
    undo = 10,
    toggleMute = 11,      // track
    setTempo = 12,        // -, beats per minute
    setSwing = 13,        // -, percent
    setQuantise = 14,     // -, 0 or 1
    setClick = 15,        // -, 0 or 1
    setChannel = 16,      // track, 0 to 15
    setVolume = 17,       // track, 0 to 1
    setController = 18,   // knob, controller number
    learnController = 19, // knob or none
    turnKnob = 20,        // knob, 0 to 127
    clearKnob = 21,       // knob
    rest = 22,
    setStepVelocity = 23, // -, 1 to 127
    setStepTicks = 24,    // -, ticks
    followArrangement = 25, // -, 0 or 1
    addSection = 26,
    clearArrangement = 27
};

struct Event
{
    std::uint32_t frame;
    std::uint8_t track, knob, bytes[3];
};

struct MidiInput
{
    std::uint32_t frame;
    std::uint8_t bytes[3];
};

struct StepView
{
    std::uint8_t notes, key, velocity, knobs;
    std::uint16_t ticks;
};

struct SectionView
{
    std::uint8_t pattern, repeats;
};

struct View
{
    double tempo, swing, beats;
    bool isPlaying, isRecording, quantise, click, canUndo, isFollowing;
    std::int32_t track, pattern, queued, editing, learning, section, sectionCount;
    std::uint32_t usedPatterns;
    std::int32_t playingStep[trackCount], lengths[trackCount], channels[trackCount];
    bool muted[trackCount];
    float volumes[trackCount];
    std::int32_t controllers[knobCount], knobValues[knobCount];
    StepView steps[maxSteps];
    SectionView sections[maxSections];
};

struct Transport
{
    double tempo, beats;
    bool isPlaying;
};

struct ClapRequests
{
    bool restart, valuesChanged, latencyChanged, editorClosed;
    std::uint32_t width, height;
};

struct Sequencer;
struct ClapPlugin;
} // namespace groovebox

extern "C"
{
void groovebox_text_free (char* text);

groovebox::Sequencer* groovebox_sequencer_new();
void groovebox_sequencer_free (groovebox::Sequencer*);
groovebox::Sequencer* groovebox_sequencer_copy (const groovebox::Sequencer*);
void groovebox_sequencer_command (groovebox::Sequencer*, groovebox::Op, std::int32_t index, double value);
std::size_t groovebox_sequencer_process (groovebox::Sequencer*, std::uint32_t frames, double sampleRate,
                                         const groovebox::MidiInput*, std::size_t inputCount,
                                         const groovebox::Event** events);
void groovebox_sequencer_view (const groovebox::Sequencer*, groovebox::View*);
char* groovebox_project_save (const groovebox::Sequencer*, const char* chainsJson, char** error);
groovebox::Sequencer* groovebox_project_open (const char* yaml, char** chainsJson, char** error);

char* groovebox_clap_describe (const char* path, char** error);
groovebox::ClapPlugin* groovebox_clap_open (const char* path, const char* id, char** error);
void groovebox_clap_free (groovebox::ClapPlugin*);
void groovebox_clap_channels (const groovebox::ClapPlugin*, std::uint32_t* inputs, std::uint32_t* outputs);
bool groovebox_clap_activate (groovebox::ClapPlugin*, double sampleRate, std::uint32_t maxFrames);
void groovebox_clap_deactivate (groovebox::ClapPlugin*);
std::uint32_t groovebox_clap_latency (const groovebox::ClapPlugin*);
void groovebox_clap_process (groovebox::ClapPlugin*, float* left, float* right, std::uint32_t frames,
                             const groovebox::MidiInput*, std::size_t midiCount, groovebox::Transport);
char* groovebox_clap_parameters (const groovebox::ClapPlugin*);
double groovebox_clap_value (const groovebox::ClapPlugin*, std::uint32_t index);
void groovebox_clap_set_value (const groovebox::ClapPlugin*, std::uint32_t index, double value);
char* groovebox_clap_value_text (const groovebox::ClapPlugin*, std::uint32_t index, double value);
groovebox::ClapRequests groovebox_clap_pump (groovebox::ClapPlugin*);
void groovebox_clap_pass_on_values (const groovebox::ClapPlugin*);
bool groovebox_clap_save_state (groovebox::ClapPlugin*, void* context,
                                void (*write) (void* context, const std::uint8_t* data, std::size_t size));
bool groovebox_clap_load_state (groovebox::ClapPlugin*, const std::uint8_t* data, std::size_t size);
bool groovebox_clap_has_editor (const groovebox::ClapPlugin*);
bool groovebox_clap_open_editor (groovebox::ClapPlugin*, std::uintptr_t parent, std::uint32_t* width,
                                 std::uint32_t* height);
bool groovebox_clap_can_resize_editor (const groovebox::ClapPlugin*);
bool groovebox_clap_resize_editor (groovebox::ClapPlugin*, std::uint32_t* width, std::uint32_t* height);
void groovebox_clap_close_editor (groovebox::ClapPlugin*);
}
