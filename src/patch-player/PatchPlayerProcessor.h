#pragma once

#include <array>
#include <atomic>
#include <functional>
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <vector>

#include <juce_audio_processors/juce_audio_processors.h>

#include "InstrumentFileWatcher.h"
#include "LivePatch.h"

namespace patch_player
{
/// A host parameter that takes its name and displayed value from the control
/// input it drives. Its identity and count never change, as hosts require.
class KnobParameter final : public juce::AudioParameterFloat
{
public:
    explicit KnobParameter (int index);

    static juce::String idFor (int index);
    void describeAs (const juce::String& portName, ControlRange portRange, float defaultValue);
    void describeAsUnused();

    juce::String getName (int maximumLength) const override;
    juce::String getText (float normalised, int maximumLength) const override;
    float getValueForText (const juce::String& text) const override;

private:
    // Hosts read this to reset the knob: the default of the port it drives.
    float getDefaultValue() const override;

    const int number;
    mutable juce::CriticalSection labelLock; // hosts ask from several threads, never the audio callback
    juce::String label;
    ControlRange portValues;
    float portDefault = 0.0f;
};

/// Plays any Dandrum patch in a host. All sound comes from the patch: this class
/// loads it, connects its ports to the host, and reloads it when it is saved.
class PatchPlayerProcessor final : public juce::AudioProcessor
{
public:
    enum class Kind { instrument, effect };

    /// A plugin of its own built on this processor: it has a title and one patch,
    /// which it always plays. It opens no file and offers none in its editor.
    struct Product
    {
        juce::String title;
        juce::String patchYaml;
        /// Makes the editor that shows the product's page. Without one, as in a build with no web view, the
        /// product shows the Patch Player's knobs.
        std::function<juce::AudioProcessorEditor* (PatchPlayerProcessor&)> screen = {};
        /// True for an app: a program of its own that opens the audio and MIDI devices, where a plugin is
        /// given them by a host.
        bool standsAlone = false;
    };

    explicit PatchPlayerProcessor (Kind kindToUse, std::optional<Product> productToPlay = std::nullopt);
    ~PatchPlayerProcessor() override;

    /// Opens a patch file and follows its changes. On failure the current patch
    /// plays on and errorText() says why. Both files are then followed, and the
    /// next one to be saved in working order plays.
    bool openFile (const juce::File& file);
    /// Loads the current file again, and first any file that failed to load.
    bool reload();
    void setAutoReload (bool shouldReload);
    bool isAutoReload() const;
    /// Checks the file once; the watcher's timer does this while the host runs.
    void pollFile()
    {
        for (auto& watcher : watchers)
            watcher.poll();
    }
    /// Writes the current patch to a new file, then opens it for editing.
    bool saveCopyAndOpen (const juce::File& file);

    struct ControlInputInfo
    {
        juce::String name;
        ControlRange range;
        ControlSource source;
    };
    struct ControlOutputInfo
    {
        juce::String name;
        int controller;
    };
    struct AudioInputInfo
    {
        juce::String name;
        AudioSource source;
    };
    struct AudioOutputInfo
    {
        juce::String name;
        AudioTarget target;
    };
    struct Surface
    {
        juce::String patchName;
        juce::File file;
        std::vector<ControlInputInfo> controlInputs;
        std::vector<ControlOutputInfo> controlOutputs;
        std::vector<AudioInputInfo> audioInputs;
        std::vector<AudioOutputInfo> audioOutputs;
    };
    Surface surface() const;
    /// Changes whenever surface() or errorText() may have.
    std::uint32_t surfaceVersion() const noexcept { return version.load(); }
    juce::String errorText() const;
    /// What went wrong in a script of the patch while it played, since the last call, or nothing. The patch plays on.
    juce::String takeScriptProblem() const;

    void bindControlInput (const juce::String& port, ControlSource source);
    void bindControlOutput (const juce::String& port, int controller);
    void bindAudioInput (const juce::String& port, AudioSource source);
    void bindAudioOutput (const juce::String& port, AudioTarget target);
    float controlInputValue (std::size_t index) const;
    float controlOutputValue (std::size_t index) const;

    KnobParameter& knob (int index) const { return *knobs[static_cast<std::size_t> (index)]; }
    /// The last MIDI controller to arrive and a count of arrivals, for MIDI learn.
    struct ControllerEvent
    {
        std::uint32_t count;
        int number;
    };
    ControllerEvent lastController() const noexcept;

    /// Starts a note for a screen with a velocity above 0 and up to 1, or ends it with 0, as a MIDI note on
    /// `screenChannel` would. Call it from one thread at a time and never from the audio callback. It waits for
    /// nothing and takes effect at the start of the next block.
    void playScreenNote (int note, float velocity) noexcept;
    static constexpr int screenChannel = 1;

    /// Why `setControlAt` would refuse a value, in words for the musician, or empty if it would not. Call it from
    /// any thread but the audio callback's.
    juce::String controlError (const juce::String& name, float value) const;
    /// Moves a control input from a frame of the next block on: as a knob does, or evenly over `rampFrames`. It
    /// keeps the value until its knob or another source bound to it moves. The last to move wins. Call it on the
    /// audio thread, before `processBlock`. It answers false for what `controlError` refuses, for a negative frame
    /// or length, when no more changes fit, and while the patch is being exchanged, when the block is silent too.
    bool setControlAt (const juce::String& name, float value, int frame, int rampFrames = 0) noexcept;
    /// Ends a ramp of `setControlAt` from a frame of the next block on. The control stays where it is then. One that
    /// does not ramp, as when its knob has taken over, is left alone. Called and refused as `setControlAt` is.
    bool endRampAt (const juce::String& name, int frame) noexcept;

