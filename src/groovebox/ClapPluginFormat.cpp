#include "ClapPluginFormat.h"

#include <array>
#include <memory>

#include <juce_gui_extra/juce_gui_extra.h>

#include "PluginChain.h"
#include "RustText.h"

namespace groovebox
{
namespace
{
constexpr int pumpHz = 60;

// The keys that `Description` and `Parameter` in clap_host.rs give their JSON.
const juce::Identifier idKey { "id" };
const juce::Identifier nameKey { "name" };
const juce::Identifier vendorKey { "vendor" };
const juce::Identifier versionKey { "version" };
const juce::Identifier isInstrumentKey { "is_instrument" };
const juce::Identifier minimumKey { "minimum" };
const juce::Identifier maximumKey { "maximum" };
const juce::Identifier defaultKey { "default" };
const juce::Identifier isSteppedKey { "is_stepped" };
const juce::Identifier isAutomatableKey { "is_automatable" };

/// JUCE identifies a plugin within its file by a number, and CLAP by text.
int numberFor (const juce::String& id) { return id.hashCode(); }

juce::PluginDescription descriptionFrom (const juce::var& plugin, const juce::String& path)
{
    const juce::File file (path);
    juce::PluginDescription description;
    description.name = plugin[nameKey].toString();
    description.descriptiveName = description.name;
    description.pluginFormatName = ClapPluginFormat::formatName;
    description.isInstrument = plugin[isInstrumentKey];
    description.category = description.isInstrument ? "Instrument" : "Effect";
    description.manufacturerName = plugin[vendorKey].toString();
    description.version = plugin[versionKey].toString();
    description.fileOrIdentifier = path;
    description.lastFileModTime = file.getLastModificationTime();
    description.lastInfoUpdateTime = juce::Time::getCurrentTime();
    description.uniqueId = numberFor (plugin[idKey].toString());
    description.deprecatedUid = description.uniqueId;
    return description;
}

juce::var describe (const juce::String& path, juce::String& error)
{
    RustText message;
    const RustText json (groovebox_clap_describe (path.toRawUTF8(), message.out()));
    error = message.toString();
    return juce::JSON::parse (json.toString());
}

struct PluginDeleter
{
    void operator() (ClapPlugin* plugin) const { groovebox_clap_free (plugin); }
};
using PluginHandle = std::unique_ptr<ClapPlugin, PluginDeleter>;

/// JUCE's values go from 0 to 1, and CLAP's over the range of the parameter.
class ClapParameter final : public juce::HostedAudioProcessorParameter
{
public:
    ClapParameter (ClapPlugin& owner, std::uint32_t number, const juce::var& info)
        : plugin (owner),
          index (number),
          id (info[idKey].toString()),
          name (info[nameKey].toString()),
          range (static_cast<double> (info[minimumKey]), static_cast<double> (info[maximumKey])),
          defaultValue (toNormalised (info[defaultKey])),
          isStepped (info[isSteppedKey]),
          canAutomate (info[isAutomatableKey])
    {
    }

    juce::String getParameterID() const override { return id; }
    float getValue() const override { return toNormalised (groovebox_clap_value (&plugin, index)); }
    void setValue (float value) override { groovebox_clap_set_value (&plugin, index, fromNormalised (value)); }
    float getDefaultValue() const override { return defaultValue; }
    juce::String getName (int maximumLength) const override { return name.substring (0, maximumLength); }
    juce::String getLabel() const override { return {}; }
    bool isDiscrete() const override { return isStepped; }
    int getNumSteps() const override
    {
        return isStepped ? juce::roundToInt (range.getLength()) + 1 : AudioProcessorParameter::getNumSteps();
    }
    bool isAutomatable() const override { return canAutomate; }
    juce::String getText (float value, int) const override
    {
        return RustText (groovebox_clap_value_text (&plugin, index, fromNormalised (value))).toString();
    }
    float getValueForText (const juce::String& text) const override
    {
        return toNormalised (text.getDoubleValue());
    }

private:
    double fromNormalised (float value) const
    {
        const auto exact = range.getStart() + static_cast<double> (value) * range.getLength();
        return isStepped ? std::round (exact) : exact;
    }
    float toNormalised (double value) const
    {
        const auto length = range.getLength();
        return length > 0.0 ? static_cast<float> (juce::jlimit (0.0, 1.0, (value - range.getStart()) / length)) : 0.0f;
    }

