// The spans a script is asked for, and that no beat of a track is ever answered twice or not at all.
#include <functional>
#include <iostream>
#include <map>
#include <random>
#include <stdexcept>

#include "LookAhead.h"

namespace
{
using studio_host::LookAhead;
constexpr double ahead = 0.5;

void require (bool condition, const juce::String& reason)
{
    if (! condition)
        throw std::runtime_error (reason.toStdString());
}

void requireSpan (const std::optional<LookAhead::Span>& span, double from, double to, const juce::String& track, const juce::String& reason)
{
    require (span.has_value(), reason + ": a span is asked for");
    require (juce::approximatelyEqual (span->from, from) && juce::approximatelyEqual (span->to, to) && span->track == track,
             reason + ": got " + juce::String (span->from) + " to " + juce::String (span->to) + " for \"" + span->track + "\"");
}

void asksAheadOfThePlayheadOneSpanAtATime()
{
    LookAhead look;
    look.begin();
    const auto first = look.next (0.0, ahead);
    requireSpan (first, 0.0, 0.75, {}, "the first");
    require (! look.next (0.1, ahead).has_value(), "nothing more until it is answered");
    require (look.answered (first->id).has_value(), "it is answered");
    require (! look.next (0.25, ahead).has_value(), "enough is covered");
    requireSpan (look.next (0.3, ahead), 0.75, 1.05, {}, "the next begins where it ended");
}

void anAnswerCountsOnce()
{
    LookAhead look;
    look.begin();
    const auto span = look.next (0.0, ahead);
    require (look.answered (span->id).has_value() && ! look.answered (span->id).has_value(), "the second is not wanted");
}

void aSlowAnswerLeavesNoBeatOut()
{
    LookAhead look;
    look.begin();
    const auto first = look.next (0.0, ahead);
    require (! look.next (9.0, ahead).has_value(), "it is waited for");
    look.answered (first->id);
    requireSpan (look.next (9.0, ahead), 0.75, 9.75, {}, "what was missed is asked for");
}

void takingBackAsksAgainFromThatBeat()
{
    LookAhead look;
    look.begin();
    look.answered (look.next (0.0, 2.0)->id); // covers 3 beats
    look.retake (1.0, {});
    requireSpan (look.next (0.5, 2.0), 1.0, 3.5, {}, "from the beat on");
}

void takingBackWhileAnAnswerIsAwaited()
{
    LookAhead look;
    look.begin();
    const auto old = look.next (0.0, 2.0);
    look.retake (1.0, {});
    require (! look.answered (old->id).has_value(), "the old answer is not wanted");
    requireSpan (look.next (0.0, 2.0), 0.0, 3.0, {}, "all of it is asked for again");
}

void oneTrackIsTakenBackAlone()
{
    LookAhead look;
    look.begin();
    look.answered (look.next (0.0, 2.0)->id);
    look.retake (1.0, "bass");
    const auto gap = look.next (0.0, 2.0);
    requireSpan (gap, 1.0, 3.0, "bass", "its gap");
    look.retake (2.0, "bass"); // again, while that is asked for
    requireSpan (look.next (0.0, 2.0), 1.0, 2.0, "bass", "the part before is asked for again");
    look.retake (5.0, "drums");
}

void startingAgainForgetsWhatWas()
{
    LookAhead look;
    look.begin();
    const auto old = look.next (0.0, 2.0);
    look.retake (1.0, "bass");
    look.begin();
    require (! look.answered (old->id).has_value(), "an answer from before");
    requireSpan (look.next (0.0, ahead), 0.0, 0.75, {}, "the first again");
}

/// Plays a long session of random retakes and late answers against a plain model: for each slice of a beat and each
/// track, how many answers are in force.
void everyBeatIsCoveredOnce()
{
    constexpr int slices = 16; // of a beat
    const juce::StringArray tracks { "bass", "drums" };
    for (unsigned seed = 0; seed < 200; ++seed)
    {
        std::mt19937 random (seed);
        const auto pick = [&] (int count) { return static_cast<int> (random() % static_cast<unsigned> (count)); };
        LookAhead look;
        look.begin();
        std::map<std::pair<juce::String, int>, int> inForce;
        std::optional<LookAhead::Span> waiting;
        const auto sliceOf = [] (double beat) { return static_cast<int> (std::lround (beat * slices)); };
        const auto answer = [&] (std::uint64_t id) {
            const auto span = look.answered (id);
            for (const auto& track : tracks)
                if (span.has_value() && (span->track.isEmpty() || span->track == track))
                    for (int slice = sliceOf (span->from); slice < sliceOf (span->to); ++slice)
                        require (++inForce[{ track, slice }] == 1, "seed " + juce::String (seed) + ": " + track
                                                                       + " is answered twice at slice " + juce::String (slice));
        };
        for (int step = 0; step < 400; ++step)
        {
            const auto playhead = step / static_cast<double> (slices);
            if (pick (12) == 0)
            {
                const auto track = pick (2) == 0 ? juce::String() : tracks[pick (2)];
                const auto from = playhead + pick (20) / static_cast<double> (slices);
                look.retake (from, track);
                for (auto& [key, count] : inForce)
                    if ((track.isEmpty() || key.first == track) && key.second >= sliceOf (from))
                        count = 0;
            }
            if (! waiting.has_value())
                waiting = look.next (playhead, 1.0);
            if (waiting.has_value() && pick (3) != 0)
                answer (std::exchange (waiting, std::nullopt)->id);
        }
        // Everything still asked for is answered.
        for (; waiting.has_value(); waiting = look.next (25.0, 1.0))
            answer (waiting->id);
        for (auto span = look.next (25.0, 1.0); span.has_value(); span = look.next (25.0, 1.0))
            answer (span->id);
        for (const auto& track : tracks)
            for (int slice = 0; slice < 26 * slices; ++slice)
                require (inForce[{ track, slice }] == 1, "seed " + juce::String (seed) + ": " + track + " has no answer at slice " + juce::String (slice));
    }
}
} // namespace

int main()
{
    const std::pair<const char*, std::function<void()>> tests[] = {
        { "asks ahead of the playhead, one span at a time", asksAheadOfThePlayheadOneSpanAtATime },
        { "an answer counts once", anAnswerCountsOnce },
        { "a slow answer leaves no beat out", aSlowAnswerLeavesNoBeatOut },
        { "taking back asks again from that beat", takingBackAsksAgainFromThatBeat },
        { "taking back while an answer is awaited", takingBackWhileAnAnswerIsAwaited },
        { "one track is taken back alone", oneTrackIsTakenBackAlone },
        { "starting again forgets what was", startingAgainForgetsWhatWas },
        { "every beat is covered once", everyBeatIsCoveredOnce },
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
