#include "StudioRender.h"

#include <cmath>

#include <juce_dsp/juce_dsp.h>

namespace studio_host
{
namespace
{
constexpr int renderBlock = 480;
constexpr int wavBits = 24;
constexpr int patience = 30000;    // milliseconds for a script to load or to answer
constexpr int transformOrder = 11; // 2048 frames, within the 2400 of a figure
constexpr double silent = 1.0e-5;

/// What is heard of a track or of the mix, from the first frame.
struct Sound
{
    juce::String name;
    std::vector<float> channels[StudioPlayer::outputChannels];

    void add (const juce::AudioBuffer<float>& audio)
    {
        for (int channel = 0; channel < StudioPlayer::outputChannels; ++channel)
        {
            const auto* samples = audio.getReadPointer (channel);
            channels[channel].insert (channels[channel].end(), samples, samples + audio.getNumSamples());
        }
    }
};

double rounded (double value, double steps) { return std::round (value * steps) / steps; }

juce::var figuresOf (const Sound& sound)
{
    juce::dsp::FFT transform (transformOrder);
    juce::dsp::WindowingFunction<float> window (static_cast<std::size_t> (transform.getSize()), juce::dsp::WindowingFunction<float>::hann);
    std::vector<float> spectrum (static_cast<std::size_t> (transform.getSize()) * 2);
    juce::Array<juce::var> levels, brightness;
    auto peak = 0.0f;
    const auto frames = static_cast<int> (sound.channels[0].size());
    for (int start = 0; start < frames; start += figureFrames)
    {
        const auto length = juce::jmin (figureFrames, frames - start);
        auto power = 0.0;
        std::fill (spectrum.begin(), spectrum.end(), 0.0f);
        for (const auto& channel : sound.channels)
            for (int frame = 0; frame < length; ++frame)
            {
                const auto sample = channel[static_cast<std::size_t> (start + frame)];
                power += sample * sample;
                peak = juce::jmax (peak, std::abs (sample));
                if (frame < transform.getSize())
                    spectrum[static_cast<std::size_t> (frame)] += sample;
            }
        const auto level = std::sqrt (power / (length * StudioPlayer::outputChannels));
        window.multiplyWithWindowingTable (spectrum.data(), static_cast<std::size_t> (transform.getSize()));
        transform.performFrequencyOnlyForwardTransform (spectrum.data(), true);
        // Where the middle of the sound's energy lies, which rises as a filter opens. A steady offset is no tone.
        auto weighted = 0.0, total = 0.0;
        for (int bin = 1; bin <= transform.getSize() / 2; ++bin)
        {
            const double size = spectrum[static_cast<std::size_t> (bin)];
            weighted += size * size * bin * renderRate / transform.getSize();
            total += size * size;
        }
        levels.add (rounded (level, 1.0e5));
        brightness.add (level > silent && total > silent ? std::round (weighted / total) : 0.0);
    }
    auto* figures = new juce::DynamicObject;
    figures->setProperty ("peak", rounded (peak, 1.0e5));
    figures->setProperty ("level", levels);
    figures->setProperty ("brightness", brightness);
    return figures;
}

bool writeWav (const juce::File& file, const Sound& sound)
{
    file.deleteFile();
    auto stream = std::make_unique<juce::FileOutputStream> (file);
    if (! stream->openedOk())
        return false;
    std::unique_ptr<juce::AudioFormatWriter> writer (juce::WavAudioFormat().createWriterFor (
        stream.get(), renderRate, static_cast<unsigned> (StudioPlayer::outputChannels), wavBits, {}, 0));
    if (writer == nullptr)
        return false;
    stream.release(); // the writer's now
    const float* const channels[] { sound.channels[0].data(), sound.channels[1].data() };
    return writer->writeFromFloatArrays (channels, StudioPlayer::outputChannels, static_cast<int> (sound.channels[0].size()));
}

/// Keeps what each track plays and when each event happens.
class Recorder final : public StudioPlayer::Listener
{
public:
    explicit Recorder (const juce::StringArray& names)
    {
        for (const auto& name : names)
            tracks.push_back ({ name, {} });
    }

    void trackPlayed (std::size_t track, const juce::AudioBuffer<float>& audio) override { tracks[track].add (audio); }

