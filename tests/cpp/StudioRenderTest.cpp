// Studios rendered by the program itself, with no display and no sound card, and read back from the files it writes.
#include <cstdlib>

#include <juce_audio_formats/juce_audio_formats.h>

#include "ScaffoldedStudio.h"
#include "StudioRender.h"

namespace
{
using namespace studio_host;
using namespace studio_checks;

const juce::String everyBeat = R"(import { studio, random, host, setLevel, type Span } from '@dandrum/studio';
const beats = ({ from, to }: Span) => { const all: number[] = []; for (let beat = Math.ceil(from); beat < to; beat++) all.push(beat); return all; };
const bass = (beat: number) => ({ track: 'bass', beat, note: 60, velocity: 1, length: 0.5 });
)";

struct Ran
{
    juce::uint32 code;
    juce::String output;
};

/// Runs the program as an agent does, with no display.
Ran run (const juce::StringArray& arguments)
{
    juce::ChildProcess program;
    juce::StringArray command { "env", "-u", "DISPLAY", "XDG_CACHE_HOME=" + juce::File::getSpecialLocation (juce::File::tempDirectory).getFullPathName(), DANDRUM_STUDIO_APP };
    command.addArray (arguments);
    require (program.start (command), "the program starts");
    const auto output = program.readAllProcessOutput();
    program.waitForProcessToFinish (30000);
    return { program.getExitCode(), output };
}

struct Rendered
{
    Rendered (const juce::File& studio, int bars, const juce::StringArray& more = {})
        : folder (studio.getChildFile (renderFolder)), ran (run (wordsFor (studio, bars, more)))
    {
        require (ran.code == 0, "the render works: " + ran.output);
        events = juce::JSON::parse (folder.getChildFile (eventsFile));
        figures = juce::JSON::parse (folder.getChildFile (figuresFile));
    }
    static juce::StringArray wordsFor (const juce::File& studio, int bars, const juce::StringArray& more)
    {
        juce::StringArray words { "render", studio.getFullPathName(), "--bars", juce::String (bars) };
        words.addArray (more);
        return words;
    }
    juce::Array<int> noteFrames() const
    {
        juce::Array<int> frames;
        for (const auto& event : *events.getArray())
            if (event["kind"] == "note")
                frames.add (event["frame"]);
        return frames;
    }
    const juce::File folder;
    const Ran ran;
    juce::var events, figures;
};

juce::AudioBuffer<float> readWav (const juce::File& file)
{
    std::unique_ptr<juce::AudioFormatReader> reader (juce::WavAudioFormat().createReaderFor (file.createInputStream().release(), true));
    require (reader != nullptr, file.getFileName() + " is a sound file");
    juce::AudioBuffer<float> audio (static_cast<int> (reader->numChannels), static_cast<int> (reader->lengthInSamples));
    reader->read (&audio, 0, audio.getNumSamples(), 0, true, true);
    return audio;
}

void requireSame (const juce::File& one, const juce::File& other)
{
    const auto files = one.findChildFiles (juce::File::findFiles, false);
    require (files.size() == 5, "the mix, two tracks, the events and the figures");
    for (const auto& file : files)
        require (file.hasIdenticalContentTo (other.getChildFile (file.getFileName())), file.getFileName() + " is the same");
}

void checkingWithoutEars()
{
    const Studio studio;
    studio.write ("script/main.ts", everyBeat + "export default studio({ span: s => beats(s).map(bass) });");
    const Rendered rendered (studio.folder, 2);
    require (rendered.noteFrames() == juce::Array<int> { 0, beat, 2 * beat, 3 * beat, 4 * beat, 5 * beat, 6 * beat, 7 * beat }, "eight notes a beat apart");
    const auto& first = rendered.events[0];
    require (first["track"] == "bass" && static_cast<int> (first["note"]) == 60 && juce::exactlyEqual (static_cast<double> (first["beat"]), 0.0), "what each is");

    const auto& levels = rendered.figures["tracks"]["bass"]["level"];
    const auto figuresPerBeat = beat / figureFrames;
    require (levels.size() == 8 * figuresPerBeat, "a level every 50 ms");
    for (int at = 0; at < 8; ++at)
    {
        requireNear (levels[at * figuresPerBeat + 1], bassLevel, "the level rises at note " + juce::String (at));
        requireNear (levels[at * figuresPerBeat + figuresPerBeat - 1], 0.0, "and falls after it");
    }
    requireNear (rendered.figures["tracks"]["drums"]["peak"], 0.0, "the drums are silent");

    const auto mix = readWav (rendered.folder.getChildFile (mixFile));
    require (mix.getNumSamples() == 8 * beat, "two bars and no more");
    requireNear (mix.getSample (0, beat / 4), bassLevel, "the note is in the mix");
    requireNear (readWav (rendered.folder.getChildFile ("track-bass.wav")).getSample (1, beat / 4), bassLevel, "and in its track");
}

