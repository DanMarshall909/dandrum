#include <juce_audio_utils/juce_audio_utils.h>

#include "GrooveboxDevices.h"
#if DANDRUM_GROOVEBOX_PADS
 #include "GrooveboxPadsWindow.h"
#endif
#include "GrooveboxView.h"

namespace groovebox
{
namespace
{
const juce::String devicesKey = "devices";
const juce::String pluginsKey = "plugins";
const juce::String projectKey = "project";
const juce::String windowKey = "window";
const juce::String filePattern = juce::String ("*") + GrooveboxEngine::fileExtension;

/// A window that only hides when it is closed.
class ToolWindow final : public juce::DocumentWindow
{
public:
    ToolWindow (const juce::String& name, juce::Component* content)
        : DocumentWindow (name, juce::LookAndFeel::getDefaultLookAndFeel().findColour (backgroundColourId), closeButton)
    {
        setUsingNativeTitleBar (true);
        setResizable (true, false);
        setContentOwned (content, true);
        centreWithSize (getWidth(), getHeight());
        setVisible (true);
    }
    void closeButtonPressed() override { setVisible (false); }
};
} // namespace

class Application final : public juce::JUCEApplication
{
public:
    const juce::String getApplicationName() override { return JUCE_APPLICATION_NAME_STRING; }
    const juce::String getApplicationVersion() override { return JUCE_APPLICATION_VERSION_STRING; }
    bool moreThanOneInstanceAllowed() override { return true; }

    void initialise (const juce::String& commandLine) override
    {
        juce::PropertiesFile::Options options;
        options.applicationName = getApplicationName();
       #if JUCE_LINUX || JUCE_BSD
        options.folderName = ".config/Dandrum"; // in the home folder
       #else
        options.folderName = "Dandrum";
       #endif
        options.osxLibrarySubFolder = "Application Support";
        options.filenameSuffix = ".settings";
        properties.setStorageParameters (options);

        library = std::make_unique<PluginLibrary>();
        if (const auto known = settings().getXmlValue (pluginsKey))
            library->known.recreateFromXml (*known);
        engine = std::make_unique<GrooveboxEngine> (*library);
        juce::String deviceError;
        devices = std::make_unique<GrooveboxDevices> (*engine, settings().getXmlValue (devicesKey).get(), deviceError);

        GrooveboxActions actions;
        actions.newProject = [this] { ifSaved ([this] { view->closePluginWindows(); engine->newProject(); }); };
        actions.open = [this] { ifSaved ([this] { chooseProject(); }); };
        actions.save = [this] { save ({}); };
        actions.saveAs = [this] { saveAs ({}); };
        actions.showDevices = [this] { showDevices(); };
        actions.scanPlugins = [this] { showPlugins(); };
       #if DANDRUM_GROOVEBOX_PADS
        actions.showPads = [this] { showPads(); };
       #endif
        window = std::make_unique<Window> (*this);
        view = new GrooveboxView (*engine, *library, devices->keyboard, std::move (actions));
        window->show (view, settings().getValue (windowKey));
        if (deviceError.isNotEmpty())
            view->showMessage ("No sound: " + deviceError);

        const auto given = juce::ArgumentList (getApplicationName(), commandLine);
        const auto path = given.size() > 0 ? given[0].resolveAsFile() : juce::File (settings().getValue (projectKey));
        if (path.existsAsFile() || given.size() > 0)
        {
            // If a plugin of the project crashes the app, the next start is without it.
            settings().setValue (projectKey, juce::String());
            properties.saveIfNeeded();
            open (path);
            settings().setValue (projectKey, engine->projectFile().getFullPathName());
        }
    }

    void shutdown() override
    {
        if (window != nullptr)
            settings().setValue (windowKey, window->getWindowStateAsString());
        if (devices != nullptr)
            settings().setValue (devicesKey, devices->manager.createStateXml().get());
        if (library != nullptr)
            settings().setValue (pluginsKey, library->known.createXml().get());
        if (engine != nullptr)
            settings().setValue (projectKey, engine->projectFile().getFullPathName());
        properties.saveIfNeeded();
        // Windows first, as they show plugins; then the devices, as they play them.
       #if DANDRUM_GROOVEBOX_PADS
        padsWindow.reset();
       #endif
        deviceWindow.reset();
        pluginWindow.reset();
        window.reset();
        devices.reset();
        engine.reset();
        library.reset();
    }

    void systemRequestedQuit() override
    {
        ifSaved ([] { quit(); });
    }

private:
    class Window final : public juce::DocumentWindow
    {
    public:
        explicit Window (Application& ownerToUse)
            : DocumentWindow (ownerToUse.getApplicationName(), juce::Colours::black, allButtons), owner (ownerToUse)
        {
            setUsingNativeTitleBar (true);
        }
        void show (GrooveboxView* content, const juce::String& saved)
        {
            setContentOwned (content, true);
            setResizable (true, false);
            setResizeLimits (GrooveboxView::minimumWidth, GrooveboxView::minimumHeight, GrooveboxView::maximumWidth,
                             GrooveboxView::maximumHeight);
            if (! restoreWindowStateFromString (saved))
                centreWithSize (getWidth(), getHeight());
            setVisible (true);
        }
        void closeButtonPressed() override { owner.systemRequestedQuit(); }

    private:
        Application& owner;
    };

    juce::PropertiesFile& settings() { return *properties.getUserSettings(); }

