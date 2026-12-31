#pragma once

// What an app product's own test uses: an audio device that plays into memory when the test asks, so that an
// app can be started, played and stopped with no sound card and no waiting.
#include <algorithm>
#include <cmath>
#include <functional>
#include <iostream>
#include <stdexcept>
#include <utility>

#include <juce_audio_utils/juce_audio_utils.h>

namespace product_app_checks
{
inline constexpr double sampleRate = 48000.0;
inline constexpr int blockSize = 64;
inline constexpr int outputChannels = 2;
inline constexpr const char* deviceTypeName = "Test";
inline constexpr const char* deviceName = "Test output";

inline void require (bool condition, const juce::String& reason)
{
    if (! condition)
        throw std::runtime_error (reason.toStdString());
}

/// A stereo output that renders one block each time the test calls play().
class TestDevice final : public juce::AudioIODevice
{
public:
    /// Told when a device is made and when it goes, so the test can reach the one the app opened.
    explicit TestDevice (std::function<void (TestDevice*)> announceToUse)
        : AudioIODevice (deviceName, deviceTypeName), announce (std::move (announceToUse)), buffer (outputChannels, blockSize)
    {
        announce (this);
    }

    ~TestDevice() override
    {
        close();
        announce (nullptr);
    }

    /// Plays one block through whatever the device was started with, and returns it.
    const juce::AudioBuffer<float>& play()
    {
        buffer.clear();
        if (callback != nullptr)
            callback->audioDeviceIOCallbackWithContext (nullptr, 0, buffer.getArrayOfWritePointers(), outputChannels, blockSize, {});
        return buffer;
    }

    juce::StringArray getOutputChannelNames() override { return { "Left", "Right" }; }
    juce::StringArray getInputChannelNames() override { return {}; }
    juce::Array<double> getAvailableSampleRates() override { return { sampleRate }; }
    juce::Array<int> getAvailableBufferSizes() override { return { blockSize }; }
    int getDefaultBufferSize() override { return blockSize; }

    juce::String open (const juce::BigInteger&, const juce::BigInteger&, double, int) override
    {
        opened = true;
        return {};
    }

    void close() override
    {
        stop();
        opened = false;
    }

    bool isOpen() override { return opened; }

    void start (juce::AudioIODeviceCallback* callbackToUse) override
    {
        callback = callbackToUse;
        if (callback != nullptr)
            callback->audioDeviceAboutToStart (this);
    }

    void stop() override
    {
        if (auto* stopping = std::exchange (callback, nullptr))
            stopping->audioDeviceStopped();
    }

    bool isPlaying() override { return callback != nullptr; }
    juce::String getLastError() override { return {}; }
    int getCurrentBufferSizeSamples() override { return blockSize; }
    double getCurrentSampleRate() override { return sampleRate; }
    int getCurrentBitDepth() override { return 32; }

    juce::BigInteger getActiveOutputChannels() const override
    {
        juce::BigInteger channels;
        channels.setRange (0, outputChannels, true);
        return channels;
    }

    juce::BigInteger getActiveInputChannels() const override { return {}; }
    int getOutputLatencyInSamples() override { return 0; }
    int getInputLatencyInSamples() override { return 0; }

private:
    std::function<void (TestDevice*)> announce;
    juce::AudioBuffer<float> buffer;
    juce::AudioIODeviceCallback* callback = nullptr;
    bool opened = false;
};

/// The one kind of device a test's AudioDeviceManager has, so that the app opens the test's device and no other.
class TestDeviceType final : public juce::AudioIODeviceType
{
public:
    /// With `present` false the machine has no audio output at all.
    explicit TestDeviceType (std::function<void (TestDevice*)> announceToUse, bool presentToUse = true)
        : AudioIODeviceType (deviceTypeName), announce (std::move (announceToUse)), present (presentToUse)
    {
    }

    void scanForDevices() override {}
    juce::StringArray getDeviceNames (bool wantInputNames) const override
    {
        return wantInputNames || ! present ? juce::StringArray() : juce::StringArray (deviceName);
    }
    int getDefaultDeviceIndex (bool) const override { return 0; }
    int getIndexOfDevice (juce::AudioIODevice* device, bool) const override { return device != nullptr ? 0 : -1; }
    bool hasSeparateInputsAndOutputs() const override { return false; }

    juce::AudioIODevice* createDevice (const juce::String& outputName, const juce::String&) override
    {
        return present && outputName == deviceName ? new TestDevice (announce) : nullptr;
    }

private:
    std::function<void (TestDevice*)> announce;
    bool present;
};

/// The devices of a machine that has the test's output and nothing else.
struct TestDevices
{
    TestDevices()
    {
        manager.addAudioDeviceType (std::make_unique<TestDeviceType> ([this] (TestDevice* opened) { device = opened; }));
    }

    /// The loudest sample of the next `blocks` blocks.
    float loudest (int blocks)
    {
        auto peak = 0.0f;
        for (int block = 0; block < blocks; ++block)
            peak = juce::jmax (peak, device->play().getMagnitude (0, blockSize));
        return peak;
    }

    juce::AudioDeviceManager manager;
    TestDevice* device = nullptr; // the device the app has open, or nothing
};

/// Runs each test and reports as the other product tests do.
inline int run (std::initializer_list<std::pair<const char*, std::function<void()>>> tests)
{
    auto failures = 0;
    for (const auto& [name, test] : tests)
    {
        try
        {
            test();
            std::cout << "ok   " << name << '\n';
        }
        catch (const std::exception& error)
        {
            ++failures;
            std::cout << "FAIL " << name << ": " << error.what() << '\n';
        }
    }
    return failures == 0 ? 0 : 1;
}
} // namespace product_app_checks
