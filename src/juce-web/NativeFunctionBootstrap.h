#pragma once

/// The page-side half of JUCE's native functions, for every Dandrum page shown
/// in a JUCE browser. It gives `window.__JUCE__.backend` a
/// `getNativeFunction (name)` whose result is a function returning a promise of
/// the host's answer: the `backend` shape that
/// `web/trigger/engine/native-transport.mjs` selects. Pass it to
/// `WebBrowserComponent::Options::withUserScript`.
namespace dandrum::web
{
inline constexpr const char* nativeFunctionBootstrap = R"JS(
(() => {
  const backend = window.__JUCE__.backend;
  let nextPromiseId = 0;
  const pending = new Map();
  backend.addEventListener('__juce__complete', ({ promiseId, result }) => {
    const resolve = pending.get(promiseId);
    if (!resolve) return;
    pending.delete(promiseId);
    resolve(result);
  });
  backend.getNativeFunction = name => (...params) => {
    const resultId = nextPromiseId++;
    const promise = new Promise(resolve => pending.set(resultId, resolve));
    backend.emitEvent('__juce__invoke', { name, params, resultId });
    return promise;
  };
})();
)JS";
} // namespace dandrum::web
