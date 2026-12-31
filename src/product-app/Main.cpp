// The program of every product of kind `app`: Dandrum's own main. It opens the audio and MIDI devices, plays
// the product's patch and shows the product's page as its window. A product holds none of this.
#include <iostream>

#include <juce_audio_utils/juce_audio_utils.h>

#include "ProductApp.h"
#include "ProductEntry.h"

namespace
{
/// The product's page, or the Patch Player's knobs in a build without a web view, as the app's one window.
class ProductWindow final : public juce::DocumentWindow
{
public:
    ProductWindow (const juce::String& title, juce::AudioProcessorEditor* editor)
        : DocumentWindow (title, juce::LookAndFeel::getDefaultLookAndFeel().findColour (backgroundColourId), closeButton | minimiseButton)
    {
        setUsingNativeTitleBar (true);
        setResizable (editor->isResizable(), false);
        setContentOwned (editor, true);
        centreWithSize (getWidth(), getHeight());
        setVisible (true);
    }

    void closeButtonPressed() override { juce::JUCEApplication::getInstance()->systemRequestedQuit(); }

private:
    JUCE_DECLARE_NON_COPYABLE_WITH_LEAK_DETECTOR (ProductWindow)
};

class Application final : public juce::JUCEApplication
{
public:
    const juce::String getApplicationName() override { return JUCE_APPLICATION_NAME_STRING; }
    const juce::String getApplicationVersion() override { return JUCE_APPLICATION_VERSION_STRING; }
    bool moreThanOneInstanceAllowed() override { return true; }

    void initialise (const juce::String&) override
    {
        app = std::make_unique<product_app::ProductApp> (patch_player::createProduct());
        // Without an audio output the app still opens: its page is there, and it sounds once a device is chosen.
        if (const auto error = app->start (devices); error.isNotEmpty())
            std::cerr << getApplicationName() << ": the audio output could not be opened: " << error << '\n';
        window = std::make_unique<ProductWindow> (getApplicationName(), app->processor().createEditorIfNeeded());
    }

    void shutdown() override
    {
        window.reset(); // the editor goes before the processor it shows
        if (app != nullptr)
            app->stop();
        app.reset();
    }

    void systemRequestedQuit() override { quit(); }

private:
    juce::AudioDeviceManager devices;
    std::unique_ptr<product_app::ProductApp> app;
    std::unique_ptr<ProductWindow> window;
};
} // namespace

START_JUCE_APPLICATION (Application)
