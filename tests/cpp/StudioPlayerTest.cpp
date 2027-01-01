// Plays studios from folders of their own, as the host does, and measures what is heard.
#include "AllocationCounter.h"
#include "TestStudio.h"

namespace
{
using namespace studio_host;
using namespace studio_checks;
using studio_checks::require; // or the one below would hide it
using Kind = PlannedEvent::Kind;

PlannedEvent note (const juce::String& track, double at, double length = 1.0, int number = 60)
{
    return { Kind::note, track, at, length, number, {}, 1.0f };
}

PlannedEvent change (const juce::String& track, double at, const juce::String& control, float value, double length = 0.0)
{
    return { Kind::change, track, at, length, 0, control, value };
}

void require (const juce::StringArray& refused) { require (refused.isEmpty(), refused.joinIntoString (" ")); }

StudioDescription read (const Studio& studio)
{
    const auto description = readStudio (studio.folder);
    if (const auto* refusal = std::get_if<juce::String> (&description))
        throw std::runtime_error (refusal->toStdString());
    return std::get<StudioDescription> (description);
}

/// Longer than a block takes a sound card, so that a message before it is heard from early in the next one.
constexpr int pressMilliseconds = 30;

/// Gives a message from a pad or a knob, to be heard in the next block.
void press (StudioPlayer& player, const juce::MidiMessage& message)
{
    player.playKey (message.withTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001));
    juce::Thread::sleep (pressMilliseconds);
}
const auto knob = [] (int value) { return juce::MidiMessage::controllerEvent (1, 74, value); };
const auto hit = [] (float velocity = 1.0f) { return juce::MidiMessage::noteOn (1, 36, velocity); };
const auto letGo = [] { return juce::MidiMessage::noteOff (1, 36); };
constexpr int oneBlock = 1024; // a control and a level have glided to their value by its end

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

void whatPlaysGoesOnWithAnotherSoundCard()
{
    constexpr int fasterBeat = 2 * beat;
    const Studio studio;
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 2.0), note ("bass", 3.0, 1.0) }));
    player->setControl ("bass", "level", 0.25f);
    player->play();
    listen (*player, beat);

    player->audioDeviceStopped();
    player->prepare (sampleRate);
    requireNear (listen (*player, beat / 2).back(), 0.25f, "the same rate: the note is still held, and the control where it was");

    player->audioDeviceStopped();
    player->prepare (44100.0); // a card that goes again before it has played
    player->audioDeviceStopped();
    player->prepare (2.0 * sampleRate); // at beat 1.5
    requireNear (player->controlValues ("bass").front().second, 0.25f, "a control stays where it was moved to");
    require (player->status().isPlaying, "it plays on");
    const auto heard = listen (*player, 3 * fasterBeat);
    const auto next = fasterBeat * 3 / 2;
    requireNear (heard[1000], 0.25f, "the note that sounded goes on");
    requireNear (heard[fasterBeat / 2 - 1], 0.25f, "until it is due");
    requireNear (heard[fasterBeat / 2 + 1], 0.0f, "and no longer");
    requireNear (heard[static_cast<std::size_t> (next) - 1], 0.0f, "nothing before the next note");
    requireNear (heard[static_cast<std::size_t> (next) + 1000], 0.25f, "which is on its beat at the new rate");
    requireNear (heard[static_cast<std::size_t> (next + fasterBeat) + 1], 0.0f, "and ends on its own");
    require (player->silentTracks().isEmpty(), "nothing is wrong");
}

void aKeyEndsWhereItBegan()
{
    const auto down = juce::MidiMessage::noteOn (1, 64, 1.0f), up = juce::MidiMessage::noteOff (1, 64);
    for (const auto& change : { juce::String ("live: bass"), juce::String ("live: drums\nbindings:\n  - { from: { note: 64 }, through: toggle, to: { mute: bass } }") })
        for (const auto isStruckAgain : { false, true })
        {
            const Studio studio;
            auto player = studio.open();
            press (*player, down);
            requireNear (listen (*player, oneBlock, oneBlock).back(), drumLevel, "a key is held");
            studio.write ("studio.yaml", Studio::yaml.replace ("live: drums", change));
            require (player->setTracks (read (studio)).error.isEmpty(), "another is saved under it");
            requireNear (listen (*player, oneBlock, oneBlock).back(), drumLevel, "it is held still");
            if (isStruckAgain)
            {
                press (*player, down);
                requireNear (listen (*player, oneBlock, oneBlock).back(), change == "live: bass" ? bassLevel : 0.0f, "struck again it is the new one's alone: " + change);
            }
            press (*player, up);
            requireNear (listen (*player, oneBlock, oneBlock).back(), 0.0f, "let go, nothing sounds: " + change);
        }
}

