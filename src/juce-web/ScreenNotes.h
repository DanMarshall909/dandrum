#pragma once

#include <bitset>
#include <functional>

/// Rules every Dandrum host keeps for notes played from a page.
namespace dandrum::web
{
/// A page's notes end when the host has heard no note call and no heartbeat
/// from it for this long. Pages send a heartbeat each second while a note is held.
inline constexpr double noteLeaseMilliseconds = 2000.0;

/// The notes one page holds, for a host that plays them through a function. A page that stops answering, or
/// goes away, must not leave a note sounding: its notes end when it has been quiet for a lease. Times are in
/// milliseconds from any fixed start. Everything here runs on the host's message thread.
class NoteLease final
{
public:
    /// Starts a note with a velocity above 0, or ends it with a velocity of 0.
    using Play = std::function<void (int note, float velocity)>;
    static constexpr int noteCount = 128;

    explicit NoteLease (Play playToUse) : play (std::move (playToUse)) {}
    ~NoteLease() { releaseAll(); }

    /// Starts the note, or starts it again if this page already holds it.
    void noteOn (int note, float velocity, double now)
    {
        if (! isNote (note))
            return;
        held.set (static_cast<std::size_t> (note));
        play (note, velocity);
        lastHeard = now;
    }

    /// Ends the note if this page started it. Either way the page has been heard from.
    void noteOff (int note, double now)
    {
        if (isNote (note) && held.test (static_cast<std::size_t> (note)))
        {
            held.reset (static_cast<std::size_t> (note));
            play (note, 0.0f);
        }
        lastHeard = now;
    }

    void heartbeat (double now) { lastHeard = now; }

    /// Ends the notes if the page has been quiet for a lease. True if any ended.
    bool expire (double now)
    {
        if (held.none() || now - lastHeard < noteLeaseMilliseconds)
            return false;
        releaseAll();
        return true;
    }

    /// Ends every note this page holds.
    void releaseAll()
    {
        for (std::size_t note = 0; note < held.size(); ++note)
            if (held.test (note))
                play (static_cast<int> (note), 0.0f);
        held.reset();
    }

    bool holdsAny() const noexcept { return held.any(); }

private:
    static bool isNote (int note) noexcept { return note >= 0 && note < noteCount; }

    const Play play;
    std::bitset<noteCount> held;
    double lastHeard = 0.0;
};
} // namespace dandrum::web