    ClapPlugin& plugin;
    const std::uint32_t index;
    const juce::String id, name;
    const juce::Range<double> range;
    const float defaultValue;
    const bool isStepped, canAutomate;
};

class ClapInstance;

#if JUCE_LINUX || JUCE_BSD
/// Holds the window that the plugin draws in.
class ClapEditor final : public juce::AudioProcessorEditor
{
public:
    ClapEditor (juce::AudioProcessor& owner, ClapPlugin& pluginToShow)
        : AudioProcessorEditor (owner), plugin (pluginToShow)
    {
        addAndMakeVisible (window);
        // Plugins look for the parent on their own connection to the X server,
        // and JUCE may not have sent the request that creates it. Asking the
        // server where the mouse is sends all that waits.
        juce::Desktop::getMousePosition();
        std::uint32_t width = 0, height = 0;
        isOpen = groovebox_clap_open_editor (&plugin, window.getHostWindowID(), &width, &height);
        setResizable (isOpen && groovebox_clap_can_resize_editor (&plugin), false);
        setPhysicalSize (width, height);
    }

    ~ClapEditor() override
    {
        if (isOpen)
            groovebox_clap_close_editor (&plugin);
    }

    bool hasOpened() const noexcept { return isOpen; }

    void setPhysicalSize (std::uint32_t width, std::uint32_t height)
    {
        const juce::ScopedValueSetter<bool> guard (isFollowingPlugin, true);
        setSize (juce::roundToInt (width / scale()), juce::roundToInt (height / scale()));
    }

    void resized() override
    {
        window.setBounds (getLocalBounds());
        if (! isOpen || isFollowingPlugin)
            return;
        auto width = static_cast<std::uint32_t> (juce::roundToInt (getWidth() * scale()));
        auto height = static_cast<std::uint32_t> (juce::roundToInt (getHeight() * scale()));
        groovebox_clap_resize_editor (&plugin, &width, &height);
    }

private:
    /// CLAP sizes are physical pixels on X11.
    static double scale()
    {
        const auto* display = juce::Desktop::getInstance().getDisplays().getPrimaryDisplay();
        return display != nullptr ? display->scale : 1.0;
    }

    ClapPlugin& plugin;
    juce::XEmbedComponent window { true, false };
    bool isOpen = false, isFollowingPlugin = false;
};
#endif

class ClapInstance final : public juce::AudioPluginInstance, public StateSource, private juce::Timer
{
public:
    ClapInstance (PluginHandle opened, juce::PluginDescription descriptionToUse)
        : AudioPluginInstance (buses (*opened)), plugin (std::move (opened)), description (std::move (descriptionToUse))
    {
        messages.reserve (static_cast<std::size_t> (maxMidiEvents));
        const auto parameters =
            juce::JSON::parse (RustText (groovebox_clap_parameters (plugin.get())).toString());
        for (int index = 0; index < parameters.size(); ++index)
            addHostedParameter (std::make_unique<ClapParameter> (*plugin, static_cast<std::uint32_t> (index),
                                                                 parameters[index]));
        startTimerHz (pumpHz);
    }

    ~ClapInstance() override { stopTimer(); }

    void fillInPluginDescription (juce::PluginDescription& target) const override { target = description; }
    const juce::String getName() const override { return description.name; }
    bool acceptsMidi() const override { return true; }
    bool producesMidi() const override { return false; }
    double getTailLengthSeconds() const override { return 0.0; }
    int getNumPrograms() override { return 1; }
    int getCurrentProgram() override { return 0; }
    void setCurrentProgram (int) override {}
    const juce::String getProgramName (int) override { return {}; }
    void changeProgramName (int, const juce::String&) override {}