void renderedTwiceAndInAnotherPlace()
{
    const Studio studio;
    studio.write ("script/main.ts", everyBeat + R"(export default studio({ span: s => beats(s).filter(() => random() < 0.7).flatMap(beat =>
  [{ ...bass(beat + random() / 2), note: 40 + Math.floor(random() * 40), velocity: 0.5 + random() / 2 },
   { track: 'drums', beat, control: 'level', value: random() * host().tracks.bass.level, length: 0.25 }, { ...bass(beat), track: 'drums' }]) });)");
    const Rendered first (studio.folder, 4);
    require (first.noteFrames().size() > 10, "there is something to compare");
    const auto kept = newFolder ("studio-kept-"), copied = newFolder ("studio-copied-");
    require (first.folder.copyDirectoryTo (kept) && studio.folder.copyDirectoryTo (copied), "copies are made");
    copied.getChildFile (renderFolder).deleteRecursively();
    const Rendered again (studio.folder, 4), elsewhere (copied, 4);
    requireSame (kept, again.folder);
    requireSame (kept, elsewhere.folder);
    kept.deleteRecursively();
    copied.deleteRecursively();
}

void brightnessFollowsTheSound()
{
    const Studio studio;
    studio.write ("patches/drums.yaml", R"(ports:
  - { name: pitch, direction: input, signal: control, channels: 1, default: 1, min: 0, max: 16, maps_to: tone.pitch }
  - { name: master, direction: output, signal: audio, channels: 1, maps_from: tone.audio }
modules:
  - { id: tone, type: oscillator }
)");
    studio.write ("studio.yaml", Studio::yaml.replace ("live: drums\n", ""));
    studio.write ("script/main.ts", everyBeat + "export default studio({ span: s => beats(s).filter(beat => beat === 4).map(beat => ({ track: 'drums', beat, control: 'pitch', value: 8 })) });");
    const auto ran = run ({ "render", studio.folder.getFullPathName(), "--bars", "2" });
    require (ran.code == 0, ran.output);
    const auto brightness = juce::JSON::parse (studio.folder.getChildFile ("render/figures.json"))["tracks"]["drums"]["brightness"];
    require (static_cast<double> (brightness[70]) > 2.0 * static_cast<double> (brightness[10]), "it rises: " + juce::JSON::toString (brightness, true).substring (0, 900));
}

void aStudioThatCannotPlay()
{
    for (const auto& [script, mistake] : { std::pair<juce::String, juce::String> { "export default studio({", "script/main.ts:" },
                                           { "export default studio({ span: () => { throw new Error('no kick'); } });", "no kick" },
                                           { "export default studio({ span: () => { for (;;) {} } });", "did not answer" } })
    {
        const Studio studio;
        studio.write ("script/main.ts", "import { studio } from '@dandrum/studio'; " + script);
        const auto ran = run ({ "render", studio.folder.getFullPathName(), "--bars", "1" });
        require (ran.code == 1 && ran.output.contains (mistake), "it fails and says why: " + ran.output);
        require (! studio.folder.getChildFile (renderFolder).exists(), "nothing is written");
    }
}

void aRefusalIsTold()
{
    const Studio studio;
    studio.write ("script/main.ts", everyBeat + "export default studio({ span: s => beats(s).map(beat => ({ track: 'bass', beat, control: 'cutoff', value: 1 })) });");
    const auto ran = run ({ "render", studio.folder.getFullPathName(), "--bars", "1" });
    require (ran.code == 0 && ran.output.contains ("no control \"cutoff\". It has: level"), ran.output);
}

