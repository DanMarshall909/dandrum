#pragma once

// A studio in a folder of its own whose tracks give a known, steady level while a note is held, so that what is heard
// says exactly which notes sound.
#include <cmath>
#include <functional>
#include <iostream>
#include <memory>
#include <stdexcept>
#include <utility>
#include <vector>

#include "StudioPlayer.h"

namespace studio_checks
{
using namespace studio_host;

inline constexpr double sampleRate = 48000.0;
inline constexpr int beat = 24000; // frames at the 120 beats per minute a studio starts with
inline constexpr float bassLevel = 0.4f, drumLevel = 0.1f;
inline constexpr int fade = 24000;

inline void require (bool condition, const juce::String& reason)
{
    if (! condition)
        throw std::runtime_error (reason.toStdString());
}

inline void requireNear (double actual, double expected, const juce::String& reason, double tolerance = 1.0e-4)
{
    require (std::abs (actual - expected) <= tolerance,
             reason + ": expected " + juce::String (expected, 6) + ", got " + juce::String (actual, 6));
}

// A voice that gives exactly 1 while its note is held, so that what is heard says which notes sound.
inline const juce::String heldVoice = R"(module_definitions:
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
inline juce::String steady (float level)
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
inline juce::String echoing()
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

/// The same as `steady`, as loud as the note was hit.
inline juce::String playedLevel (float level)
{
    return steady (level).replace ("maps_from: one.out", "maps_from: hit.audio_out")
        .replace ("{ id: one, type: control_to_audio }", "{ id: one, type: control_to_audio }\n      - { id: hit, type: gain }")
        .replace ("to: one.in }", "to: one.in }\n      - { from: one.out, to: hit.audio_in }\n      - { from: voice.velocity, to: hit.gain }");
}

/// The same as `steady`, with an engine script named chord between the notes and the voices. `body` is run for each
/// `event`.
inline juce::String scripted (float level, const juce::String& body)
{
    return steady (level).replace ("  - { name: notes, direction: input, signal: event, channels: 1, maps_to: voices.notes }\n", "")
        .replace (heldVoice, heldVoice + R"(  - type: chorder
    implementation: script
    static_params:
      - { name: language, type: enum, default: rhai, allowed_values: [rhai] }
      - { name: source, type: string }
    ports:
      - { name: notes, direction: input, signal: event, channels: 1 }
      - { name: played, direction: output, signal: event, channels: 1 }
)")
        .replace ("modules:\n  - { id: voices", "modules:\n  - { id: midi, type: midi_input }\n  - id: chord\n    type: chorder\n    static:\n      source: |\n        fn process(ctx) { for event in ctx.events { "
                                                 + body + " } }\n  - { id: voices")
        .replace ("connections:\n  - { from: voices.audio", "connections:\n  - { from: midi.events, to: chord.notes }\n  - { from: chord.played, to: voices.notes }\n  - { from: voices.audio");
}
/// Turns one note into three.
inline const juce::String threeNotes = "for up in [0, 4, 7] { let more = event; more.note += up; ctx.emit(\"played\", more); }";

/// A place that no other run of the tests has.
inline juce::File newFolder (const juce::String& name)
{
    return juce::File::getSpecialLocation (juce::File::tempDirectory).getChildFile (name + juce::Uuid().toString());
}

/// What git prints, asked as `git <words>` in a folder.
inline juce::String gitOf (const juce::File& folder, const juce::String& words)
{
    juce::ChildProcess program;
    require (program.start ("git -C " + folder.getFullPathName() + " " + words), "git starts");
    return program.readAllProcessOutput().trim();
}

/// Makes a studio one that is recorded, which leaves out what a new studio does.
inline void makeRepository (const juce::File& folder)
{
    gitOf (folder, "init --quiet");
    folder.getChildFile (".gitignore").replaceWithText ("/log/\n/render/\n/tsconfig.json\n/.dandrum\n");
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

    /// Saves `studio.yaml` with these bindings.
    void bind (const juce::StringArray& bindings) const
    {
        write ("studio.yaml", bindings.isEmpty() ? yaml : yaml + "bindings:\n  - " + bindings.joinIntoString ("\n  - ") + "\n");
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
    const juce::File folder = newFolder ("studio-test-");
};

/// Writes a second of a steady level as a sample, and a patch that plays it.
inline void writeSampler (const Studio& studio, double rate)
{
    juce::AudioBuffer<float> steadySample (1, static_cast<int> (rate));
    juce::FloatVectorOperations::fill (steadySample.getWritePointer (0), 0.5f, steadySample.getNumSamples());
    const auto file = studio.folder.getChildFile ("patches/steady.wav");
    studio.write ("patches/drums.yaml", R"(ports:
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: mixer.mix }
modules:
  - { id: midi, type: midi_input }
  - { id: sampler, type: sampler, static: { sample: { kind: sample, path: steady.wav } } }
  - { id: mixer, type: audio_mixer }
connections:
  - { from: midi.events, to: sampler.trigger }
  - { from: sampler.audio, to: mixer.inputs }
)");
    std::unique_ptr<juce::OutputStream> stream = file.createOutputStream();
    juce::WavAudioFormat format;
    const std::unique_ptr<juce::AudioFormatWriter> writer (format.createWriterFor (stream.get(), rate, 1, 16, {}, 0));
    stream.release(); // it is the writer's
    require (writer->writeFromAudioSampleBuffer (steadySample, 0, steadySample.getNumSamples()), "the sample is written");
}

/// The left channel of the next `frames`, in blocks of a length that a beat does not divide into.
inline std::vector<float> listen (StudioPlayer& player, int frames, int block = 511)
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

/// Runs each test and says how it went.
template <typename Tests>
int run (const Tests& tests)
{
    auto failures = 0;
    for (const auto& [name, test] : tests)
    {
        try
        {
            test();
            std::cout << "ok   " << name << std::endl;
        }
        catch (const std::exception& error)
        {
            ++failures;
            std::cout << "FAIL " << name << ": " << error.what() << std::endl;
        }
    }
    return failures == 0 ? 0 : 1;
}
} // namespace studio_checks