void aRampGoesOnWhenItsPatchIsSaved()
{
    const Studio studio;
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 4.0), note ("bass", 2.5, 4.0, 62), change ("bass", 0.0, "level", 1.0f, 4.0) }));
    player->play();
    listen (*player, 2 * beat, 480);
    require (player->reloadPatch ("bass").isEmpty(), "the patch is saved in the middle of it");
    const auto heard = listen (*player, 3 * beat, 480);
    requireNear (heard[static_cast<std::size_t> (beat)], 0.85f, "it goes on its way", 2.0e-3);
    requireNear (heard[static_cast<std::size_t> (2 * beat) + 100], 1.0f, "and arrives");
}

void aNewDefaultIsHeardUntilTheControlIsMoved()
{
    const Studio studio;
    studio.bind ({ "{ from: { control: 74 }, to: { track: bass, control: level } }" });
    auto player = studio.open();
    std::vector<PlannedEvent> events { change ("bass", 32.0, "level", 1.0f) };
    for (int at = 0; at < 8; ++at)
        events.push_back (note ("bass", at, 0.75));
    require (player->schedule (events));
    player->play();
    const auto inTheNextBeat = [&] { return listen (*player, beat, 480)[beat / 2]; };
    const auto save = [&] (float level) {
        studio.write ("patches/bass.yaml", steady (level));
        require (player->reloadPatch ("bass").isEmpty(), "it is saved");
    };
    requireNear (inTheNextBeat(), bassLevel, "as the patch has it");
    save (0.8f);
    requireNear (inTheNextBeat(), 0.8f, "a control that is bound and scheduled, and that nothing has moved yet");
    press (*player, knob (0));
    requireNear (inTheNextBeat(), 0.0f, "a knob moves it");
    for (const auto level : { 0.6f, 0.7f })
    {
        save (level);
        requireNear (inTheNextBeat(), 0.0f, "it stays there, however often the patch is saved");
    }
}

void aControlThatWasGoneBeginsAnew()
{
    const juce::String ways[] = { steady (0.4f).replace ("name: level", "name: volume"), steady (0.4f).replace ("min: 0, max: 1", "min: 0.2, max: 0.5") };
    for (const auto& without : ways)
    {
        const Studio studio;
        auto player = studio.open();
        const auto save = [&] (const juce::String& patch) {
            studio.write ("patches/bass.yaml", patch);
            require (player->reloadPatch ("bass").isEmpty(), "it is saved");
            listen (*player, 2 * oneBlock, oneBlock);
        };
        const auto level = [&] { return player->controlValues ("bass").front().second; };
        player->setControl ("bass", "level", 0.1f);
        listen (*player, 2 * oneBlock, oneBlock);
        requireNear (level(), 0.1f, "it is moved");
        for (const auto& patch : { without, steady (0.5f) })
            save (patch);
        requireNear (level(), 0.5f, "it is back, where the patch has it");
        save (steady (0.8f));
        requireNear (level(), 0.8f, "and follows the patch until it is moved again");
    }
}