    void prepareToPlay (double sampleRate, int maximumBlock) override
    {
        const juce::ScopedLock lock (getCallbackLock());
        isPrepared = groovebox_clap_activate (plugin.get(), sampleRate, static_cast<std::uint32_t> (maximumBlock));
        setLatencySamples (static_cast<int> (groovebox_clap_latency (plugin.get())));
    }

    void releaseResources() override
    {
        const juce::ScopedLock lock (getCallbackLock());
        isPrepared = false;
        groovebox_clap_deactivate (plugin.get());
    }

    void processBlock (juce::AudioBuffer<float>& buffer, juce::MidiBuffer& midi) override
    {
        // A chain that plays this holds the lock already, and keeps what it misses.
        const juce::ScopedTryLock lock (getCallbackLock());
        if (! lock.isLocked() || ! isPrepared || buffer.getNumChannels() < stereo)
        {
            buffer.clear();
            return;
        }
        messages.clear();
        for (const auto metadata : midi)
        {
            if (metadata.numBytes > 3 || messages.size() == static_cast<std::size_t> (maxMidiEvents))
                continue;
            MidiInput message { static_cast<std::uint32_t> (metadata.samplePosition), {} };
            std::copy_n (metadata.data, metadata.numBytes, message.bytes);
            messages.push_back (message);
        }
        Transport transport { 120.0, 0.0, false };
        if (auto* head = getPlayHead())
            if (const auto position = head->getPosition())
                transport = { position->getBpm().orFallback (transport.tempo),
                              position->getPpqPosition().orFallback (0.0), position->getIsPlaying() };
        groovebox_clap_process (plugin.get(), buffer.getWritePointer (0), buffer.getWritePointer (1),
                                static_cast<std::uint32_t> (buffer.getNumSamples()), messages.data(), messages.size(),
                                transport);
    }
    using AudioProcessor::processBlock;

    void getStateInformation (juce::MemoryBlock& destination) override
    {
        saveState (destination);
    }

    bool saveState (juce::MemoryBlock& destination) override
    {
        destination.reset();
        {
            // A plugin that is not being played has not had its new values yet.
            const juce::ScopedLock lock (getCallbackLock());
            groovebox_clap_pass_on_values (plugin.get());
        }
        return groovebox_clap_save_state (plugin.get(), &destination,
                                          [] (void* context, const std::uint8_t* data, std::size_t size)
                                          { static_cast<juce::MemoryBlock*> (context)->append (data, size); });
    }

    void setStateInformation (const void* data, int size) override
    {
        groovebox_clap_load_state (plugin.get(), static_cast<const std::uint8_t*> (data),
                                   static_cast<std::size_t> (size));
    }

    bool hasEditor() const override
    {
       #if JUCE_LINUX || JUCE_BSD
        return groovebox_clap_has_editor (plugin.get());
       #else
        return false; // the app shows its own controls instead
       #endif
    }

    juce::AudioProcessorEditor* createEditor() override
    {
       #if JUCE_LINUX || JUCE_BSD
        auto editor = std::make_unique<ClapEditor> (*this, *plugin);
        return editor->hasOpened() ? editor.release() : nullptr;
       #else
        return nullptr;
       #endif
    }

private:
    static BusesProperties buses (const ClapPlugin& plugin)
    {
        std::uint32_t inputs = 0, outputs = 0;
        groovebox_clap_channels (&plugin, &inputs, &outputs);
        auto result = BusesProperties().withOutput ("Output", juce::AudioChannelSet::stereo(), true);
        return inputs > 0 ? result.withInput ("Input", juce::AudioChannelSet::stereo(), true) : result;
    }

    void timerCallback() override
    {
        const auto requests = groovebox_clap_pump (plugin.get());
        if (requests.restart && isPrepared)
            prepareToPlay (getSampleRate(), getBlockSize());
        if (requests.latencyChanged)
            setLatencySamples (static_cast<int> (groovebox_clap_latency (plugin.get())));
        if (requests.valuesChanged)
            for (auto* parameter : getParameters())
                parameter->sendValueChangedMessageToListeners (parameter->getValue());
       #if JUCE_LINUX || JUCE_BSD
        if (auto* editor = dynamic_cast<ClapEditor*> (getActiveEditor()))
        {
            if (requests.width > 0 && requests.height > 0)
                editor->setPhysicalSize (requests.width, requests.height);
            if (requests.editorClosed)
                if (auto* frame = editor->findParentComponentOfClass<juce::DocumentWindow>())
                    frame->closeButtonPressed();
        }
       #endif
    }

