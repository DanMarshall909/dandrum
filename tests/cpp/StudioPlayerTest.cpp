// Plays studios from folders of their own, as the host does, and measures what is heard.
#include <cmath>
#include <functional>
#include <iostream>
#include <stdexcept>

#include "AllocationCounter.h"
#include "StudioPlayer.h"

namespace
{
using namespace studio_host;
using Kind = PlannedEvent::Kind;

constexpr double sampleRate = 48000.0;
constexpr int beat = 24000; // frames at the 120 beats per minute a studio starts with
constexpr float bassLevel = 0.4f, drumLevel = 0.1f;
constexpr int fade = 24000;

void require (bool condition, const juce::String& reason)
{
    if (! condition)
        throw std::runtime_error (reason.toStdString());
}

void requireNear (double actual, double expected, const juce::String& reason, double tolerance = 1.0e-4)
{
    require (std::abs (actual - expected) <= tolerance,
             reason + ": expected " + juce::String (expected, 6) + ", got " + juce::String (actual, 6));
}

// A voice that gives exactly 1 while its note is held, so that what is heard says which notes sound.
const juce::String heldVoice = R"(module_definitions:
  - type: held
    ports:
      - { name: audio, direction: output, signal: audio, channels: 1, maps_from: one.out }
    modules:
      - { id: envelope, type: adsr, defaults: { attack: 0, decay: 0, sustain: 1, release: 0 } }
      - { id: one, type: control_to_audio }
    connections:
      - { from: voice.gate, to: envelope.gate }
      - { from: envelope.value, to: one.in }
)";

/// A patch that gives its level while a note is held.
juce::String steady (float level)
{
    return R"(ports:
  - { name: notes, direction: input, signal: event, channels: 1, maps_to: voices.notes }
  - { name: level, direction: input, signal: control, channels: 1, default: )" + juce::String (level) + R"(, min: 0, max: 1, maps_to: out.gain }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: out.audio_out }
)" + heldVoice + R"(modules:
  - { id: voices, type: poly, static: { definition: held, max_voices: 4, allocation: oldest-steal } }
  - { id: out, type: gain }
connections:
  - { from: voices.audio, to: out.audio_in }
)";
}

/// The same, heard once more a second later.
juce::String echoing()
{
    return R"(ports:
  - { name: notes, direction: input, signal: event, channels: 1, maps_to: voices.notes }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: echo.audio_out }
)" + heldVoice + R"(modules:
  - { id: voices, type: poly, static: { definition: held, max_voices: 4, allocation: oldest-steal } }
  - { id: echo, type: echo, static: { channels: 1 }, defaults: { time_left_ms: 0.5, time_right_ms: 0.5, damping_cutoff: 1, feedback: 0, wet: 1, dry: 1 } }
connections:
  - { from: voices.audio, to: echo.audio_in }
)";
}

struct Studio
{
    Studio() { write ("script/main.ts", ""); write ("pages/steps/main.tsx", ""); write ("patches/bass.yaml", steady (bassLevel));
               write ("patches/drums.yaml", steady (drumLevel)); write ("studio.yaml", yaml); }
    ~Studio() { folder.deleteRecursively(); }

    void write (const juce::String& name, const juce::String& text) const
    {
        const auto file = folder.getChildFile (name);
        file.getParentDirectory().createDirectory();
        file.replaceWithText (text, false, false, "\n");
    }

    std::unique_ptr<StudioPlayer> open() const
    {
        const auto studio = readStudio (folder);
        if (const auto* refusal = std::get_if<juce::String> (&studio))
            throw std::runtime_error (refusal->toStdString());
        auto player = std::make_unique<StudioPlayer> (std::get<StudioDescription> (studio));
        require (player->error().isEmpty(), player->error());
        player->prepare (sampleRate);
        return player;
    }

    static inline const juce::String yaml = "studio: 1\ntitle: Test\nscript: script/main.ts\nlive: drums\ntracks:\n"
                                            "  - { name: bass, patch: patches/bass.yaml }\n"
                                            "  - { name: drums, patch: patches/drums.yaml }\n";
    const juce::File folder = juce::File::getSpecialLocation (juce::File::tempDirectory).getNonexistentChildFile ("studio-player-test", {});
};

