#pragma once

#include "StudioSession.h"

namespace studio_host
{
/// Plays a studio for a number of bars with no sound card and no display, as fast as its script answers, and writes
/// what was heard into its `render` folder: `mix.wav`, a file for each track, `events.json` with the frame of every
/// event, and `figures.json` with each one's level and brightness over time. Gives why it could not, when it has
/// written nothing. `log` is given what the script prints and what was refused. The script is shown `midiOutputs` as
/// connected, so that what it would send to them is among the events. Nothing is sent.
juce::String renderStudio (const StudioDescription& studio, StudioRuntime runtime, int bars, const juce::StringArray& midiOutputs, const StudioSession::Log& log);

constexpr const char* renderFolder = "render";
constexpr const char* mixFile = "mix.wav";
constexpr const char* eventsFile = "events.json";
constexpr const char* figuresFile = "figures.json";
constexpr double renderRate = 48000.0;
constexpr int beatsPerBar = 4;
constexpr int mostBars = 1024;
/// How many frames each level and brightness is measured over.
constexpr int figureFrames = 2400;
} // namespace studio_host
