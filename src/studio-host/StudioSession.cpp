#include "StudioSession.h"

namespace studio_host
{
namespace
{
constexpr int lookEveryMilliseconds = 10;
constexpr int sendEveryMilliseconds = 1;
constexpr int looksPerShow = 4; // so that a page sees the beat move 25 times a second
const juce::String patchEnding = ".yaml";
constexpr int apiVersion = 1;    // as web/studio-runtime/api/index.ts has it
const juce::String scriptProgram = "server/studio-process.mjs";

// The hooks the host itself calls, as the studio API names them.
const juce::String spanHook = "span", startHook = "start", stopHook = "stop", midiHook = "midi",
                   devicesHook = "devices", valueHook = "value", songHook = "song";

// What the Node program says that it applied.
const juce::String savedScript = "script", savedData = "data", ownData = "own";

juce::var object (std::initializer_list<std::pair<const char*, juce::var>> fields)
{
    auto* made = new juce::DynamicObject;
    for (const auto& [name, value] : fields)
        made->setProperty (name, value);
    return made;
}

bool isNumber (const juce::var& value) { return value.isDouble() || value.isInt() || value.isInt64(); }

/// The MIDI message that a list of bytes is, or nothing if it is none.
std::optional<juce::MidiMessage> readMidi (const juce::var& given)
{
    juce::MemoryBlock bytes;
    for (int index = 0; index < given.size(); ++index)
    {
        const auto& byte = given[index];
        const auto isStatus = index == 0, isEnd = index > 0 && index == given.size() - 1 && static_cast<int> (given[0]) == 0xf0;
        if (! isNumber (byte) || (isEnd ? static_cast<int> (byte) != 0xf7 : ! juce::Range<int> (isStatus ? 0x80 : 0, isStatus ? 0x100 : 0x80).contains (static_cast<int> (byte))))
            return std::nullopt;
        const auto value = static_cast<juce::uint8> (static_cast<int> (byte));
        bytes.append (&value, 1);
    }
    if (bytes.isEmpty() || static_cast<juce::uint8> (bytes[0]) == 0xf7) // the end of one that never began
        return std::nullopt;
    const auto isExclusive = static_cast<juce::uint8> (bytes[0]) == 0xf0;
    if (isExclusive ? bytes.getSize() < 2 : static_cast<int> (bytes.getSize()) != juce::MidiMessage::getMessageLengthFromFirstByte (static_cast<juce::uint8> (bytes[0])))
        return std::nullopt;
    return juce::MidiMessage (bytes.getData(), static_cast<int> (bytes.getSize()));
}

/// An event that the span hook gave, or why it is none.
juce::String readEvent (const juce::var& given, PlannedEvent& event)
{
    const auto shown = juce::JSON::toString (given, true);
    if (given.hasProperty ("output"))
    {
        const auto midi = readMidi (given["bytes"]);
        if (! given["output"].isString() || ! isNumber (given["beat"]) || ! midi.has_value() || midi->getRawDataSize() > static_cast<int> (event.bytes.size()))
            return "The span hook gave " + shown + ". A MIDI message has an output, a beat and the one to three bytes of a message.";
        event = { PlannedEvent::Kind::midi, given["output"], given["beat"], 0.0, 0, {}, 0.0f };
        std::copy_n (midi->getRawData(), midi->getRawDataSize(), event.bytes.begin());
        return {};
    }
    const auto isNote = given.hasProperty ("note");
    if (! given["track"].isString() || ! isNumber (given["beat"]) || isNote == given.hasProperty ("control"))
        return "The span hook gave " + shown + ". An event has a track, a beat and either a note or a control, or else a MIDI output, a beat and bytes.";
    event = { isNote ? PlannedEvent::Kind::note : PlannedEvent::Kind::change, given["track"], given["beat"], 0.0, 0, {}, 0.0f };
    const auto number = given[isNote ? "velocity" : "value"];
    const auto length = given["length"];
    if (isNote ? ! (isNumber (given["note"]) && isNumber (number) && isNumber (length))
               : ! (given["control"].isString() && isNumber (number) && (length.isVoid() || isNumber (length))))
        return "The span hook gave " + shown + ". " + (isNote ? "A note has a note, a velocity and a length."
                                                            : "A change has a control, a value and for a ramp a length.");
    event.value = static_cast<float> (number);
    event.length = length;
    event.note = isNote ? static_cast<int> (given["note"]) : 0;
    event.control = isNote ? juce::String() : given["control"].toString();
    return {};
}
} // namespace

juce::var noDevices (const juce::StringArray& midiOutputs)
{
    juce::Array<juce::var> outputs;
    for (const auto& name : midiOutputs)
        outputs.add (name);
    return object ({ { "audio", {} }, { "problem", "No devices are used." }, { "inputLevel", 0.0 }, { "midiInputs", juce::Array<juce::var>() }, { "midiOutputs", outputs } });
}

StudioSession::StudioSession (const StudioDescription& description, StudioRuntime runtimeToUse, Log logToUse)
    : juce::Thread ("Studio look-ahead"), tracks (description, runtimeToUse.sampleRate), runtime (std::move (runtimeToUse)), folder (description.folder),
      log (std::move (logToUse)), studio (description), songs (description.folder, runtime.isRender),
      recorder (nullptr, &studio_recorder_end), process (nullptr, &studio_process_end)
{
}

StudioSession::~StudioSession()
{
    midiSender.stopThread (-1);
    stopThread (-1);
    Process ending { nullptr, &studio_process_end };
    {
        const Lock lock (mutex);
        isEnding = true;
        ending.swap (process); // it is still heard from while it ends
    }
}

juce::String StudioSession::start()
{
    const auto settings = object ({ { "folder", folder.getFullPathName() }, { "script", studio.script }, { "song", songs.open() },
                                    { "cacheDir", runtime.cache.getFullPathName() }, { "hookLimit", runtime.hookLimit }, { "isRender", runtime.isRender } });
    const auto program = runtime.folder.getChildFile (scriptProgram);
    if (! program.existsAsFile())
        return "The studio's runtime is not there: " + program.getFullPathName() + ".";
    StudioText refusal { false, nullptr };
    const Lock lock (mutex); // it may be heard from before this is over
    process.reset (studio_process_start (runtime.node.toRawUTF8(), program.getFullPathName().toRawUTF8(),
                                         juce::JSON::toString (settings, true).toRawUTF8(),
                                         [] (void* context, const char* line) { static_cast<StudioSession*> (context)->hear (line); },
                                         this, &refusal));
    if (process == nullptr)
    {
        const auto reason = juce::String::fromUTF8 (refusal.text);
        studio_text_free (refusal.text);
        return "The studio's script and pages need Node. " + reason + " \"dandrum-studio check\" says how to install it.";
    }
    if (! runtime.isRender)
    {
        recorder.reset (studio_recorder_start (folder.getFullPathName().toRawUTF8()));
        startThread();
        midiSender.startThread (Priority::high);
    }
    return {};
}

bool StudioSession::waitUntilReady (int milliseconds)
{
    Lock lock (mutex);
    return changed.wait_for (lock, std::chrono::milliseconds (milliseconds), [this] { return isReady; });
}

juce::String StudioSession::pages() const
{
    const Lock lock (mutex);
    return pagesAddress;
}

std::vector<StudioDescription::Window> StudioSession::windows() const
{
    const Lock lock (mutex);
    return studio.windows;
}

void StudioSession::tell (const juce::String& message)
{
    if (message.isEmpty() || message == lastTold)
        return; // a script that fails for every span says so once
    lastTold = message;
    log (message);
    showProblems();
}

void StudioSession::showProblems()
{
    juce::StringArray shown;
    for (const auto& [file, mistake] : mistakes)
        shown.add (mistake);
    shown.addArray (silent);
    shown.add (lastTold);
    shown.removeEmptyStrings();
    write (object ({ { "problem", shown.isEmpty() ? juce::var() : juce::var (shown.joinIntoString ("\n")) } }));
}

void StudioSession::settle (const juce::String& file, const juce::String& mistake)
{
    const Lock lock (mutex);
    if (mistake.isEmpty())
    {
        mistakes.erase (file);
        lastTold.clear(); // what went wrong before may well be put right by this
        scriptProblems.clear();
        log (file + " was applied.");
    }
    else
    {
        // The mistake mostly begins with the file already.
        const auto told = mistake.contains (file) ? mistake : file + ": " + mistake;
        mistakes[file] = told;
        log ("Not applied: " + told);
    }
    showProblems();
}

void StudioSession::apply (const juce::StringArray& changed)
{
    // The mutex is not held while patches load, as that may take long and keys, MIDI and the script go on.
    const std::scoped_lock one (applying);
    // A binding may be to a control that a patch has only now, or has no longer.
    applyPatches (changed);
    for (const auto& file : changed)
        if (const auto script = folder.getChildFile (file); tracks.isScript (script))
            settle (file, tracks.reloadScript (script));
    if (changed.contains (StudioDescription::file) || hasMistake (StudioDescription::file) || tracks.bindingError().isNotEmpty())
        applyDescription();
    const Lock lock (mutex);
    if (const auto chosen = songs.look(); chosen.isNotEmpty())
        openSong (chosen);
    juce::Array<juce::var> files;
    for (const auto& file : changed)
        files.add (file);
    write (object ({ { "changed", object ({ { "files", files }, { "script", studio.script } }) } }));
    showState();
}

void StudioSession::openSong (const juce::String& name)
{
    const Lock lock (mutex);
    const auto before = songs.open();
    tell (songs.choose (name));
    if (songs.open() != before)
        followSong();
}

void StudioSession::followSong()
{
    showState(); // so that the hook reads it
    call (songHook, juce::Array<juce::var> { songs.open() }, {});
    retake (0.0, {}); // the script is asked after that hook has answered, as it does one thing at a time
}

void StudioSession::applyDescription()
{
    const auto read = readStudio (folder);
    if (const auto* refusal = std::get_if<juce::String> (&read))
        return settle (StudioDescription::file, *refusal);
    const auto& next = std::get<StudioDescription> (read);
    const auto made = tracks.setTracks (next);
    if (made.error.isNotEmpty())
        return settle (StudioDescription::file, made.error);
    const Lock lock (mutex);
    studio = next;
    for (auto mistake = mistakes.begin(); mistake != mistakes.end();) // of a patch that is no longer a track's
        mistake = mistake->first.endsWith (patchEnding) && ! isPatch (mistake->first) ? mistakes.erase (mistake) : std::next (mistake);
    settle (StudioDescription::file, {});
    for (const auto& [track, dropped] : made.removed)
        log ("Track \"" + track + "\" was removed, and " + juce::String (dropped) + (dropped == 1 ? " event" : " events") + " that waited for it dropped.");
    if (app.windowsChanged)
        app.windowsChanged (studio.windows);
    if (transport != Transport::stopped)
        retake (0.0, {}); // for the tracks that are new
}

bool StudioSession::hasMistake (const juce::String& file) const
{
    const Lock lock (mutex);
    return mistakes.count (file) > 0;
}

bool StudioSession::isPatch (const juce::String& file) const
{
    return std::any_of (studio.tracks.begin(), studio.tracks.end(), [&] (const auto& track) { return track.patch == folder.getChildFile (file); });
}

void StudioSession::applyPatches (const juce::StringArray& changed)
{
    juce::StringArray others;
    for (const auto& file : changed)
        if (! isPatch (file))
            others.add (file.fromLastOccurrenceOf ("/", false, false));
    for (const auto& track : studio.tracks)
    {
        const auto file = track.patch.getRelativePathFrom (folder).replaceCharacter ('\\', '/');
        if (! track.patch.existsAsFile() && changed.contains (StudioDescription::file))
            continue; // the track has most likely gone with it
        // A sample or a module that the patch names is part of it.
        const auto text = changed.contains (file) ? juce::String() : track.patch.loadFileAsString();
        if (changed.contains (file) || std::any_of (others.begin(), others.end(), [&] (const auto& name) { return text.contains (name); }))
            settle (file, tracks.reloadPatch (track.name));
    }
}

void StudioSession::fail (const juce::String& message)
{
    if (firstFailure.isEmpty())
        firstFailure = message;
    tell (message);
}

juce::String StudioSession::failure() const
{
    const Lock lock (mutex);
    return firstFailure;
}

bool StudioSession::write (const juce::var& message)
{
    return process != nullptr && studio_process_send (process.get(), juce::JSON::toString (message, true).toRawUTF8());
}

void StudioSession::tellOfLateEvents (const note_scheduler::Status& status)
{
    // The counts begin anew with Play.
    const auto late = status.lateNotes + status.lateChanges + status.lateRamps;
    if (late > lateEvents)
        log (juce::String (late - lateEvents) + (late - lateEvents == 1 ? " event was" : " events were") + " late, near beat "
             + juce::String (status.position, 2) + ": the script answered after the beat had passed.");
    lateEvents = late;
}

void StudioSession::showState()
{
    const auto status = tracks.status();
    tellOfLateEvents (status);
    juce::Array<juce::var> pages;
    for (const auto& window : studio.windows)
        pages.add (window.page);
    juce::var shownTracks (new juce::DynamicObject);
    for (const auto& name : tracks.trackNames())
    {
        juce::var controls (new juce::DynamicObject);
        for (const auto& [control, value] : tracks.controlValues (name))
            controls.getDynamicObject()->setProperty (control, value);
        shownTracks.getDynamicObject()->setProperty (name, object ({ { "level", tracks.level (name) }, { "isMuted", tracks.isMuted (name) }, { "controls", controls } }));
    }
    juce::var shownValues (new juce::DynamicObject);
    for (const auto& [name, value] : values)
        shownValues.getDynamicObject()->setProperty (name, value);
    const auto state = object ({
        { "apiVersion", apiVersion },
        { "title", studio.title },
        { "song", songs.open() },
        { "songs", songs.names() },
        { "transport", object ({ { "isPlaying", transport != Transport::stopped }, { "beat", playhead() },
                                 { "tempo", tracks.beatsPerMinute() }, { "lateNotes", static_cast<juce::int64> (status.lateNotes) } }) },
        { "tracks", shownTracks },
        { "values", shownValues },
        { "windows", pages },
        { "devices", app.devices ? app.devices() : noDevices ({}) },
    });
    auto text = juce::JSON::toString (state, true);
    if (text == lastShown)
        return;
    lastShown = std::move (text);
    write (object ({ { "host", state } }));
}

void StudioSession::followBindings()
{
    for (const auto& [kind, name, value] : tracks.takeBound())
    {
        if (kind == BindingActionKind::play)
            play();
        else if (kind == BindingActionKind::stop)
            stop();
        else if (kind == BindingActionKind::tempo)
            tell (setTempo (value));
        else if (const auto known = values.find (name); known == values.end() || ! juce::exactlyEqual (known->second, value))
        {
            values[name] = value;
            showState(); // so that the hook, and the next span, read it
            call (valueHook, juce::Array<juce::var> { name, value }, {});
        }
    }
}

void StudioSession::MidiSender::run()
{
    while (! threadShouldExit())
    {
        for (const auto& midi : session.tracks.takeMidi())
            session.send (midi);
        wait (sendEveryMilliseconds);
    }
}

void StudioSession::send (const SentMidi& midi)
{
    if (runtime.isRender || ! app.sendMidi)
        return;
    const auto reason = app.sendMidi (midi); // without the mutex, which may be held for as long as a patch takes to load
    if (reason.isEmpty())
        return;
    const Lock lock (mutex);
    if (missingOutputs.insert (midi.output).second)
        tell (reason);
}

void StudioSession::followScripts()
{
    if (const auto now = tracks.silentTracks(); now != silent)
    {
        for (const auto& track : now)
            if (! silent.contains (track))
                log (track);
        silent = now;
        showProblems();
    }
    for (const auto& problem : tracks.takeProblems())
        if (scriptProblems.insert (problem).second)
            tell (problem);
}

void StudioSession::followRecorder()
{
    auto* const text = studio_recorder_notices (recorder.get());
    if (text == nullptr)
        return;
    const auto notices = juce::JSON::parse (juce::String::fromUTF8 (text));
    studio_text_free (text);
    for (const auto& notice : *notices.getArray())
        if (notice["isShown"])
            tell (notice["text"]);
        else
            log (notice["text"]);
}

void StudioSession::devicesChanged()
{
    const Lock lock (mutex);
    missingOutputs.clear();
    showState();
    call (devicesHook, juce::Array<juce::var> { app.devices() }, {});
}

void StudioSession::play()
{
    const Lock lock (mutex);
    tracks.stop(); // what the run before had scheduled is not this one's
    look.begin();
    transport = Transport::starting;
    call (startHook, juce::Array<juce::var>(), {});
    lookAhead();
}

void StudioSession::startPlaying()
{
    transport = Transport::playing;
    startedAtBlock = tracks.blocksPlayed();
    tracks.play();
}

void StudioSession::stop()
{
    const Lock lock (mutex);
    tracks.stop();
    followScripts(); // a render asks no more
    if (std::exchange (transport, Transport::stopped) != Transport::stopped)
        call (stopHook, juce::Array<juce::var>(), {});
    changed.notify_all();
}

juce::String StudioSession::setTempo (double beatsPerMinute)
{
    if (tracks.setTempo (beatsPerMinute))
        return {};
    return "A tempo is from " + juce::String (note_scheduler::minimumTempo) + " to " + juce::String (note_scheduler::maximumTempo)
           + " beats per minute, not " + juce::String (beatsPerMinute) + ".";
}

double StudioSession::playhead() const
{
    // Until Play has reached the audio thread the position is that of the run before.
    if (transport != Transport::playing || tracks.blocksPlayed() < startedAtBlock + 2)
        return 0.0;
    return tracks.status().position;
}

void StudioSession::retake (double fromBeat, const juce::String& track)
{
    const Lock lock (mutex);
    if (transport == Transport::stopped)
        return; // nothing is scheduled, and Play asks for everything
    if (transport == Transport::playing)
        fromBeat = juce::jmax (fromBeat, playhead() + tracks.beatsIn (settledSeconds));
    tracks.takeBack (track, fromBeat);
    look.retake (fromBeat, track);
    lookAhead();
}

void StudioSession::call (const juce::String& hook, const juce::var& arguments, Answered answered)
{
    const Lock lock (mutex);
    const auto id = ++lastCall;
    awaited[id] = std::move (answered);
    if (! write (object ({ { "id", id }, { "hook", hook }, { "args", arguments } })))
    {
        const auto failed = std::move (awaited[id]);
        awaited.erase (id);
        if (failed)
            failed ({ {}, "The studio's Node program is not running." });
    }
}

void StudioSession::receive (const juce::String& input, const juce::MidiMessage& message)
{
    tracks.playKey (message);
    juce::Array<juce::var> bytes;
    for (int index = 0; index < message.getRawDataSize(); ++index)
        bytes.add (message.getRawData()[index]);
    {
        const std::scoped_lock lock (arrivedMutex);
        arrived.push_back (object ({ { "input", input }, { "bytes", bytes } }));
    }
    // What holds the mutex may take a while, and the next key is not to wait for it.
    if (const Lock lock (mutex, std::try_to_lock); lock.owns_lock())
        handOverMidi();
}

void StudioSession::handOverMidi()
{
    std::vector<juce::var> taken;
    {
        const std::scoped_lock lock (arrivedMutex);
        taken.swap (arrived);
    }
    for (const auto& message : taken)
        call (midiHook, juce::Array<juce::var> { message }, {});
}

void StudioSession::lookAhead()
{
    if (transport == Transport::stopped)
        return;
    if (! hasScript)
    {
        if (isReady && transport == Transport::starting)
            startPlaying(); // keys and bindings play on without a script
        return;
    }
    const auto span = look.next (playhead(), tracks.beatsIn (aheadSeconds));
    if (! span.has_value())
        return;
    const auto arguments = juce::Array<juce::var> { object ({ { "from", span->from }, { "to", span->to } }) };
    call (spanHook, arguments, [this, id = span->id] (const Answer& answer) { takeAnswer (id, answer); });
}

void StudioSession::takeAnswer (std::uint64_t id, const Answer& answer)
{
    const auto span = look.answered (id);
    if (! span.has_value() || transport == Transport::stopped)
        return;
    std::vector<PlannedEvent> events;
    if (answer.error.isEmpty() && ! answer.result.isVoid() && ! answer.result.isArray())
        tell ("The span hook gave " + juce::JSON::toString (answer.result, true) + ". It gives a list of events.");
    if (const auto* given = answer.result.getArray())
        for (const auto& one : *given)
        {
            PlannedEvent event;
            if (const auto reason = readEvent (one, event); reason.isNotEmpty())
                tell (reason);
            else if (! span->holds (event.beat))
                tell ("The span hook was asked for beats " + juce::String (span->from) + " up to " + juce::String (span->to)
                      + " and gave an event at beat " + juce::String (event.beat) + ", which is left out.");
            else if (span->track.isEmpty() || (event.kind != PlannedEvent::Kind::midi && span->track == event.track))
                events.push_back (std::move (event));
        }
    for (const auto& reason : tracks.schedule (events))
        tell (reason);
    if (transport == Transport::starting)
        startPlaying();
}

void StudioSession::hear (const char* line)
{
    const Lock lock (mutex);
    if (line != nullptr)
        hearMessage (juce::JSON::parse (juce::String::fromUTF8 (line)));
    else if (! isEnding)
    {
        hasScript = false;
        isReady = true;
        fail ("The studio's Node program has ended. Keys still play; open the studio again to run its script.");
    }
    lookAhead();
    changed.notify_all();
}

void StudioSession::hearMessage (const juce::var& message)
{
    if (message.hasProperty ("id"))
    {
        const auto found = awaited.find (static_cast<juce::int64> (message["id"]));
        if (found == awaited.end())
            return;
        const auto answered = std::move (found->second);
        awaited.erase (found);
        const auto& error = message["error"];
        if (error["askAgain"]) // the script was started again behind another hook, and every call that waited is lost
            look.askAgain();
        else if (error.isObject() && hasScript)
            fail ("The hook \"" + error["hook"].toString() + "\" failed: " + error["message"].toString());
        if (answered)
            answered ({ message["result"], error["message"].toString() });
    }
    else if (message.hasProperty ("error"))
        fail ("The hook \"" + message["error"]["hook"].toString() + "\" failed: " + message["error"]["message"].toString());
    else if (message.hasProperty ("call"))
        carryOut (message["call"]["name"], message["call"]["args"]);
    else if (message.hasProperty ("log"))
        log (message["log"]);
    else if (message.hasProperty ("restarted"))
        fail ("The script was started again: " + message["restarted"]["message"].toString());
    else if (message.hasProperty ("failed"))
    {
        hasScript = false;
        const auto told = "The script cannot run: " + message["failed"]["message"].toString();
        mistakes[studio.script] = told; // until it is put right
        if (firstFailure.isEmpty())
            firstFailure = told;
        log (told);
        showProblems();
    }
    else if (message.hasProperty ("applied"))
    {
        const auto& applied = message["applied"];
        const auto mistake = applied["mistake"].toString();
        const auto kind = applied["kind"].toString();
        if (kind == ownData && mistakes.count (applied["file"]) == 0)
            return; // the script wrote it, and there is nothing to say
        settle (applied["file"], mistake);
        if (mistake.isEmpty() && kind == savedData)
            retake (0.0, {});
        if (mistake.isEmpty() && kind == savedScript)
        {
            firstFailure.clear();
            if (std::exchange (hasScript, true))
                retake (0.0, {});
            else if (transport != Transport::stopped)
                look.begin (playhead());
        }
    }
    else if (message.hasProperty ("settled"))
    {
        const auto& files = *message["settled"].getArray();
        if (recorder != nullptr && std::any_of (files.begin(), files.end(), [this] (const auto& file) { return mistakes.count (file) == 0; }))
            studio_recorder_record (recorder.get());
    }
    else if (message.hasProperty ("ready"))
    {
        pagesAddress = message["ready"]["pages"];
        hasScript = message["ready"]["script"];
        isReady = true;
        showState(); // a hook may read it from the first call on
    }
}

void StudioSession::carryOut (const juce::String& name, const juce::var& arguments)
{
    if (name == "play")
        play();
    else if (name == "stop")
        stop();
    else if (name == "setTempo")
        tell (setTempo (arguments[0]));
    else if (name == "setLevel")
        tell (tracks.setLevel (arguments[0], arguments[1]));
    else if (name == "retake")
        retake (arguments[0], arguments[1]);
    else if (name == "setControl")
        tell (tracks.setControl (arguments[0], arguments[1], arguments[2]));
    else if (name == "sendMidi")
    {
        if (const auto midi = readMidi (arguments[1]); midi.has_value())
            send ({ arguments[0], *midi, juce::Time::getMillisecondCounterHiRes() });
        else
            tell ("sendMidi was given " + juce::JSON::toString (arguments[1], true) + ", which is not the bytes of one MIDI message.");
    }
    else if (name == "save")
    {
        if (recorder != nullptr)
            studio_recorder_save (recorder.get(), arguments[0].toString().toRawUTF8());
    }
    else if (name == "openSong")
        openSong (arguments[0]);
    else if (name == "newSong")
    {
        const auto before = songs.open();
        tell (songs.make (arguments[0]));
        if (songs.open() != before)
            followSong();
    }
    else if (name == "openWindow")
        tell (app.openWindow ? app.openWindow (arguments[0]) : juce::String());
}

bool StudioSession::waitUntilAhead (int milliseconds)
{
    Lock lock (mutex);
    if (runtime.isRender)
    {
        showState(); // at the same beats each time
        followScripts();
    }
    lookAhead();
    return changed.wait_for (lock, std::chrono::milliseconds (milliseconds), [this] {
        return transport == Transport::stopped || (runtime.isRender && firstFailure.isNotEmpty())
               || (transport == Transport::playing && (! hasScript || look.isAhead (playhead(), tracks.beatsIn (aheadSeconds))));
    });
}

void StudioSession::run()
{
    for (int looks = 0; ! threadShouldExit(); ++looks)
    {
        {
            const Lock lock (mutex);
            handOverMidi();
            followBindings();
            followScripts();
            followRecorder();
            lookAhead();
            if (looks % looksPerShow == 0)
                showState();
        }
        wait (lookEveryMilliseconds);
    }
}
} // namespace studio_host