    void eventHappened (const PlayedEvent& event) override
    {
        auto* written = new juce::DynamicObject;
        written->setProperty ("frame", played + event.frame);
        written->setProperty ("beat", rounded (beat + event.frame * beatsPerFrame, 1.0e6));
        written->setProperty (event.bytes.isArray() ? "output" : "track", event.track);
        written->setProperty ("kind", event.kind);
        if (event.bytes.isArray())
            written->setProperty ("bytes", event.bytes);
        else if (event.control.isEmpty())
            written->setProperty ("note", event.note);
        else
            written->setProperty ("control", event.control);
        if (event.value.has_value())
            written->setProperty (event.control.isEmpty() ? "velocity" : "value", rounded (*event.value, 1.0e6));
        if (event.rampFrames > 0)
            written->setProperty ("rampFrames", event.rampFrames);
        events.add (written);
    }

    std::vector<Sound> tracks;
    Sound mix { "mix", {} };
    juce::Array<juce::var> events;
    juce::int64 played = 0; // frames before this block
    double beat = 0.0, beatsPerFrame = 0.0;
};
} // namespace

juce::String renderStudio (const StudioDescription& studio, StudioRuntime runtime, int bars, const juce::StringArray& midiOutputs, const StudioSession::Log& log)
{
    if (bars < 1 || bars > mostBars)
        return "A render is of 1 to " + juce::String (mostBars) + " bars.";
    runtime.isRender = true;
    StudioSession session (studio, std::move (runtime), log);
    session.setApp ({ [&midiOutputs] { return noDevices (midiOutputs); }, {}, {}, {} });
    auto& player = session.player();
    if (const auto error = player.error(); error.isNotEmpty())
        return error;
    player.prepare (renderRate);
    if (const auto error = session.start(); error.isNotEmpty())
        return error;
    if (! session.waitUntilReady (patience))
        return "The script did not load in time.";

    Recorder recorder (player.trackNames());
    player.setListener (&recorder);
    if (session.failure().isEmpty())
        session.play();
    const double end = bars * beatsPerBar;
    for (auto isStarted = false;;)
    {
        // Nothing is played past a beat that the script has not answered for.
        if (session.failure().isEmpty() && ! session.waitUntilAhead (patience))
            return "The script did not answer in time.";
        if (const auto failure = session.failure(); failure.isNotEmpty())
            return failure;
        const auto status = player.status();
        isStarted = isStarted || status.isPlaying;
        recorder.beat = status.position;
        recorder.beatsPerFrame = player.beatsIn (1.0 / renderRate);
        const auto left = std::ceil ((end - status.position) / recorder.beatsPerFrame - 1.0e-6);
        if (left <= 0.0 || (isStarted && ! status.isPlaying)) // or the script stopped it
            break;
        juce::AudioBuffer<float> block (StudioPlayer::outputChannels, static_cast<int> (juce::jmin (left, static_cast<double> (renderBlock))));
        player.render (block);
        recorder.mix.add (block);
        recorder.played += block.getNumSamples();
    }

    auto* figures = new juce::DynamicObject;
    auto* figuresOfTracks = new juce::DynamicObject;
    juce::var written (figures);
    figures->setProperty ("sampleRate", renderRate);
    figures->setProperty ("frames", recorder.played);
    figures->setProperty ("framesPerFigure", figureFrames);
    figures->setProperty ("lateNotes", static_cast<juce::int64> (player.status().lateNotes));
    figures->setProperty ("mix", figuresOf (recorder.mix));
    figures->setProperty ("tracks", figuresOfTracks);
    const auto folder = studio.folder.getChildFile (renderFolder);
    auto isWritten = folder.createDirectory().wasOk() && writeWav (folder.getChildFile (mixFile), recorder.mix);
    for (const auto& track : recorder.tracks)
    {
        figuresOfTracks->setProperty (track.name, figuresOf (track));
        isWritten = isWritten && writeWav (folder.getChildFile ("track-" + juce::File::createLegalFileName (track.name) + ".wav"), track);
    }
    isWritten = isWritten && folder.getChildFile (eventsFile).replaceWithText (juce::JSON::toString (juce::var (recorder.events)), false, false, "\n")
                && folder.getChildFile (figuresFile).replaceWithText (juce::JSON::toString (written), false, false, "\n");
    return isWritten ? juce::String() : "The render could not be written to " + folder.getFullPathName() + ".";
}
} // namespace studio_host