    /// Offers to save, then goes on unless the user cancels.
    void ifSaved (std::function<void()> next)
    {
        if (! engine->hasUnsavedChanges())
        {
            next();
            return;
        }
        const auto options = juce::MessageBoxOptions::makeOptionsYesNoCancel (
            juce::MessageBoxIconType::QuestionIcon, "Save the project?", "It has changes that are not saved.", "Save",
            "Discard", "Cancel", window.get());
        question = juce::AlertWindow::showScopedAsync (options,
                                                       [this, next = std::move (next)] (int answer)
                                                       {
                                                           if (answer == 1)
                                                               save (next);
                                                           else if (answer == 2)
                                                               next();
                                                       });
    }

    void save (std::function<void()> next)
    {
        if (engine->projectFile() == juce::File())
            saveAs (std::move (next));
        else
            saveTo (engine->projectFile(), next);
    }

    void saveTo (const juce::File& file, const std::function<void()>& next)
    {
        juce::StringArray warnings;
        const auto result = engine->save (file, warnings);
        warnings.insert (0, "Saved " + file.getFullPathName());
        view->showMessage (result.wasOk() ? warnings.joinIntoString (".  ") : result.getErrorMessage());
        if (result.wasOk() && next != nullptr)
            next();
    }

    juce::File firstFolder() const
    {
        const auto& current = engine->projectFile();
        return current == juce::File() ? juce::File::getSpecialLocation (juce::File::userDocumentsDirectory) : current;
    }

    void saveAs (std::function<void()> next)
    {
        chooser = std::make_unique<juce::FileChooser> ("Save the project", firstFolder(), filePattern);
        chooser->launchAsync (juce::FileBrowserComponent::saveMode | juce::FileBrowserComponent::canSelectFiles
                                  | juce::FileBrowserComponent::warnAboutOverwriting,
                              [this, next = std::move (next)] (const juce::FileChooser& closed)
                              {
                                  const auto typed = closed.getResult();
                                  if (typed == juce::File())
                                      return;
                                  // The dialog has asked only about the name as it was typed.
                                  const auto file = GrooveboxEngine::withExtension (typed);
                                  if (file != typed && file.exists())
                                      askToReplace (file, next);
                                  else
                                      saveTo (file, next);
                              });
    }

    void askToReplace (const juce::File& file, std::function<void()> next)
    {
        const auto options = juce::MessageBoxOptions::makeOptionsOkCancel (
            juce::MessageBoxIconType::WarningIcon, "Replace " + file.getFileName() + "?",
            "There is a project with this name.", "Replace", "Cancel", window.get());
        question = juce::AlertWindow::showScopedAsync (options,
                                                       [this, file, next = std::move (next)] (int answer)
                                                       {
                                                           if (answer == 1)
                                                               saveTo (file, next);
                                                       });
    }

    void chooseProject()
    {
        chooser = std::make_unique<juce::FileChooser> ("Open a project", firstFolder(), filePattern);
        chooser->launchAsync (juce::FileBrowserComponent::openMode | juce::FileBrowserComponent::canSelectFiles,
                              [this] (const juce::FileChooser& closed)
                              {
                                  if (const auto file = closed.getResult(); file != juce::File())
                                      open (file);
                              });
    }

    void open (const juce::File& file)
    {
        juce::StringArray warnings;
        const auto result = engine->open (file, warnings);
        view->showMessage (result.failed() ? result.getErrorMessage() : warnings.joinIntoString ("  "));
    }

    void showDevices()
    {
        if (deviceWindow == nullptr)
        {
            auto* selector = new juce::AudioDeviceSelectorComponent (devices->manager, 0, 0, 2, 2, true, true, true, false);
            selector->setSize (520, 520);
            deviceWindow = std::make_unique<ToolWindow> ("Audio and MIDI", selector);
        }
        deviceWindow->setVisible (true);
        deviceWindow->toFront (true);
    }

   #if DANDRUM_GROOVEBOX_PADS
    void showPads()
    {
        if (padsWindow == nullptr)
            padsWindow = std::make_unique<GrooveboxPadsWindow> (*engine, devices->keyboard);
        padsWindow->setVisible (true);
        padsWindow->toFront (true);
    }
   #endif

    void showPlugins()
    {
        if (pluginWindow == nullptr)
        {
            // If a plugin crashes the app during a scan, this file names it and
            // the next scan leaves it out.
            const auto scanned = settings().getFile().getSiblingFile ("groovebox-scanning.txt");
            auto* list = new juce::PluginListComponent (library->formats, library->known, scanned, &settings());
            list->setSize (760, 480);
            pluginWindow = std::make_unique<ToolWindow> ("Plugins", list);
        }
        pluginWindow->setVisible (true);
        pluginWindow->toFront (true);
    }

    juce::ApplicationProperties properties;
    std::unique_ptr<PluginLibrary> library;
    std::unique_ptr<GrooveboxEngine> engine;
    std::unique_ptr<GrooveboxDevices> devices;
    std::unique_ptr<Window> window;
    GrooveboxView* view = nullptr; // owned by the window
    std::unique_ptr<ToolWindow> deviceWindow, pluginWindow;
   #if DANDRUM_GROOVEBOX_PADS
    std::unique_ptr<GrooveboxPadsWindow> padsWindow;
   #endif
    std::unique_ptr<juce::FileChooser> chooser;
    juce::ScopedMessageBox question;
};
} // namespace groovebox

START_JUCE_APPLICATION (groovebox::Application)
