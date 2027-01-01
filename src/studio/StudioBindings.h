#pragma once

#include "NoteSchedulerBindings.h"

#include <type_traits>

namespace studio_host
{
/// What a binding's target is known by on the audio thread.
struct BindingPlace
{
    std::uint32_t track;
    std::uint32_t number; // of a control or a named value, or the note to play
    float minimum, maximum;
};

/// A MIDI message of up to three bytes.
struct BindingMidi
{
    std::uint32_t frame; // from the start of the block
    std::uint8_t bytes[3];
    bool isBound; // set if a binding has it, so that it plays nothing else
};

enum class BindingActionKind : std::uint32_t
{
    control = 0,
    noteStart = 1,
    noteEnd = 2,
    level = 3,
    mute = 4,
    value = 5,
    play = 6,
    stop = 7,
    tempo = 8,
};

struct BindingAction
{
    std::uint32_t frame;
    BindingActionKind kind;
    std::uint32_t track;
    std::uint32_t number; // the control, the note or the named value
    float value;
};

struct BindingBlock
{
    std::uint32_t frames;
    double beat;          // of its first frame
    double beatsPerFrame; // 0 while the transport stands still
};

static_assert (std::is_trivially_copyable_v<BindingPlace> && sizeof (BindingPlace) == 16);
static_assert (std::is_trivially_copyable_v<BindingMidi> && sizeof (BindingMidi) == 8);
static_assert (std::is_trivially_copyable_v<BindingAction> && sizeof (BindingAction) == 20);
static_assert (std::is_trivially_copyable_v<BindingBlock> && sizeof (BindingBlock) == 24);
} // namespace studio_host

/// The C interface of the Rust crate `src/studio`, which holds the note scheduler's as well.
extern "C"
{
/// A text that is the caller's to give back to `studio_text_free`, once.
struct StudioText
{
    bool isError;
    char* text;
};

/// Reads the studio in `folder`, a path as UTF-8: its description as JSON, or why it is refused.
StudioText studio_read (const char* folder);
void studio_text_free (char* text);

/// A program that runs beside the host and is talked to in lines of text.
struct StudioProcess;
/// Is given each line a program prints and then null once, on a thread of its own. The text lasts for the call.
using StudioHearLine = void (*) (void* context, const char* line);

/// Starts `program` with a file and one argument for it, or gives null and why in `refusal`. `context` must be usable on another
/// thread until `studio_process_end` has returned.
StudioProcess* studio_process_start (const char* program, const char* file, const char* argument, StudioHearLine hear,
                                     void* context, StudioText* refusal);
/// Hands over a line without waiting. False if the program has ended or is far behind in reading.
bool studio_process_send (const StudioProcess* process, const char* line);
/// Ends the program and waits until nothing more is heard from it. Not to be called from `hear`.
void studio_process_end (StudioProcess* process);

/// Looks for what a studio needs and changes nothing: a line for each need, as an error if one is missing. `folder` is a
/// studio, or null for none. `audio` names the outputs there are.
StudioText studio_check (const char* folder, const char* node, const char* runtime, const char* const* audio, std::size_t count);

/// What keeps the history of an open studio, on a thread of its own. Nothing but its end waits for it.
struct StudioRecorder;
/// Records the studio in `folder` as it is now. Never null: without git it says so in its notices.
StudioRecorder* studio_recorder_start (const char* folder);
/// Records what has changed.
void studio_recorder_record (const StudioRecorder* recorder);
/// Makes a version with a message, which may be empty.
void studio_recorder_save (const StudioRecorder* recorder, const char* message);
/// What there is to tell since the last call, as a list of { text, isShown } in JSON for `studio_text_free`, or null.
char* studio_recorder_notices (const StudioRecorder* recorder);
/// Waits until all that was asked for is recorded.
void studio_recorder_end (StudioRecorder* recorder);

/// Does what was asked for in a terminal: what to print, or why it was not done. The text is null if the words are none
/// of the commands that `studio_command_usage` lists.
StudioText studio_command (const char* const* words, std::size_t count);
StudioText studio_command_usage();

/// The bindings of a studio, which play on the audio path.
struct StudioBindings;
/// Makes `bindings`, a list as `studio_read` gives it in JSON, ready to play, with one of `places` for each. A binding
/// that `old` has too goes on from how it stands there. `old` may be null, and may play meanwhile.
StudioBindings* studio_bindings_create (const char* bindings, const studio_host::BindingPlace* places, std::size_t count,
                                        const StudioBindings* old);
/// Once the audio thread is done with them.
void studio_bindings_destroy (StudioBindings* bindings);
/// Runs a script of the bindings, by its number, on a value. False if it has none to give.
using StudioShapeValue = bool (*) (void* context, std::uint32_t script, float* value);
/// From the audio thread: marks the messages that are bound, and answers what happens in the block, in order. The
/// actions stay until the next call. The scripts among the shapings are numbered from 0 in order over all bindings,
/// and `shape` is called with `context` to run one.
const studio_host::BindingAction* studio_bindings_render (StudioBindings* bindings, studio_host::BindingMidi* midi, std::size_t count,
                                                          studio_host::BindingBlock block, StudioShapeValue shape, void* context,
                                                          std::size_t* actionCount);
}
