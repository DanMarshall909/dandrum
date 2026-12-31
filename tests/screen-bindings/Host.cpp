// Stands where a product's web view stands in the screen-bindings round-trip test. Each line read is a call as
// a page sends it, `{"call": name, "args": [values]}`; each line written is the answer the page would receive.
// The line `{"drain": true}` stands for a tick of the host's UI timer, and is answered with the events sent.
// The calls are registered and answered by the generated Bindings.h, and implemented by the Rust core beside it.
#include <functional>
#include <iostream>
#include <map>
#include <string>

#include <juce_core/juce_core.h>

#include "Bindings.h"

namespace
{
/// Takes the place of juce::WebBrowserComponent::Options: it keeps the functions a web view would be given.
struct Registered
{
    using Completion = std::function<void (juce::var)>;
    using Function = std::function<void (const juce::Array<juce::var>&, Completion)>;

    [[nodiscard]] Registered withNativeFunction (const juce::Identifier& name, Function function) const
    {
        auto next = *this;
        next.functions[name.toString()] = std::move (function);
        return next;
    }

    std::map<juce::String, Function> functions;
};

constexpr const char* drainKey = "drain";
} // namespace

int main()
{
    const auto registered = dandrum::screen_bindings::withCalls (Registered {});
    for (std::string line; std::getline (std::cin, line);)
    {
        const auto message = juce::JSON::parse (juce::String::fromUTF8 (line.c_str()));
        if (message.hasProperty (drainKey))
        {
            // What a host's UI timer does: take the events Rust has raised and send each to the page.
            juce::Array<juce::var> sent;
            dandrum::screen_bindings::drainEvents ([&sent] (const char* event, const juce::var& payload)
            {
                auto* entry = new juce::DynamicObject();
                entry->setProperty ("event", event);
                entry->setProperty ("payload", payload);
                sent.add (juce::var (entry));
            });
            std::cout << juce::JSON::toString (juce::var (sent), true) << std::endl;
            continue;
        }
        const auto call = message["call"].toString();
        juce::Array<juce::var> values;
        if (const auto* given = message["args"].getArray())
            values = *given;
        juce::var answer;
        if (const auto found = registered.functions.find (call); found != registered.functions.end())
            found->second (values, [&answer] (juce::var result) { answer = std::move (result); });
        else // a web view has no function of that name to call; the dispatcher's own answer is what a host sends
            answer = dandrum::screen_bindings::dispatch (call, values.isEmpty() ? juce::var() : values[0]);
        // The same text a web view sends the page: JUCE's JSON, numbers to 15 decimal places.
        std::cout << juce::JSON::toString (answer, true) << std::endl;
    }
    return 0;
}