void aControlTakenFromARampStaysInTheHand()
{
    const juce::String bound = "{ from: { control: 74 }, to: { track: bass, control: level } }";
    using Saves = std::function<void (const Studio&, StudioPlayer&)>;
    const std::pair<const char*, Saves> ways[] = {
        { "its own patch is saved", [] (const auto&, auto& player) { require (player.reloadPatch ("bass").isEmpty(), "saved"); } },
        { "another patch is saved", [] (const auto&, auto& player) { require (player.reloadPatch ("drums").isEmpty(), "saved"); } },
        { "studio.yaml is saved", [] (const auto& studio, auto& player) { require (player.setTracks (read (studio)).error.isEmpty(), "saved"); } },
        { "the tempo changes", [] (const auto&, auto& player) { require (player.setTempo (121.0), "set"); } },
        { "the sound card is another", [] (const auto&, auto& player) { player.audioDeviceStopped(); player.prepare (44100.0); } },
    };
    for (const auto& [way, save] : ways)
        for (const auto isBound : { false, true })
        {
            const Studio studio;
            studio.bind ({ bound });
            auto player = studio.open();
            require (player->schedule ({ note ("bass", 0.0, 64.0), change ("bass", 0.0, "level", 1.0f, 8.0) }));
            player->play();
            listen (*player, beat, 480);
            if (isBound)
                press (*player, knob (0));
            else
                player->setControl ("bass", "level", 0.0f);
            requireNear (listen (*player, 2 * oneBlock, oneBlock).back(), 0.0f, "a hand turns it down");
            save (studio, *player);
            for (const auto sample : listen (*player, 2 * beat, 480))
                requireNear (sample, 0.0f, juce::String ("it stays down when ") + way + (isBound ? ", turned by a knob" : ", turned by a page"));
        }
}

void aKeyLetGoWhileNothingPlaysIsEnded()
{
    constexpr int shortBlock = 64;
    const Studio studio;
    auto player = studio.open();
    const auto key = [&] (bool isDown) {
        player->playKey ((isDown ? juce::MidiMessage::noteOn (1, 64, 1.0f) : juce::MidiMessage::noteOff (1, 64)).withTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001));
    };
    key (true);
    requireNear (listen (*player, oneBlock, shortBlock).back(), drumLevel, "a key is held");
    player->audioDeviceStopped();
    key (false);
    player->prepare (sampleRate);
    requireNear (listen (*player, oneBlock, shortBlock).back(), 0.0f, "let go while the sound card was changed");
    key (true);
    requireNear (listen (*player, oneBlock, shortBlock).back(), drumLevel, "it plays again");
    key (false);
    juce::Thread::sleep (200); // longer than the queue keeps a message for blocks as short as these
    requireNear (listen (*player, oneBlock, shortBlock).back(), 0.0f, "let go while the sound card stood still");
}

void aPatchIsJudgedAtTheSoundCardsRate()
{
    constexpr double cardRate = 44100.0;
    const Studio studio;
    writeSampler (studio, cardRate);
    StudioPlayer player (std::get<StudioDescription> (readStudio (studio.folder)), cardRate);
    require (player.error().isEmpty(), "its samples have the card's rate: " + player.error());
    player.prepare (cardRate);
    const auto strike = [&] { press (player, juce::MidiMessage::noteOn (1, 60, 1.0f)); return listen (player, oneBlock, oneBlock); };
    require (strike().back() > 0.1f, "it sounds");

    player.audioDeviceStopped();
    player.prepare (sampleRate);
    const auto silent = player.silentTracks();
    require (silent.size() == 1 && silent[0].contains ("drums") && silent[0].contains ("48000"), "it is told: " + silent.joinIntoString (" | "));
    requireNear (strike().back(), 0.0f, "and silent rather than out of tune");
    require (player.schedule ({ note ("bass", 0.0) }));
    player.play();
    requireNear (listen (player, oneBlock, oneBlock).back(), bassLevel, "the others play");

    player.audioDeviceStopped();
    player.prepare (cardRate);
    player.stop();
    listen (player, static_cast<int> (cardRate));
    require (strike().back() > 0.1f && player.silentTracks().isEmpty(), "with the first card it is back");
}

void theFadeIsALineToItsEnd()
{
    for (const auto blockSize : { 64, 511, 512, 1024, 4096 })
    {
        const Studio studio;
        auto player = studio.open();
        require (player->schedule ({ note ("bass", 0.0, 64.0) }));
        player->play();
        listen (*player, 5000, blockSize);
        player->stop();
        const auto heard = listen (*player, 2 * fade, blockSize);
        for (int frame = 0; frame < 2 * fade; ++frame)
            requireNear (heard[static_cast<std::size_t> (frame)], bassLevel * juce::jmax (0.0, 1.0 - frame / static_cast<double> (fade)),
                         "blocks of " + juce::String (blockSize) + ", frame " + juce::String (frame), 1.0e-5);
    }
}