void theTestSoundAndItsEcho()
{
    const ScaffoldedStudio made;
    require (Rendered (made.folder, 2).noteFrames() == juce::Array<int> { 0, beat / 2, beat, 3 * beat / 2 }, "each note is on its frame");

    made.change ("starter/script.ts", "[0, 60], [0.5, 64], [1, 67], [1.5, 72]", "[0, 60]");
    const Rendered rendered (made.folder, 2);
    const auto mix = readWav (rendered.folder.getChildFile (mixFile));
    constexpr int ended = beat / 4 + 2400, echo = 18000; // its release is 40 ms and its delay 375 ms
    const auto note = mix.getMagnitude (0, 0, ended), again = mix.getMagnitude (0, echo, ended);
    require (note > 0.1f, "the note is heard");
    requireNear (mix.getMagnitude (0, ended, echo - ended), 0.0, "it has ended", 1.0e-3);
    require (again > 0.02f && again < 0.6f * note, "its echo is quieter: " + juce::String (again) + " after " + juce::String (note));
}

void aRenderWritesNoData()
{
    const Studio studio;
    studio.write ("songs/verse/count.yaml", "1\n");
    studio.write ("script/main.ts", everyBeat.replace ("import { studio,", "import { studio, newSong, readData, sendMidi, writeData,") + R"(
      export default studio({ start: () => newSong('other'),
        span: s => { writeData('count', (readData('count') ?? 0) + 1); writeData('data/last', s); sendMidi('Nowhere', [0x90, 1, 1]);
          return readData('count') > 1 ? beats(s).flatMap(beat => [bass(beat), { output: 'Nowhere', beat, bytes: [0x90, 2, 3] }]) : []; } });)");
    const auto files = [&] {
        juce::StringArray all;
        for (const auto& file : studio.folder.findChildFiles (juce::File::findFilesAndDirectories, true))
            if (const auto name = file.getRelativePathFrom (studio.folder); ! name.startsWith (renderFolder) && name != "tsconfig.json" && name != ".dandrum") // which git leaves out
                all.add (name + (file.isDirectory() ? juce::String() : ": " + file.loadFileAsString()));
        all.sort (false);
        return all.joinIntoString ("\n");
    };
    const auto before = files();
    const Rendered rendered (studio.folder, 2);
    require (rendered.noteFrames().size() > 2, "the script reads what it wrote");
    const auto midi = rendered.events[0]; // before the note on its frame
    require (midi["kind"] == "midi" && midi["output"] == "Nowhere" && juce::JSON::toString (midi["bytes"], true) == "[144, 2, 3]" && midi["frame"] == rendered.events[1]["frame"],
             "a planned message is listed: " + juce::JSON::toString (midi));
    require (! rendered.ran.output.contains ("Nowhere"), "and not sent: " + rendered.ran.output);
    require (files() == before, "and the studio is as it was: " + files());
}

void theSequencerIsRendered()
{
    const auto dandrum = [] {
        juce::ChildProcess program;
        require (program.start (juce::StringArray { "git", "-C", juce::File (DANDRUM_SCAFFOLD).getParentDirectory().getFullPathName(), "status", "--porcelain" }), "git starts");
        return program.readAllProcessOutput();
    };
    const auto before = dandrum();
    const ScaffoldedStudio made;
    made.takeExample();
    const Rendered rendered (made.folder, 4);
    require (dandrum() == before, "Dandrum's repository is unchanged");
    juce::Array<int> kicks, basses;
    for (const auto& event : *rendered.events.getArray())
        if (event["kind"] == "note" && static_cast<int> (event["frame"]) < 4 * beat)
        {
            if (static_cast<int> (event["note"]) == 36)
                kicks.add (event["frame"]);
            else if (event["track"] == "bass")
                basses.add (event["frame"]);
        }
    constexpr int step = beat / 4;
    require (kicks == juce::Array<int> { 0, 4 * step, 8 * step, 12 * step }, "the kick's steps");
    require (basses == juce::Array<int> { 0, 2 * step, 3 * step, 4 * step, 6 * step, 7 * step, 8 * step, 10 * step, 11 * step, 12 * step, 14 * step, 15 * step }, "the bass's steps");

    const auto& brightness = rendered.figures["tracks"]["bass"]["brightness"];
    constexpr int figuresPerBar = 4 * beat / figureFrames;
    const auto at = [&] (int bar) { return static_cast<double> (brightness[bar * figuresPerBar + 1]); }; // in the note on its first beat
    for (const int bar : { 0, 2 })
        require (at (bar + 1) > 1.4 * at (bar), "the filter opens over bar " + juce::String (bar + 1) + ": " + juce::String (at (bar)) + " to " + juce::String (at (bar + 1)));
    require (at (2) < 0.8 * at (1), "and closes over the next");
    const double peak = rendered.figures["mix"]["peak"];
    require (peak > 0.2 && peak < 1.0, "it is heard and has room to spare: " + juce::String (peak));
    require (static_cast<double> (rendered.figures["tracks"]["drums"]["peak"]) > 0.1, "so are the drums");

    const auto lightFrames = [&] (const juce::StringArray& connected) {
        const Rendered lit (made.folder, 1, connected);
        juce::Array<int> frames;
        for (const auto& event : *lit.events.getArray())
            if (event["kind"] == "midi" && static_cast<int> (event["bytes"][0]) == 0x90)
            {
                require (event["output"] == "Launchpad Mini", "the lights go to the controller");
                frames.add (event["frame"]);
            }
        return frames;
    };
    juce::Array<int> everyStep;
    for (int at = 0; at < 16; ++at)
        everyStep.add (at * step);
    require (lightFrames ({ "--midi-output", "Other", "--midi-output", "Launchpad Mini" }) == everyStep, "a pad is lit on every step");
    require (lightFrames ({}).isEmpty(), "none without the controller");
}