PlannedEvent note (const juce::String& track, double at, double length = 1.0, int number = 60)
{
    return { Kind::note, track, at, length, number, {}, 1.0f };
}

PlannedEvent change (const juce::String& track, double at, const juce::String& control, float value, double length = 0.0)
{
    return { Kind::change, track, at, length, 0, control, value };
}

/// The left channel of the next `frames`, in blocks of a length that a beat does not divide into.
std::vector<float> listen (StudioPlayer& player, int frames, int block = 511)
{
    std::vector<float> heard;
    while (static_cast<int> (heard.size()) < frames)
    {
        juce::AudioBuffer<float> output (StudioPlayer::outputChannels, juce::jmin (block, frames - static_cast<int> (heard.size())));
        player.render (output);
        heard.insert (heard.end(), output.getReadPointer (0), output.getReadPointer (0) + output.getNumSamples());
    }
    return heard;
}

void require (const juce::StringArray& refused) { require (refused.isEmpty(), refused.joinIntoString (" ")); }

void eachTrackPlaysItsOwnPatch()
{
    const Studio studio;
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 1.0), note ("drums", 3.0) }));
    player->play();
    const auto heard = listen (*player, 4 * beat);
    for (const auto& [name, from, to, expected] : { std::tuple { "nothing at first", 0, beat, 0.0f },
                                                    std::tuple { "the bass on its beat", beat, 2 * beat, bassLevel },
                                                    std::tuple { "nothing between", 2 * beat, 3 * beat, 0.0f },
                                                    std::tuple { "the drums on theirs", 3 * beat, 4 * beat, drumLevel } })
        for (const auto frame : { from, from + 1, (from + to) / 2, to - 1 })
            requireNear (heard[static_cast<std::size_t> (frame)], expected, juce::String (name) + " at frame " + juce::String (frame));
}

void aLevelHalvesItsTrackAlone()
{
    const Studio studio;
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 1.0), note ("drums", 2.0, 1.0) }));
    player->play();
    require (player->setLevel ("bass", 0.5f).isEmpty(), "a level from 0 to 1 is taken");
    requireNear (player->level ("bass"), 0.5f, "it can be read");
    const auto heard = listen (*player, 3 * beat);
    requireNear (heard[beat / 2], bassLevel / 2.0f, "the bass is halved");
    requireNear (heard[2 * beat + beat / 2], drumLevel, "the drums are not");
    require (player->setLevel ("bass", 1.5f).contains ("from 0 to 1"), "a level out of range is refused");
    require (player->setLevel ("base", 0.5f).contains ("bass, drums"), "an unknown track is answered with those there are");
}

void stopFadesAndNothingReturns()
{
    Studio studio;
    studio.write ("patches/bass.yaml", echoing());

    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 2.0) })); // its echo lasts until beat 4
    player->play();
    const auto before = listen (*player, 2 * beat + 2000);
    requireNear (before.back(), 1.0f, "the echo sounds when Stop is pressed");
    player->stop();
    const auto heard = listen (*player, 6 * beat);
    requireNear (heard[fade / 4], 0.75f, "a quarter of the fade");
    requireNear (heard[fade / 2], 0.5f, "half of it");
    for (std::size_t frame = fade; frame < heard.size(); ++frame)
        require (juce::exactlyEqual (heard[frame], 0.0f), "silence at frame " + juce::String (frame));
    require (! player->status().isPlaying, "it has stopped");
}

void aControlIsRampedByItsName()
{
    const Studio studio;
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 4.0), change ("bass", 1.0, "level", 0.8f, 1.0) }));
    player->play();
    const auto heard = listen (*player, 3 * beat);
    requireNear (heard[beat], bassLevel, "until its beat");
    requireNear (heard[beat + beat / 2], 0.6f, "half way");
    requireNear (heard[2 * beat + 10], 0.8f, "at its end");
}

void whatCannotBePlannedIsRefused()
{
    const Studio studio;
    auto player = studio.open();
    const auto refused = player->schedule ({ note ("base", 0.0), change ("bass", 0.0, "cutoff", 0.5f), change ("bass", 0.0, "level", 2.0f),
                                             note ("bass", -1.0), note ("bass", 0.0) });
    require (refused.size() == 4, "each bad event alone is refused: " + refused.joinIntoString (" | "));
    require (refused[0].contains ("base") && refused[0].contains ("bass, drums"), refused[0]);
    require (refused[1].contains ("bass") && refused[1].contains ("cutoff") && refused[1].contains ("level"), refused[1]);
    require (refused[2].contains ("0") && refused[2].contains ("1"), refused[2]);
    require (refused[3].contains ("-1") && refused[3].contains ("0 or later"), refused[3]);
}

