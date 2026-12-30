#pragma once

#include <array>
#include <memory>
#include <vector>

#include "GrooveboxBindings.h"
#include "PluginLibrary.h"

namespace groovebox
{
/// Gives `send` what brings an external synth to rest on every channel.
template <typename Send>
void releaseAll (Send&& send)
{
    constexpr int sustainController = 64, centre = 0x2000;
    for (int channel = 1; channel <= channelCount; ++channel)
    {
        send (juce::MidiMessage::controllerEvent (channel, sustainController, 0));
        send (juce::MidiMessage::pitchWheel (channel, centre));
        send (juce::MidiMessage::allNotesOff (channel));
    }
}

/// The sequencer, the plugin chains and the mix. It knows no device: whoever
/// owns one calls `process`, and tests do too.
class GrooveboxEngine final : private juce::AudioPlayHead
{
public:
    explicit GrooveboxEngine (PluginLibrary& libraryToUse);
    ~GrooveboxEngine() override;

    void command (Op op, int index = 0, double value = 0.0);
    View view() const;
    PluginChain& chain (int track) { return chains[static_cast<std::size_t> (track)]; }
    const PluginChain& chain (int track) const { return chains[static_cast<std::size_t> (track)]; }

    /// Call while `process` is not running.
    void prepare (double sampleRate, int blockSize);
    /// Replaces `audio` with the mix and adds to `midiOut` what external synths
    /// receive. `audio` has two channels.
    void process (juce::AudioBuffer<float>& audio, const juce::MidiBuffer& midiIn, juce::MidiBuffer& midiOut);
    /// The highest sample of each track since the last call.
    float takeLevel (int track);

    void newProject();
    /// On failure the open project stays. Plugins that did not load are listed in
    /// `warnings`.
    juce::Result open (const juce::File& file, juce::StringArray& warnings);
    /// Plugins that failed to give their settings are listed in `warnings`, and
    /// keep the ones they last had.
    juce::Result save (const juce::File& file, juce::StringArray& warnings);
    /// The file that a name typed by the user stands for.
    static juce::File withExtension (const juce::File& typed);
    const juce::File& projectFile() const noexcept { return openFile; }
    bool hasUnsavedChanges() const;

    static constexpr const char* fileExtension = ".yaml";

private:
    struct SequencerDeleter
    {
        void operator() (Sequencer* sequencer) const { groovebox_sequencer_free (sequencer); }
    };
    using SequencerHandle = std::unique_ptr<Sequencer, SequencerDeleter>;

    /// What a project is made of when it is saved.
    struct Contents
    {
        juce::String yaml;
        /// The same without what is selected, as a look around is no change to save.
        juce::String work;
        std::vector<std::pair<juce::String, juce::MemoryBlock>> states;
        bool operator== (const Contents& other) const { return work == other.work && states == other.states; }
    };
    /// `stateFolder` is the folder's name beside the project.
    juce::Result contents (const juce::String& stateFolder, Contents& result, juce::StringArray& warnings) const;
    void replaceProject (SequencerHandle next, std::array<PluginChain::Slots, trackCount> slots,
                         const juce::var& chainsJson, const juce::File& file);

    juce::Optional<PositionInfo> getPosition() const override;
    void processPart (juce::AudioBuffer<float>& audio, juce::MidiBuffer& midiOut, int offset);
    void addClick (juce::AudioBuffer<float>& audio);

    PluginLibrary& library;
    juce::CriticalSection sequencerLock; // held for one command or block
    SequencerHandle sequencer;
    std::array<PluginChain, trackCount> chains;
    std::array<std::atomic<float>, trackCount> levels {};
    juce::File openFile;
    Contents saved;

    double rate = startRate;
    int block = startBlock;
    std::atomic<bool> silenceExternal { false };

    // Audio thread only.
    std::vector<MidiInput> input;
    std::vector<Event> events;
    std::array<juce::MidiBuffer, trackCount> trackMidi;
    std::array<float, trackCount> gains {}, wantedGains {};
    juce::AudioBuffer<float> trackAudio;
    Transport position {};
    double clickPhase = 0.0, clickStep = 0.0;
    float clickLevel = 0.0f;

    JUCE_DECLARE_NON_COPYABLE (GrooveboxEngine)
};
} // namespace groovebox