void aNoteIsEndedOnce()
{
    const Studio studio;
    const juce::String held = "{ from: { note: 40 }, to: { track: drums, note: 50 } }",
                       knobbed = "{ from: { control: 74 }, to: { track: bass, control: level } }";
    studio.bind ({ held });
    auto player = studio.open();
    press (*player, juce::MidiMessage::noteOn (1, 40, 1.0f));
    requireNear (listen (*player, oneBlock, oneBlock).back(), drumLevel, "a pad holds a note");
    studio.bind ({});
    require (player->setTracks (read (studio)).error.isEmpty(), "its binding goes");
    studio.bind ({ knobbed });
    require (player->setTracks (read (studio)).error.isEmpty(), "and another comes before a block was played");
    requireNear (listen (*player, oneBlock, oneBlock).back(), 0.0f, "the note is ended all the same");
    press (*player, juce::MidiMessage::noteOn (1, 50, 1.0f)); // of the live track
    requireNear (listen (*player, oneBlock, oneBlock).back(), drumLevel, "the same note again");
    studio.bind ({});
    require (player->setTracks (read (studio)).error.isEmpty(), "with each later change");
    requireNear (listen (*player, oneBlock, oneBlock).back(), drumLevel, "it is held");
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



void aKnobMovesAControlInItsBlock()
{
    const Studio studio;
    studio.bind ({ "{ from: { control: 74 }, to: { track: bass, control: level } }" });
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 64.0) }));
    player->play();
    requireNear (listen (*player, oneBlock, oneBlock).back(), bassLevel, "until it is turned");
    for (const auto value : { 0, 100, 127, 31 })
    {
        press (*player, knob (value));
        requireNear (listen (*player, oneBlock, oneBlock).back(), static_cast<float> (value) / 127.0f, "each message in its own block");
    }
    requireNear (listen (*player, oneBlock).back(), 31.0f / 127.0f, "it stays there, and the drums are not played by the knob");
}

void aPadMutesOnTheBar()
{
    const Studio studio;
    studio.bind ({ "{ from: { note: 36 }, through: toggle, to: { mute: bass }, when: bar }" });
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 64.0), note ("drums", 0.0, 64.0) }));
    player->play();
    auto heard = listen (*player, 2 * beat + 100);
    const auto pressPad = [&] (int frames) {
        press (*player, hit());
        press (*player, letGo());
        const auto more = listen (*player, frames);
        heard.insert (heard.end(), more.begin(), more.end());
    };
    pressPad (4 * beat); // in the middle of the first bar
    pressPad (4 * beat); // and of the second
    const auto expect = [&] (int from, int to, float level, const juce::String& reason) {
        for (int frame = from; frame < to; ++frame)
            requireNear (heard[static_cast<std::size_t> (frame)], level, reason + " at frame " + juce::String (frame));
    };
    expect (0, 4 * beat, bassLevel + drumLevel, "both until the bar");
    expect (4 * beat, 8 * beat, drumLevel, "the drums alone from its first frame");
    expect (8 * beat, 10 * beat, bassLevel + drumLevel, "both again from the next one");
}

void aPadPlaysANoteOnATrack()
{
    const Studio studio;
    studio.write ("patches/bass.yaml", playedLevel (0.8f));
    studio.bind ({ "{ from: { note: 36 }, to: { track: bass, note: 60 } }" });
    auto player = studio.open();
    listen (*player, oneBlock);
    for (const auto velocity : { 1.0f, 0.25f })
    {
        press (*player, hit (velocity));
        requireNear (listen (*player, oneBlock, oneBlock).back(), 0.8f * velocity, "in the block of the hit, on the bass alone", 0.005);
        press (*player, letGo());
        requireNear (listen (*player, oneBlock, oneBlock).back(), 0.0f, "until it is let go");
    }
    press (*player, juce::MidiMessage::noteOn (1, 40, 1.0f));
    requireNear (listen (*player, oneBlock, oneBlock).back(), drumLevel, "another key plays the live track");
}