    PluginHandle plugin;
    const juce::PluginDescription description;
    bool isPrepared = false;
    std::vector<MidiInput> messages;
};
} // namespace

void ClapPluginFormat::findAllTypesForFile (juce::OwnedArray<juce::PluginDescription>& results,
                                            const juce::String& file)
{
    juce::String error;
    const auto found = describe (file, error);
    for (int index = 0; index < found.size(); ++index)
        results.add (new juce::PluginDescription (descriptionFrom (found[index], file)));
}

bool ClapPluginFormat::fileMightContainThisPluginType (const juce::String& file)
{
    return juce::File::isAbsolutePath (file) && file.endsWithIgnoreCase (fileExtension);
}

juce::String ClapPluginFormat::getNameOfPluginFromIdentifier (const juce::String& file)
{
    return juce::File (file).getFileNameWithoutExtension();
}

bool ClapPluginFormat::pluginNeedsRescanning (const juce::PluginDescription& description)
{
    return juce::File (description.fileOrIdentifier).getLastModificationTime() != description.lastFileModTime;
}

bool ClapPluginFormat::doesPluginStillExist (const juce::PluginDescription& description)
{
    return juce::File (description.fileOrIdentifier).exists();
}

juce::StringArray ClapPluginFormat::searchPathsForPlugins (const juce::FileSearchPath& directories, bool recursive,
                                                           bool)
{
    juce::StringArray files;
    for (int index = 0; index < directories.getNumPaths(); ++index)
        for (const auto& entry : juce::RangedDirectoryIterator (directories[index], recursive,
                                                                juce::String ("*") + fileExtension,
                                                                juce::File::findFilesAndDirectories))
            files.add (entry.getFile().getFullPathName());
    return files;
}

juce::FileSearchPath ClapPluginFormat::getDefaultLocationsToSearch()
{
    // The places that the CLAP specification lists.
    juce::FileSearchPath paths (juce::SystemStats::getEnvironmentVariable ("CLAP_PATH", {})
                                    .replaceCharacter (juce::File::getSeparatorChar() == '/' ? ':' : ';', ';'));
   #if JUCE_WINDOWS
    paths.add (juce::File::getSpecialLocation (juce::File::globalApplicationsDirectory)
                   .getChildFile ("Common Files\\CLAP"));
    paths.add (juce::File::getSpecialLocation (juce::File::windowsLocalAppData).getChildFile ("Programs\\Common\\CLAP"));
   #elif JUCE_MAC
    paths.add (juce::File ("/Library/Audio/Plug-Ins/CLAP"));
    paths.add (juce::File ("~/Library/Audio/Plug-Ins/CLAP"));
   #else
    paths.add (juce::File ("~/.clap"));
    paths.add (juce::File ("/usr/lib/clap"));
    paths.add (juce::File ("/usr/local/lib/clap"));
   #endif
    return paths;
}

void ClapPluginFormat::createPluginInstance (const juce::PluginDescription& description, double, int,
                                             PluginCreationCallback callback)
{
    juce::String error;
    const auto& path = description.fileOrIdentifier;
    const auto found = describe (path, error);
    for (int index = 0; index < found.size(); ++index)
    {
        const auto id = found[index][idKey].toString();
        if (numberFor (id) != description.uniqueId)
            continue;
        RustText message;
        if (auto* opened = groovebox_clap_open (path.toRawUTF8(), id.toRawUTF8(), message.out()))
            callback (std::make_unique<ClapInstance> (PluginHandle (opened), descriptionFrom (found[index], path)), {});
        else
            callback (nullptr, message.toString());
        return;
    }
    callback (nullptr, error.isNotEmpty() ? error : path + " does not have " + description.name);
}
} // namespace groovebox
