#include "PatchPlayerProcessor.h"

juce::AudioProcessor* JUCE_CALLTYPE createPluginFilter()
{
    using Processor = patch_player::PatchPlayerProcessor;
#if JucePlugin_IsSynth
    return new Processor (Processor::Kind::instrument);
#else
    return new Processor (Processor::Kind::effect);
#endif
}