void aPadSetsALevelOnItsFrame()
{
    const Studio studio;
    studio.bind ({ "{ from: { control: 74 }, to: { level: bass }, when: beat }" });
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 64.0) }));
    player->play();
    listen (*player, beat / 2);
    press (*player, knob (0));
    const auto heard = listen (*player, beat);
    requireNear (heard[beat / 2 - 1], bassLevel, "until the beat");
    require (heard[beat / 2 + 10] < bassLevel && heard[beat / 2 + 10] > 0.0f, "it glides from there");
    requireNear (heard[beat / 2 + oneBlock], 0.0f, "and is there");
    requireNear (player->level ("bass"), 0.0f, "it can be read");
}

void whatIsNotThePlayersOwnIsHandedOver()
{
    const Studio studio;
    studio.bind ({ "{ from: { control: 74 }, through: { steps: 4 }, to: { value: scene } }", "{ from: { note: 36 }, to: play }",
                   "{ from: { control: 74 }, to: tempo }" });
    auto player = studio.open();
    press (*player, knob (70));
    listen (*player, oneBlock);
    press (*player, hit());
    listen (*player, oneBlock);
    const auto bound = player->takeBound();
    require (bound.size() == 3, "three things happened: " + juce::String (bound.size()));
    require (bound[0].kind == BindingActionKind::value && bound[0].name == "scene", "the value by its name");
    requireNear (bound[0].value, 3.0, "the third of four steps");
    requireNear (bound[1].value, 20.0 + 280.0 * 70.0 / 127.0, "a tempo within its range", 0.001);
    require (bound[1].kind == BindingActionKind::tempo && bound[2].kind == BindingActionKind::play, "and Play");
    require (player->takeBound().empty(), "each once");
}

void aBindingToAMissingControlIsRefused()
{
    const Studio studio;
    studio.bind ({ "{ from: { note: 36 }, to: play }", "{ from: { control: 74 }, to: { track: bass, control: cutoff } }" });
    const StudioPlayer player (read (studio));
    for (const auto* part : { "studio.yaml", "binding 2", "\"cutoff\"", "\"bass\"", "It has: level" })
        require (player.error().contains (part), juce::String (part) + " is named: " + player.error());
}

void bindingsFollowTheStudio()
{
    const Studio studio;
    const juce::String mute = "{ from: { note: 36 }, through: toggle, to: { mute: bass } }",
                       held = "{ from: { note: 40 }, to: { track: drums, note: 50 } }",
                       knobbed = "{ from: { control: 74 }, to: { track: bass, control: level } }";
    studio.bind ({ mute, held });
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 64.0) }));
    player->play();
    press (*player, hit());
    press (*player, juce::MidiMessage::noteOn (1, 40, 1.0f));
    requireNear (listen (*player, oneBlock, oneBlock).back(), drumLevel, "the bass is muted and a drum is held");
    require (player->isMuted ("bass") && ! player->isMuted ("drums"), "it can be read");

    studio.bind ({ knobbed, mute, held });
    require (player->setTracks (read (studio)).error.isEmpty(), "a binding is added");
    requireNear (listen (*player, oneBlock, oneBlock).back(), drumLevel, "nothing else changes");
    studio.write ("patches/other.yaml", steady (0.3f));
    studio.write ("studio.yaml", Studio::yaml.replace ("bass.yaml", "other.yaml"));
    require (player->setTracks (read (studio)).error.isEmpty(), "all are removed, and the patch is another");
    listen (*player, oneBlock, oneBlock);
    require (! player->isMuted ("bass"), "no pad could unmute it any more");
    press (*player, juce::MidiMessage::noteOff (1, 60)); // of the live track
    requireNear (listen (*player, oneBlock, oneBlock).back(), 0.0f, "nor end the drum");
}