/// A clone has the guide and the examples, and plays the same.
void aClonedStudio()
{
    const ScaffoldedStudio made;
    const auto cloned = newFolder ("studio-clone-");
    made.git ("clone --quiet " + made.folder.getFullPathName() + " " + cloned.getFullPathName());
    for (const auto* file : { "AGENTS.md", "CLAUDE.md", ".agents/skills/studio-sequencer/SKILL.md", ".agents/skills/studio-sequencer/example/script/loop.ts" })
        require (cloned.getChildFile (file).hasIdenticalContentTo (made.folder.getChildFile (file)), juce::String (file) + " is in the clone");
    const Rendered original (made.folder, 2), copy (cloned, 2);
    for (const auto* file : { mixFile, eventsFile, figuresFile })
        require (original.folder.getChildFile (file).hasIdenticalContentTo (copy.folder.getChildFile (file)), juce::String (file) + " is the same");
    cloned.deleteRecursively();
}

/// The command is taken from the guide, so that what an agent is told to type is what works.
void theGuidesOwnCommandRenders()
{
    const ScaffoldedStudio made;
    const auto guide = made.folder.getChildFile ("AGENTS.md").loadFileAsString();
    const auto findDandrum = guide.fromFirstOccurrenceOf ("The commands below need it: `", false, false).upToFirstOccurrenceOf ("`", false, false);
    const auto command = guide.fromFirstOccurrenceOf ("```bash\n", false, false).upToFirstOccurrenceOf ("```", false, false);
    require (command.contains ("render"), "the guide's first command is the render: " + command);
    juce::ChildProcess shell;
    require (shell.start (juce::StringArray { "sh", "-c", "cd '" + made.folder.getFullPathName() + "' && " + findDandrum + " && " + command }), "a shell starts");
    const auto output = shell.readAllProcessOutput();
    shell.waitForProcessToFinish (30000);
    require (shell.getExitCode() == 0 && output.contains ("Rendered into"), "it works as it is written: " + output);
    require (made.folder.getChildFile (renderFolder).getChildFile (figuresFile).existsAsFile(), "and there are figures");
}

/// Every file there is and what it holds.
juce::String contentsOf (const juce::File& folder)
{
    juce::StringArray all;
    for (const auto& file : folder.findChildFiles (juce::File::findFilesAndDirectories, true))
        all.add (file.getRelativePathFrom (folder) + ": " + (file.isDirectory() ? juce::String() : file.loadFileAsString()));
    all.sort (false);
    return all.joinIntoString ("\n");
}

