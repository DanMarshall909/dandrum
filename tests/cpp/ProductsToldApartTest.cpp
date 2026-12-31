// A host keeps plugins apart by name and by identity. Given every product's bundle
// and Dandrum's other plugins, no two may share either.
#include <vector>

#include "ProductHostChecks.h"

int main (int argc, char** argv)
{
    using namespace product_host;
    if (argc < 3)
    {
        std::cerr << "usage: " << argv[0] << " <a.vst3> <b.vst3> [more.vst3 ...]\n";
        return 1;
    }
    const juce::ScopedJuceInitialiser_GUI juceLibrary;
    try
    {
        juce::VST3PluginFormat format;
        std::vector<juce::PluginDescription> plugins;
        for (int index = 1; index < argc; ++index)
            plugins.push_back (only (format, argv[index]));
        for (std::size_t first = 0; first < plugins.size(); ++first)
            for (std::size_t second = first + 1; second < plugins.size(); ++second)
            {
                const auto& a = plugins[first];
                const auto& b = plugins[second];
                require (a.name != b.name, juce::String (argv[first + 1]) + " and " + argv[second + 1]
                                               + " are both listed as " + a.name);
                require (a.uniqueId != b.uniqueId && a.createIdentifierString() != b.createIdentifierString(),
                         "a host could not tell " + a.name + " from " + b.name + ": they share a plugin code");
            }
        std::cout << plugins.size() << " plugins told apart\n";
        return 0;
    }
    catch (const std::exception& error)
    {
        std::cerr << error.what() << '\n';
        return 1;
    }
}