    Kind kind() const noexcept { return pluginKind; }
    bool isProduct() const noexcept { return product.has_value(); }
    /// Whether this is a product that is a program of its own instead of a plugin.
    bool standsAlone() const noexcept { return product.has_value() && product->standsAlone; }

    void prepareToPlay (double sampleRate, int samplesPerBlock) override;
    void releaseResources() override {}
    void reset() override { resetRequested = true; }
    bool isBusesLayoutSupported (const BusesLayout& layouts) const override;
    void processBlock (juce::AudioBuffer<float>& buffer, juce::MidiBuffer& midi) override;
    using juce::AudioProcessor::processBlock;
    juce::AudioProcessorEditor* createEditor() override;
    bool hasEditor() const override { return true; }
    const juce::String getName() const override;
    bool acceptsMidi() const override { return true; }
    bool producesMidi() const override { return true; }
    double getTailLengthSeconds() const override;
    int getNumPrograms() override { return 1; }
    int getCurrentProgram() override { return 0; }
    void setCurrentProgram (int) override {}
    const juce::String getProgramName (int) override { return {}; }
    void changeProgramName (int, const juce::String&) override {}
    void getStateInformation (juce::MemoryBlock& destination) override;
    void setStateInformation (const void* data, int size) override;

    static constexpr const char* instrumentName = "Dandrum Patch Player";
    static constexpr const char* effectName = "Dandrum Patch Player FX";

private:
    struct Bindings
    {
        std::map<juce::String, int> controlInputs, controlOutputs, audioInputs, audioOutputs;
    };
    struct KnobValue
    {
        int knob;
        float value;
    };
    struct LoadedSettings
    {
        Bindings bindings;
        std::vector<KnobValue> knobs;
    };
    /// Saved state whose patch could not be loaded. It is saved again unchanged
    /// until a patch loads, so that opening a project never loses its patch.
    struct UnloadedState
    {
        juce::MemoryBlock data;
        juce::File file;
        LoadedSettings settings;
    };

    static BusesProperties hostBuses();
    Bindings currentBindings() const;
    std::vector<KnobValue> applyBindings (LivePatch& next, const Bindings& saved) const;
    /// Prepares and exchanges the patch without telling the host. Empty on failure.
    std::optional<std::vector<KnobValue>> exchangePatch (const juce::String& yaml, const juce::File& file,
                                                         const LoadedSettings& settings);
    /// Exchanges the patch, then tells the host. Call it with nothing locked:
    /// hosts may call back.
    bool replacePatch (const juce::String& yaml, const juce::File& file, const LoadedSettings& settings);
    void follow (const juce::File& file);
    void setError (const juce::String& message);
    void describeKnobs();
    const juce::MidiBuffer& withScreenNotes (const juce::MidiBuffer& hostMidi) noexcept;
    void announceChange();
    template <typename Ports, typename Field>
    void setBinding (Ports LivePatch::* ports, const juce::String& name, Field field, int value);

    const Kind pluginKind;
    const std::optional<Product> product;
    std::vector<KnobParameter*> knobs;

    // Held by everything but the audio callback, which takes only patchLock and
    // never waits for it.
    mutable std::recursive_mutex mutex;
    juce::SpinLock patchLock;
    std::unique_ptr<LivePatch> patch;
    juce::String patchYaml, lastError;
    juce::File patchFile;
    std::optional<UnloadedState> unloaded;
    double preparedRate = 48000.0;
    int preparedBlock = 512;

    std::atomic<std::uint32_t> version { 0 };
    std::atomic<std::uint32_t> controllerEvent { 0 }; // arrivals above the low byte, number in it
    std::atomic<bool> resetRequested { false };
    MidiState midiState;                              // audio callback only
    juce::MidiBuffer midiOut;
    // What a screen wants of each note: its MIDI velocity in the low byte, 0 for ended, and above it a count of
    // the times it was set, so that a note ended and struck again between two blocks is seen to have changed.
    static constexpr int noteCount = 128;
    static constexpr std::uint32_t velocityMask = 0xff;
    std::array<std::atomic<std::uint32_t>, noteCount> screenNotes {};
    std::atomic<std::uint32_t> screenChanges { 0 };
    std::array<std::uint32_t, noteCount> screenNotesPlayed {}; // audio callback only, as the two below
    std::uint32_t screenChangesPlayed = 0;
    juce::MidiBuffer screenMidi;
    static constexpr int screenMidiBytes = 8192; // every note ended and struck again, and a block of host MIDI
    // One follows the file that plays, the other a file that was asked for and is
    // loading or failed to. They change roles when that file loads, so that no
    // save in between is missed. Last, so that their timers stop first.
    InstrumentFileWatcher& playingWatcher() noexcept { return watchers[playingIndex.load()]; }
    InstrumentFileWatcher& requestedWatcher() noexcept { return watchers[1 - playingIndex.load()]; }
    std::atomic<std::size_t> playingIndex { 0 };
    std::array<InstrumentFileWatcher, 2> watchers;

    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (PatchPlayerProcessor)
};

juce::AudioProcessorEditor* createPatchPlayerEditor (PatchPlayerProcessor& processor);
} // namespace patch_player