void nodeIsMissing()
{
    const ScaffoldedStudio made;
    const auto before = contentsOf (made.folder);
    juce::ChildProcess program;
    require (program.start (juce::StringArray { "env", "-u", "DISPLAY", "DANDRUM_NODE=no-such-node", DANDRUM_STUDIO_APP, "check", made.folder.getFullPathName() }), "it starts");
    const auto output = program.readAllProcessOutput();
    program.waitForProcessToFinish (30000);
    require (program.getExitCode() == 1, "something is missing: " + output);
    for (const auto* part : { "MISSING  Node", "no-such-node", "To install it: ", "found    git", "found    Runtime" })
        require (output.contains (part), juce::String (part) + " is in: " + output);
    require (contentsOf (made.folder) == before, "nothing is changed");

    const auto ran = run ({ "check", made.folder.getFullPathName() });
    require (ran.output.contains ("found    Node: v"), "with Node: " + ran.output);
    require (run ({ "check", "one", "two" }).code == 1, "it is of one studio");
    const auto help = run ({ "--help" });
    for (const auto* command : { "render <folder>", "check [folder]", "save <folder>", "forget <folder>" })
        require (help.code == 0 && help.output.contains (juce::String ("dandrum-studio ") + command), "every command is listed: " + help.output);
}

/// What the system gives the program reaches the history as it was written, which the library's own tests cannot see.
void wordsOfAnyLanguage()
{
    const Studio studio;
    studio.write ("script/main.ts", "import { studio } from '@dandrum/studio';\nexport default studio({ span: () => [] });\n");
    const auto text = [] (const char* utf8) { return juce::String::fromUTF8 (utf8); };
    const auto message = text ("Gr\xc3\xb6\xc3\x9f" "erer Bass"), sample = text ("kit/\xc3\x9c" "berton.wav");
    const auto place = newFolder (text ("Caf\xc3\xa9-"));
    require (place.createDirectory() && studio.folder.copyDirectoryTo (place.getChildFile ("mine")), "a studio in a folder named so");
    const auto folder = place.getChildFile ("mine");
    makeRepository (folder);
    const auto file = folder.getChildFile (sample);
    require (file.create() && file.replaceWithText ("sound"), "with a sample");

    const auto before = juce::File::getCurrentWorkingDirectory();
    place.setAsCurrentWorkingDirectory();
    const auto saved = run ({ "save", "mine", message }); // named from the folder that the musician is in
    const auto listed = run ({ "versions", "mine" });
    before.setAsCurrentWorkingDirectory();
    require (saved.code == 0 && listed.output.contains (message), saved.output + listed.output);

    const auto version = saved.output.fromFirstOccurrenceOf ("Saved as ", false, false).upToFirstOccurrenceOf (".", false, false);
    file.deleteFile();
    const auto path = folder.getFullPathName();
    const auto restored = run ({ "restore", path, version, sample });
    require (restored.code == 0 && file.loadFileAsString() == "sound", "one file is brought back: " + restored.output);
    const auto forgotten = run ({ "forget", path, sample, sample });
    require (forgotten.code == 0 && forgotten.output.contains (sample + " was taken out of"), forgotten.output);
    const auto rendered = run ({ "render", path, "--bars", "1" });
    require (rendered.code == 0, "it is rendered: " + rendered.output);
    place.deleteRecursively();
}

void wrongWords()
{
    for (const auto& words : { juce::StringArray { "render" }, { "render", "/nowhere", "--bars", "x" }, { "render", "/nowhere", "--bar", "2" },
                               { "render", "/nowhere", "--bars", "2", "--midi-output" }, { "render", "/nowhere", "--bars", "2", "--midi", "Pads" } })
    {
        const auto ran = run (words);
        require (ran.code == 1 && ran.output.contains ("dandrum-studio render <folder> --bars <number>"), ran.output);
    }
    const Studio studio;
    require (run ({ "render", studio.folder.getFullPathName(), "--bars", "0" }).output.contains ("1 to 1024"), "a number of bars");
}
} // namespace

int main()
{
    const std::pair<const char*, std::function<void()>> tests[] = {
        { "checking a sequencer without ears", checkingWithoutEars },
        { "rendered twice and in another place", renderedTwiceAndInAnotherPlace },
        { "brightness follows the sound", brightnessFollowsTheSound },
        { "a studio that cannot play", aStudioThatCannotPlay },
        { "a refusal is told", aRefusalIsTold },
        { "the test sound and its echo", theTestSoundAndItsEcho },
        { "a render writes no data", aRenderWritesNoData },
        { "the sequencer is rendered", theSequencerIsRendered },
        { "a cloned studio", aClonedStudio },
        { "the guide's own command renders", theGuidesOwnCommandRenders },
        { "node is missing", nodeIsMissing },
        { "words of any language", wordsOfAnyLanguage },
        { "wrong words", wrongWords },
    };
    return studio_checks::run (tests);
}