void aPatchLosesAControlThatIsBound()
{
    const Studio studio;
    studio.bind ({ "{ from: { control: 74 }, to: { track: drums, control: level } }" });
    auto player = studio.open();
    studio.write ("patches/drums.yaml", steady (0.2f).replace ("name: level", "name: volume"));
    require (player->reloadPatch ("drums").isEmpty(), "the patch is good");
    require (player->bindingError().contains ("\"level\"") && player->bindingError().contains ("It has: volume"), player->bindingError());
    press (*player, knob (127));
    press (*player, juce::MidiMessage::noteOn (1, 40, 1.0f));
    requireNear (listen (*player, oneBlock, oneBlock).back(), 0.2f, "it plays, and the knob does nothing");
    studio.bind ({ "{ from: { control: 74 }, to: { track: drums, control: volume } }" });
    require (player->setTracks (read (studio)).error.isEmpty() && player->bindingError().isEmpty(), "put right");
    press (*player, knob (127));
    requireNear (listen (*player, oneBlock, oneBlock).back(), 1.0f, "it turns");
}

const juce::String square = "fn process(ctx) { let value = ctx.controls.value; ctx.control(\"value\", value * value); }",
                   squared = "{ from: { control: 74 }, through: { script: shapes/square.rhai }, to: { track: bass, control: level } }";

/// What the end of the next block is at, once nothing went wrong in a script.
float endOfBlock (StudioPlayer& player)
{
    const auto last = listen (player, oneBlock, oneBlock).back();
    const auto problems = player.takeProblems();
    require (problems.isEmpty(), problems.joinIntoString ("; "));
    return last;
}

void aScriptShapesABinding()
{
    const Studio studio;
    studio.write ("shapes/square.rhai", square);
    studio.bind ({ "{ from: { control: 1 }, to: { value: other } }", squared });
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 64.0) }));
    player->play();
    listen (*player, oneBlock, oneBlock);
    press (*player, knob (64));
    constexpr auto half = 64.0f / 127.0f;
    requireNear (endOfBlock (*player), half * half, "a quarter, in the block of the message");

    const auto file = studio.folder.getChildFile ("shapes/square.rhai");
    require (player->isScript (file) && ! player->isScript (studio.folder.getChildFile ("patches/bass.yaml")), "it is known by its file");
    studio.write ("shapes/square.rhai", "fn process(ctx) { let");
    const auto refusal = player->reloadScript (file);
    require (refusal.contains ("square.rhai") && refusal.contains ("line 1"), refusal);
    press (*player, knob (127));
    requireNear (listen (*player, oneBlock, oneBlock).back(), 1.0f, "the old one goes on");
    studio.write ("shapes/square.rhai", square.replace ("value * value", "1.0 - value"));
    require (player->reloadScript (file).isEmpty(), "it is good");
    press (*player, knob (127));
    requireNear (listen (*player, oneBlock, oneBlock).back(), 0.0f, "the new one shapes");
    require (player->takeProblems().isEmpty(), "nothing went wrong");

    studio.write ("shapes/square.rhai", "fn process(ctx) { loop {} }");
    require (player->reloadScript (file).isEmpty(), "it can be made ready");
    press (*player, knob (64));
    requireNear (listen (*player, oneBlock, oneBlock).back(), 0.0f, "one that fails moves nothing");
    const auto problems = player->takeProblems();
    require (problems.size() == 1 && problems[0].contains ("square.rhai") && problems[0].contains ("10000"), problems.joinIntoString ("\n"));
}

void aScriptKeepsWhatItRemembers()
{
    const Studio studio;
    studio.write ("shapes/count.rhai", "fn process(ctx) { let count = ctx.state_get(\"count\") + 0.25; ctx.state_set(\"count\", count); ctx.control(\"value\", count); }");
    const auto counting = squared.replace ("square", "count");
    studio.bind ({ counting });
    auto player = studio.open();
    require (player->schedule ({ note ("bass", 0.0, 64.0) }));
    player->play();
    listen (*player, oneBlock, oneBlock);
    press (*player, knob (1));
    requireNear (endOfBlock (*player), 0.25f, "once");
    studio.bind ({ "{ from: { control: 1 }, to: play }", counting });
    require (player->setTracks (read (studio)).error.isEmpty(), "another binding is added before it");
    press (*player, knob (1));
    requireNear (listen (*player, oneBlock, oneBlock).back(), 0.5f, "and twice");
    studio.write ("shapes/count.rhai", "?");
    const auto refusal = player->setTracks (read (studio)).error;
    require (refusal.contains ("studio.yaml") && refusal.contains ("count.rhai"), refusal);
}

