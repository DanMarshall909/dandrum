#pragma once

#include <algorithm>
#include <cstdint>
#include <optional>
#include <vector>

#include <juce_core/juce_core.h>

namespace studio_host
{
/// Decides which beats a script is to be asked for, so that each is covered by exactly one answer in force and a
/// set time past the playhead is always covered. Times are in beats from Play. It asks for one span at a time.
class LookAhead final
{
public:
    struct Span
    {
        std::uint64_t id;
        double from, to;
        juce::String track; // the one track the answer is for, or empty for all

        bool holds (double beat) const noexcept { return beat >= from && beat < to; }
    };

    /// Starts at a beat with nothing after it covered.
    void begin (double beat = 0.0)
    {
        covered = beat;
        gaps.clear();
        asked.reset();
    }

    /// The next span to ask for, if the playhead and `ahead` beats more are not covered and no answer is awaited.
    std::optional<Span> next (double playhead, double ahead)
    {
        if (asked.has_value())
            return std::nullopt;
        if (! gaps.empty())
        {
            asked = gaps.front();
            gaps.erase (gaps.begin());
        }
        else if (covered < playhead + ahead)
            // Half as much again, so that the script is not asked for a sliver at every look.
            asked = Span { 0, covered, playhead + ahead * 1.5, {} };
        else
            return std::nullopt;
        asked->id = ++lastId;
        return asked;
    }

    /// The span that an answer is for, which is covered from now on. Nothing if the answer is no longer wanted.
    std::optional<Span> answered (std::uint64_t id)
    {
        if (! asked.has_value() || asked->id != id)
            return std::nullopt;
        if (asked->to > covered)
            covered = asked->to;
        return std::exchange (asked, std::nullopt);
    }

    /// Asks again for what was asked for and will not be answered.
    void askAgain()
    {
        if (asked.has_value() && asked->to <= covered)
            gaps.insert (gaps.begin(), *asked); // a gap that was being filled is one again
        asked.reset();
    }

    /// Whether the script need not be asked for anything yet.
    bool isAhead (double playhead, double ahead) const noexcept
    {
        return ! asked.has_value() && gaps.empty() && covered >= playhead + ahead;
    }

    /// Takes back the answers from a beat on, for one track or with an empty name for all. What was asked for and
    /// not answered is asked for again, as the answer may be from before the change.
    void retake (double from, const juce::String& track)
    {
        askAgain();
        if (track.isNotEmpty())
        {
            if (from < covered)
            {
                // Within another gap of the track, or of all, it would be answered twice.
                cut (from, track);
                gaps.push_back ({ 0, from, covered, track });
            }
            return;
        }
        cut (from, {});
        covered = std::min (covered, from);
    }

private:
    /// Ends the gaps of a track, or with an empty name of every track, at `from`.
    void cut (double from, const juce::String& track)
    {
        for (auto& gap : gaps)
            if (track.isEmpty() || gap.track == track)
                gap.to = std::min (gap.to, from);
        gaps.erase (std::remove_if (gaps.begin(), gaps.end(), [] (const auto& gap) { return gap.to <= gap.from; }), gaps.end());
    }

    double covered = 0.0;
    std::vector<Span> gaps; // before `covered`; each is for one track
    std::optional<Span> asked;
    std::uint64_t lastId = 0;
};
} // namespace studio_host
