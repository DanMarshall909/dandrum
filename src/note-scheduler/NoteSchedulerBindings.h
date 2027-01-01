#pragma once

#include <cstddef>
#include <cstdint>
#include <type_traits>

/// The C interface of the Rust crate `src/note-scheduler`. `src/ffi.rs` there says who
/// may call what, and the crate what each call does.
namespace note_scheduler
{
constexpr std::uint32_t allFrames = UINT32_MAX;
/// The most events that can wait or sound at once.
constexpr std::size_t capacity = 4096;
/// For `note_scheduler_clear`; no event can be on it.
constexpr std::uint32_t allTracks = UINT32_MAX;
constexpr double minimumTempo = 20.0;
constexpr double maximumTempo = 300.0;

enum class EventKind : std::uint32_t
{
    note = 0,
    change = 1,
};

/// Something that should happen on a beat counted from Play.
struct Event
{
    EventKind kind;
    std::uint32_t track;
    double beat;
    double length;        // in beats; above 0 for a note, and 0 for a change that is no ramp
    std::uint32_t number; // the note or the control
    float value;          // a velocity above 0 and up to 1, or the value the control moves to
};

enum class OutputKind : std::uint32_t
{
    noteEnd = 0,
    noteStart = 1,
    change = 2,
    /// Reset every track before the next block, or its tails come back with the level.
    fadeOver = 3,
    /// A control that is under way on a ramp stays where it is from this frame on.
    rampEnd = 4,
};

struct Output
{
    std::uint32_t frame; // from the start of the block
    OutputKind kind;
    std::uint32_t track;
    std::uint32_t number;     // the note or the control
    float value;              // the velocity, or the value the control moves to
    std::uint32_t rampFrames; // how long a control moves evenly, or 0 to move as a knob does
};

struct Status
{
    double position; // in beats from Play
    bool isPlaying;
    std::uint64_t lateNotes, lateChanges, lateRamps; // since the start, as `refused`
    std::uint64_t refused;
};

/// Where a block lies in the music.
struct Clock
{
    double beat;          // of its first frame
    double beatsPerFrame; // 0 while playback stands still
};

static_assert (std::is_trivially_copyable_v<Clock> && sizeof (Clock) == 16);
static_assert (std::is_trivially_copyable_v<Event> && sizeof (Event) == 32);
static_assert (std::is_trivially_copyable_v<Output> && sizeof (Output) == 24);
static_assert (std::is_trivially_copyable_v<Status> && sizeof (Status) == 48);
} // namespace note_scheduler

extern "C"
{
struct NoteScheduler;

/// Null if the rate is not a positive number of frames per second.
NoteScheduler* note_scheduler_create (double sampleRate);
/// Goes on at another rate with the next block, with everything on its beat. What sounds is started once more, as the
/// tracks are made anew for it. Only while the audio thread does not
/// render. False, and nothing is changed, if the rate is not a positive number.
bool note_scheduler_set_sample_rate (NoteScheduler* scheduler, double sampleRate);
/// Only once no other call is running or will follow, the audio thread's included.
void note_scheduler_destroy (NoteScheduler* scheduler);

// From one thread at a time, and at any time. Each takes effect at the start of the next
// block. An answer of false means that the call was refused and changes nothing. To start
// again with new events, call stop, schedule and then play: a block may be rendered between
// any two calls, and what is scheduled while the old run still plays belongs to it.
bool note_scheduler_play (NoteScheduler* scheduler);
bool note_scheduler_stop (NoteScheduler* scheduler);
bool note_scheduler_set_tempo (NoteScheduler* scheduler, double beatsPerMinute);
bool note_scheduler_clear (NoteScheduler* scheduler, std::uint32_t track, double fromBeat);
/// Answers how many events were taken, counted from the first.
std::size_t note_scheduler_schedule (NoteScheduler* scheduler, const note_scheduler::Event* events,
                                     std::size_t count);
note_scheduler::Status note_scheduler_status (const NoteScheduler* scheduler);

// From the audio thread. Fills in `frames` levels, which the host multiplies its output
// by, and answers what happens in the block. The outputs stay until the next call.
const note_scheduler::Output* note_scheduler_render (NoteScheduler* scheduler, float* levels, std::uint32_t frames,
                                                     std::size_t* outputCount);
/// Gives what is left of every ramp once more with the next block, for a track that has been made anew. From the audio
/// thread.
void note_scheduler_repeat_ramps (NoteScheduler* scheduler);
/// Forgets the ramp of a control that something else, such as a hand, has moved on a frame of the block that was rendered
/// last. Before the first block is rendered, or between two, `allFrames` stands for now. From the audio thread.
void note_scheduler_take_over (NoteScheduler* scheduler, std::uint32_t track, std::uint32_t control, std::uint32_t frame);
/// Where the block that was rendered last lies. From the audio thread.
note_scheduler::Clock note_scheduler_clock (const NoteScheduler* scheduler);
}
