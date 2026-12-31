// Stands where a product's web view stands, for tests/js/ProductScreenTest.mjs: the starter instrument's own
// processor and patch, with the calls a page makes answered by the generated dispatch. Each line read is one of
//   {"call": name, "args": [values]}   a call as a page sends it; answered as the page would be
//   {"play": frames}                   plays that much audio; answered with the left channel's samples
//   {"clock": milliseconds}            moves the clock on and ticks the host's UI timer; answered with the events sent
#include <iostream>
#include <string>

#include <juce_audio_utils/juce_audio_utils.h>

#include "Bindings.h"
#include "PatchPlayerProcessor.h"
#include "ProductScreen.h"

namespace
{
constexpr double sampleRate = 48000.0;
constexpr int blockSize = 64;
constexpr const char* callKey = "call";
constexpr const char* playKey = "play";
constexpr const char* clockKey = "clock";
} // namespace

int main (int argc, char** argv)
{
    if (argc != 3)
    {
        std::cerr << "usage: dandrum-product-screen-host <title> <patch.yaml>\n";
        return 2;
    }
    const juce::ScopedJuceInitialiser_GUI juceLibrary;
    using patch_player::PatchPlayerProcessor;
    PatchPlayerProcessor processor (PatchPlayerProcessor::Kind::instrument,
                                    PatchPlayerProcessor::Product { argv[1], juce::File (argv[2]).loadFileAsString() });
    processor.enableAllBuses();
    processor.setRateAndBufferSizeDetails (sampleRate, blockSize);
    processor.prepareToPlay (sampleRate, blockSize);
    juce::AudioBuffer<float> buffer (juce::jmax (processor.getTotalNumInputChannels(), processor.getTotalNumOutputChannels()), blockSize);
    auto now = 0.0;
    patch_player::ProductScreen screen (processor, [&now] { return now; });

    for (std::string line; std::getline (std::cin, line);)
    {
        const auto message = juce::JSON::parse (juce::String::fromUTF8 (line.c_str()));
        juce::var answer;
        if (message.hasProperty (playKey))
        {
            juce::Array<juce::var> samples;
            for (int frame = 0; frame < static_cast<int> (message[playKey]); frame += blockSize)
            {
                juce::MidiBuffer midi;
                buffer.clear();
                processor.processBlock (buffer, midi);
                for (int index = 0; index < blockSize; ++index)
                    samples.add (static_cast<double> (buffer.getSample (0, index)));
            }
            answer = samples;
        }
        else if (message.hasProperty (clockKey))
        {
            now += static_cast<double> (message[clockKey]);
            juce::Array<juce::var> sent;
            screen.tick ([&sent] (const char* event, const juce::var& payload)
            {
                auto* entry = new juce::DynamicObject();
                entry->setProperty ("event", event);
                entry->setProperty ("payload", payload);
                sent.add (juce::var (entry));
            });
            answer = sent;
        }
        else
        {
            const auto call = message[callKey].toString();
            const auto* given = message["args"].getArray();
            const auto values = given != nullptr && ! given->isEmpty() ? (*given)[0] : juce::var (new juce::DynamicObject());
            // Dandrum's own calls first, then the product's: a name neither declares is refused by the product's dispatch.
            answer = dandrum::screen_calls::dispatch (screen, call, values);
            if (! answer["ok"] && answer["error"]["code"].toString() == dandrum::screen_calls::codes::unknownCall)
                answer = dandrum::screen_bindings::dispatch (call, values);
        }
        std::cout << juce::JSON::toString (answer, true) << std::endl;
    }
    return 0;
}
