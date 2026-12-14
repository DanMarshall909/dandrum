const registry = new Map();
let defaultPanel = null;

/** Register the fallback Altitude 1 auto-generated panel. */
export function setDefaultPanel(Component) {
  defaultPanel = Component;
}

/** Register an Altitude 2 specialized panel for a module type. */
export function registerPanel(moduleType, Component) {
  registry.set(moduleType, Component);
}

/** Resolve a specialized panel or fall back cleanly to Altitude 1 MetadataAutoPanel. */
export function resolvePanel(moduleType) {
  if (moduleType && registry.has(moduleType)) {
    return registry.get(moduleType);
  }
  return defaultPanel;
}

/** List registered module types for inspection and tests. */
export function registeredModuleTypes() {
  return Array.from(registry.keys());
}