void aPatchsScriptPlaysAndFailsAlone()
{
    const Studio studio;
    studio.write ("patches/drums.yaml", scripted (drumLevel, "if event.note == 61 { loop {} } " + threeNotes));
    auto player = studio.open();
    listen (*player, oneBlock, oneBlock);
    press (*player, juce::MidiMessage::noteOn (1, 60, 1.0f));
    requireNear (endOfBlock (*player), 3 * drumLevel, "three notes start in the block of the hit");
    press (*player, juce::MidiMessage::noteOn (1, 61, 1.0f));
    requireNear (listen (*player, oneBlock, oneBlock).back(), 3 * drumLevel, "the other sound goes on");
    const auto problems = player->takeProblems();
    require (problems.size() == 1 && problems[0].contains ("\"drums\"") && problems[0].contains ("'chord'") && problems[0].contains ("10000"),
             problems.joinIntoString ("\n"));
    press (*player, juce::MidiMessage::noteOff (1, 60));
    requireNear (listen (*player, oneBlock, oneBlock).back(), 0.0f, "and the script after it");
}

void renderingDoesNotAllocate()
{
    const Studio studio;
    studio.write ("shapes/square.rhai", square);
    studio.write ("patches/drums.yaml", scripted (drumLevel, threeNotes));
    studio.bind ({ "{ from: { control: 74 }, to: { track: bass, control: level } }", "{ from: { control: 74 }, to: { level: drums }, when: beat }",
                   "{ from: { note: 36 }, through: toggle, to: { mute: bass } }", "{ from: { keys: [40, 60] }, to: { track: bass, note: 60 } }",
                   "{ from: { control: 74 }, through: { steps: 9 }, to: { value: scene } }", squared });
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
    for (int message = 0; message < 60; ++message)
        for (const auto& sent : { knob (message), hit(), letGo(), juce::MidiMessage::noteOn (1, 40 + message, 1.0f) })
            player->playKey (sent.withTimeStamp (juce::Time::getMillisecondCounterHiRes() * 0.001));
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
        { "what plays goes on with another sound card", whatPlaysGoesOnWithAnotherSoundCard },
        { "a key ends where it began", aKeyEndsWhereItBegan },
        { "a ramp goes on when its patch is saved", aRampGoesOnWhenItsPatchIsSaved },
        { "a new default is heard until the control is moved", aNewDefaultIsHeardUntilTheControlIsMoved },
        { "a control that was gone begins anew", aControlThatWasGoneBeginsAnew },
        { "a control taken from a ramp stays in the hand", aControlTakenFromARampStaysInTheHand },
        { "a key let go while nothing plays is ended", aKeyLetGoWhileNothingPlaysIsEnded },
        { "a patch is judged at the sound card's rate", aPatchIsJudgedAtTheSoundCardsRate },
        { "the fade is a line to its end", theFadeIsALineToItsEnd },
        { "a note is ended once", aNoteIsEndedOnce },
        { "a patch that cannot load is named", aPatchThatCannotLoadIsNamed },
        { "a refused studio says why", aRefusedStudioSaysWhy },
        { "a script shapes a binding", aScriptShapesABinding },
        { "a script keeps what it remembers", aScriptKeepsWhatItRemembers },
        { "a patch's script plays and fails alone", aPatchsScriptPlaysAndFailsAlone },
        { "a knob moves a control in its block", aKnobMovesAControlInItsBlock },
        { "a pad mutes on the bar", aPadMutesOnTheBar },
        { "a pad plays a note on a track", aPadPlaysANoteOnATrack },
        { "a level is set on its frame", aPadSetsALevelOnItsFrame },
        { "what is not the player's own is handed over", whatIsNotThePlayersOwnIsHandedOver },
        { "a binding to a missing control is refused", aBindingToAMissingControlIsRefused },
        { "bindings follow the studio", bindingsFollowTheStudio },
        { "a patch loses a control that is bound", aPatchLosesAControlThatIsBound },
        { "rendering does not allocate", renderingDoesNotAllocate },
    };
    return run (tests);
}