void whatWaitsIsTakenBack()
{
    const Studio studio;
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 1.0), note ("drums", 1.0) }));
    require (player->takeBack ("bass", 0.5), "one track's");
    require (! player->takeBack ("base", 0.5), "a track that is not there has nothing");
    player->play();
    requireNear (listen (*player, beat + 100).back(), drumLevel, "the other track's stays");
    require (player->schedule ({ note ("bass", 3.0), note ("drums", 3.0) }));
    require (player->takeBack ({}, 3.0), "all tracks'");
    requireNear (listen (*player, 2 * beat).back(), 0.0f, "nothing is left");
}

void aKeyPlaysTheLiveTrackInTheNextBlock()
{
    const Studio studio;
    auto player = studio.open();
    listen (*player, 512);
    player->playKey (juce::MidiMessage::noteOn (3, 64, juce::uint8 { 100 }).withTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001));
    requireNear (listen (*player, 512, 512).back(), drumLevel, "the live track alone sounds, with the transport stopped");
}

void aTempoIsKeptWhenTheRateChanges()
{
    const Studio studio;
    auto player = studio.open();
    require (player->setTempo (60.0) && ! player->setTempo (1000.0), "only a tempo in range is taken");
    player->prepare (96000.0);
    require (player->schedule ({ note ("bass", 1.0) }));
    player->play();
    const auto heard = listen (*player, 96100);
    requireNear (heard[95999], 0.0f, "a beat is a second");
    requireNear (heard[96000], bassLevel, "at the new rate");
}

void aPatchThatCannotLoadIsNamed()
{
    const Studio studio;
    studio.write ("patches/drums.yaml", "ports: nonsense");
    const StudioPlayer player (std::get<StudioDescription> (readStudio (studio.folder)));
    require (player.error().contains ("drums"), player.error());
}

void aRefusedStudioSaysWhy()
{
    const Studio studio;
    studio.write ("studio.yaml", Studio::yaml.replace ("name: drums", "name: bass"));
    const auto answer = readStudio (studio.folder);
    require (std::holds_alternative<juce::String> (answer) && std::get<juce::String> (answer).contains ("two tracks"), "it is refused");
}

void renderingDoesNotAllocate()
{
    const Studio studio;
    auto player = studio.open();
    std::vector<PlannedEvent> events;
    for (int step = 0; step < 64; ++step)
    {
        events.push_back (note (step % 2 == 0 ? "bass" : "drums", step * 0.01, 0.01, 30 + step));
        events.push_back (change ("bass", step * 0.02, "level", static_cast<float> (step) / 64.0f, 0.01));
    }
    require (player->schedule (events));
    player->play();
    juce::AudioBuffer<float> output (StudioPlayer::outputChannels, 3000);
    player->render (output);
    allocations = 0;
    countAllocations = true;
    player->render (output);
    countAllocations = false;
    require (allocations == 0, "allocations: " + juce::String (allocations.load()));
}
} // namespace

int main()
{
    const juce::ScopedJuceInitialiser_GUI juce;
    const std::pair<const char*, std::function<void()>> tests[] = {
        { "each track plays its own patch", eachTrackPlaysItsOwnPatch },
        { "a level halves its track alone", aLevelHalvesItsTrackAlone },
        { "stop fades and nothing returns", stopFadesAndNothingReturns },
        { "a control is ramped by its name", aControlIsRampedByItsName },
        { "what cannot be planned is refused", whatCannotBePlannedIsRefused },
        { "what waits is taken back", whatWaitsIsTakenBack },
        { "a key plays the live track in the next block", aKeyPlaysTheLiveTrackInTheNextBlock },
        { "a tempo is kept when the rate changes", aTempoIsKeptWhenTheRateChanges },
        { "a patch that cannot load is named", aPatchThatCannotLoadIsNamed },
        { "a refused studio says why", aRefusedStudioSaysWhy },
        { "rendering does not allocate", renderingDoesNotAllocate },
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
