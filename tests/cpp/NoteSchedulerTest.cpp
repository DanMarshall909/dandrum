// Drives the note scheduler through its C interface, as an app's audio callback would.
#include <algorithm>
#include <iostream>
#include <memory>
#include <stdexcept>
#include <string>
#include <utility>
#include <vector>

#include "NoteSchedulerBindings.h"

namespace
{
using namespace note_scheduler;

constexpr double sampleRate = 48000.0;
constexpr double tempo = 120.0;
constexpr std::uint64_t beat = 24000; // frames, at that rate and tempo

void require (bool condition, const std::string& reason)
{
    if (! condition)
        throw std::runtime_error (reason);
}

struct Heard
{
    std::uint64_t frame;
    Output output;
};

/// Owns a scheduler, and keeps all that it gave with frames counted from the start.
struct Host
{
    explicit Host (std::uint32_t blockSize) : block (blockSize)
    {
        require (scheduler != nullptr, "48 kHz is a usable rate");
        require (note_scheduler_set_tempo (scheduler.get(), tempo), "120 is a usable tempo");
    }

    void schedule (const std::vector<Event>& events)
    {
        require (note_scheduler_schedule (scheduler.get(), events.data(), events.size()) == events.size(),
                 "every event is taken");
    }

    void run (std::uint64_t frames)
    {
        std::vector<float> blockLevels (block);
        for (const auto end = rendered + frames; rendered < end;)
        {
            const auto size = static_cast<std::uint32_t> (std::min<std::uint64_t> (block, end - rendered));
            std::size_t count = 0;
            const auto* outputs = note_scheduler_render (scheduler.get(), blockLevels.data(), size, &count);
            for (std::size_t index = 0; index < count; ++index)
                heard.push_back ({ rendered + outputs[index].frame, outputs[index] });
            levels.insert (levels.end(), blockLevels.begin(), blockLevels.begin() + size);
            rendered += size;
        }
    }

    void expect (std::size_t index, std::uint64_t frame, OutputKind kind, std::uint32_t track, std::uint32_t number,
                 float value, std::uint32_t rampFrames = 0) const
    {
        const auto name = "output " + std::to_string (index) + " in blocks of " + std::to_string (block);
        require (index < heard.size(), name + " is missing");
        const auto& [at, output] = heard[index];
        require (at == frame, name + " is on frame " + std::to_string (at) + " and not " + std::to_string (frame));
        require (output.kind == kind, name + " has another kind");
        require (output.track == track && output.number == number, name + " has another track or number");
        require (output.value == value, name + " has the value " + std::to_string (output.value));
        require (output.rampFrames == rampFrames, name + " lasts " + std::to_string (output.rampFrames) + " frames");
    }

    std::unique_ptr<NoteScheduler, decltype (&note_scheduler_destroy)> scheduler {
        note_scheduler_create (sampleRate), &note_scheduler_destroy
    };
    const std::uint32_t block;
    std::uint64_t rendered = 0;
    std::vector<Heard> heard;
    std::vector<float> levels;
};

Event note (std::uint32_t track, double at, std::uint32_t number, double length)
{
    return { EventKind::note, track, at, length, number, 0.5f };
}

void everythingHappensOnItsFrame()
{
    for (const auto block : { 1u, 64u, 511u, 4096u })
    {
        Host host (block);
        host.schedule ({ note (1, 1.0, 60, 0.5), { EventKind::change, 2, 1.0, 2.0, 300, -3.5f }, note (1, 9.0, 61, 1.0) });
        require (note_scheduler_play (host.scheduler.get()), "play is taken");
        host.run (2 * beat);
        host.expect (0, beat, OutputKind::change, 2, 300, -3.5f, 2 * beat);
        host.expect (1, beat, OutputKind::noteStart, 1, 60, 0.5f);
        host.expect (2, beat + beat / 2, OutputKind::noteEnd, 1, 60, 0.0f);

        require (note_scheduler_clear (host.scheduler.get(), 1, 9.0), "clear is taken");
        host.schedule ({ note (1, 2.0, 62, 4.0) });
        host.run (beat);
        host.expect (3, 2 * beat, OutputKind::noteStart, 1, 62, 0.5f);
        const auto status = note_scheduler_status (host.scheduler.get());
        require (status.isPlaying && status.position == 3.0, "the position is 3 beats");

        require (note_scheduler_stop (host.scheduler.get()), "stop is taken");
        host.run (2 * beat);
        host.expect (4, 4 * beat, OutputKind::noteEnd, 1, 62, 0.0f);
        host.expect (5, 4 * beat, OutputKind::fadeOver, allTracks, 0, 0.0f);
        require (host.heard.size() == 6, "nothing else happens");
        require (host.levels[3 * beat] == 1.0f && host.levels[3 * beat + 12000] == 0.5f && host.levels[4 * beat] == 0.0f,
                 "the level falls evenly over half a second");
        require (note_scheduler_status (host.scheduler.get()).position == 0.0, "the position returns to 0");
    }
}

void stopEndsARamp()
{
    Host host (512);
    host.schedule ({ { EventKind::change, 2, 0.0, 4.0, 300, 1.0f } });
    note_scheduler_play (host.scheduler.get());
    host.run (beat);
    note_scheduler_stop (host.scheduler.get());
    host.run (512);
    host.expect (1, beat, OutputKind::rampEnd, 2, 300, 0.0f);
}

void refusedAndLateEventsAreReported()
{
    Host host (512);
    auto* scheduler = host.scheduler.get();
    require (! note_scheduler_set_tempo (scheduler, minimumTempo - 1.0), "too slow");
    require (! note_scheduler_set_tempo (scheduler, maximumTempo + 1.0), "too fast");
    require (note_scheduler_create (0.0) == nullptr, "no scheduler runs at 0 Hz");

    note_scheduler_play (scheduler);
    host.run (2 * beat);
    host.schedule ({ note (1, 1.0, 60, 1.0),
                     { EventKind::change, 1, 1.0, 0.0, 1, 1.0f },
                     { EventKind::change, 1, 1.0, 0.0, 2, 1.0f },
                     { EventKind::change, 1, 1.0, 1.0, 3, 1.0f },
                     { EventKind::change, 1, 1.0, 1.0, 4, 1.0f },
                     { EventKind::change, 1, 1.0, 1.0, 5, 1.0f } });
    host.run (512);
    const auto late = note_scheduler_status (scheduler);
    require (late.lateNotes == 1 && late.lateChanges == 2 && late.lateRamps == 3, "late events are counted by kind");

    const std::vector<Event> many (capacity + 1, note (2, 100.0, 60, 1.0));
    const auto taken = note_scheduler_schedule (scheduler, many.data(), many.size());
    const auto refused = note_scheduler_status (scheduler).refused;
    require (taken == capacity - 4, "a note and three ramps take room, so " + std::to_string (taken) + " fit");
    require (refused == many.size() - taken, std::to_string (refused) + " were refused");
}
} // namespace

int main()
{
    const std::pair<const char*, void (*)()> tests[] {
        { "everything happens on its frame", everythingHappensOnItsFrame },
        { "stop ends a ramp", stopEndsARamp },
        { "refused and late events are reported", refusedAndLateEventsAreReported },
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
            ++failures;
            std::cout << "FAIL " << name << ": " << error.what() << '\n';
        }
    }
    return failures == 0 ? 0 : 1;
}
