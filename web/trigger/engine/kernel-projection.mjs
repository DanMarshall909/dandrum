export const DYNAMIC_HOST_SLOT_BASE = 0x6000;

export const LEGACY_ADVANCED_DRUMS_SLOTS = Object.freeze([
  [0x1001, 'drums.pitch_ratio'],
  [0x1002, 'drums.start_offset'],
  [0x1003, 'drums.level'],
  [0x1004, 'drums.pan'],
  [0x1005, 'drums.variation'],
  [0x2001, 'drums.kick.pitch_ratio'],
  [0x2002, 'drums.kick.start_offset'],
  [0x2003, 'drums.kick.level'],
  [0x2004, 'drums.kick.pan'],
  [0x3001, 'drums.snare.pitch_ratio'],
  [0x3002, 'drums.snare.start_offset'],
  [0x3003, 'drums.snare.level'],
  [0x3004, 'drums.snare.pan'],
  [0x3005, 'drums.snare.variation'],
  [0x4001, 'drums.closed_hat.pitch_ratio'],
  [0x4002, 'drums.closed_hat.start_offset'],
  [0x4003, 'drums.closed_hat.level'],
  [0x4004, 'drums.closed_hat.pan'],
  [0x5001, 'drums.open_hat.pitch_ratio'],
  [0x5002, 'drums.open_hat.start_offset'],
  [0x5003, 'drums.open_hat.level'],
  [0x5004, 'drums.open_hat.pan'],
  [0x5005, 'drums.open_hat.variation'],
]);

const LEGACY_SLOT_MAP = new Map(LEGACY_ADVANCED_DRUMS_SLOTS.map(([slot, id]) => [id, slot]));

export const legacyHostSlot = id => LEGACY_SLOT_MAP.get(id) ?? null;
export const rootParameterId = (moduleId, portName) => `root.${moduleId}.${portName}`;
export const polyParameterId = (polyId, moduleId, portName) => `poly.${polyId}.${moduleId}.${portName}`;
export const layerParameterId = (polyId, layerId, paramKey) => `poly.${polyId}.layer.${layerId}.${paramKey}`;
export const busId = rootPortName => `bus.${rootPortName}`;

const titleCase = text => String(text ?? '')
  .replace(/[_.-]+/g, ' ')
  .trim()
  .replace(/\b\w/g, char => char.toUpperCase());

function nextSlotAllocator(usedSlots) {
  let cursor = DYNAMIC_HOST_SLOT_BASE;
  return explicit => {
    if (Number.isInteger(explicit) && explicit > 0) {
      usedSlots.add(explicit);
      return explicit;
    }
    while (usedSlots.has(cursor)) cursor += 1;
    const assigned = cursor;
    usedSlots.add(assigned);
    cursor += 1;
    return assigned;
  };
}

function inferGroupLabel(id, editScope, controlGroup) {
  const parts = String(id ?? '').split('.');
  if (parts.length > 1) return parts.slice(0, -1).map(titleCase).join(' · ');
  if (editScope === 'group' && Number.isInteger(controlGroup)) return `Group ${controlGroup}`;
  if (editScope === 'poly_region') return 'Poly Region';
  if (editScope === 'layer') return 'Layer';
  if (editScope === 'module') return 'Module';
  return 'Instrument';
}

function inferDomain(leaf, min, max) {
  if (leaf === 'pan' || leaf === 'Pan') return 'pan';
  if (leaf === 'pitch_ratio' || leaf === 'Tune' || leaf === 'Fine' || leaf === 'Lush Tune') return 'pitch';
  if (Number.isFinite(min) && Number.isFinite(max) && min < 0 && max > 0) return 'bipolar';
  return 'linear';
}

function inferUnit(leaf, portUnit) {
  if (portUnit) return portUnit;
  if (leaf === 'pitch_ratio') return 'ratio';
  if (leaf === 'pan') return 'pan';
  return 'normalised';
}

function inferUpdateTiming(leaf, mapsTo) {
  if (leaf === 'start_offset' || leaf === 'Start' || String(mapsTo ?? '').endsWith('start_offset')) {
    return 'next_event';
  }
  return 'live';
}

export function deriveParameterMetadata(rawParam, graphPort, graphAlias, allocateSlot) {
  const id = rawParam.id;
  const leaf = id.split('.').at(-1);
  const min = rawParam.minValue ?? graphPort?.min ?? rawParam.physicalMin ?? rawParam.min ?? 0;
  const max = rawParam.maxValue ?? graphPort?.max ?? rawParam.physicalMax ?? rawParam.max ?? 1;
  const explicitSlot = rawParam.hostSlot ?? graphAlias?.host_slot ?? legacyHostSlot(id);
  const hostSlot = allocateSlot(explicitSlot);
  const editScope = rawParam.editScope ?? graphAlias?.edit_scope
    ?? ((rawParam.nativeScope === 'sampleGroup' || rawParam.scope === 'sampleGroup' || /\.group_\d+_/.test(graphPort?.maps_to ?? ''))
      ? 'group'
      : 'instrument');
  const domain = rawParam.domain ?? graphAlias?.domain ?? inferDomain(leaf, min, max);
  const unit = rawParam.unit && rawParam.unit !== 'normalised'
    ? rawParam.unit
    : (graphAlias?.unit ?? inferUnit(leaf, graphPort?.unit));
  const updateTiming = rawParam.updateTiming ?? graphAlias?.update_timing ?? inferUpdateTiming(leaf, graphAlias?.maps_to);
  const valueType = rawParam.valueType ?? graphAlias?.value_type ?? 'float';
  const enumValues = rawParam.enumValues ?? graphAlias?.enum_values ?? [];
  const eligibility = rawParam.eligibility ?? graphAlias?.eligibility ?? { automation: true, modulation: true, preset: true };
  const provenance = rawParam.provenance
    ?? (graphAlias?.template_id && graphAlias?.template_role
      ? { templateId: graphAlias.template_id, templateRole: graphAlias.template_role }
      : undefined);
  const name = (rawParam.name && rawParam.name !== id ? rawParam.name : null)
    ?? graphAlias?.display_name
    ?? rawParam.name
    ?? id;
  const groupLabel = rawParam.groupLabel ?? inferGroupLabel(id, editScope, rawParam.controlGroup ?? rawParam.nativeControlGroup);

  return {
    id,
    canonicalId: rawParam.canonicalId ?? id,
    hostSlot,
    name,
    valueType,
    ...(enumValues.length ? { enumValues: [...enumValues] } : {}),
    unit,
    domain,
    ...(rawParam.step != null || graphAlias?.step != null ? { step: rawParam.step ?? graphAlias?.step } : {}),
    editScope,
    eligibility: { ...eligibility },
    updateTiming,
    ...(provenance ? { provenance: { ...provenance } } : {}),
    groupLabel,
  };
}

export function discoverBusesFromGraph(graph, documentBuses) {
  const sourceBuses = Array.isArray(documentBuses) && documentBuses.length
    ? documentBuses.filter(bus => bus.signal_type === 'audio' && bus.direction === 'output')
    : (graph?.ports ?? [])
        .filter(port => port.direction === 'output' && port.signal === 'audio')
        .map(port => ({
          id: busId(port.name),
          name: port.name,
          direction: port.direction,
          signal_type: port.signal,
          channels: typeof port.channels === 'number' ? port.channels : 2,
        }));

  if (!sourceBuses.length) {
    return [{ id: 'main', nativePortName: 'master', canonicalId: 'bus.master', name: 'Main', channels: [1, 2] }];
  }

  return sourceBuses.map(bus => {
    const portName = bus.name;
    const id = portName === 'master' ? 'main' : portName;
    const count = Number.isInteger(bus.channels) && bus.channels > 0 ? bus.channels : 2;
    return {
      id,
      nativePortName: portName,
      canonicalId: bus.id ?? busId(portName),
      name: portName === 'master' ? 'Main' : titleCase(portName),
      channels: Array.from({ length: count }, (_, index) => index + 1),
    };
  });
}

const LEGACY_MOCK_MODULES = new Map([
  ['sample', 'poly.main.sample'],
  ['lush', 'poly.main.lush'],
  ['filter', 'poly.main.filter'],
  ['amp', 'poly.main.amp'],
]);

const LEGACY_MOCK_DESTINATIONS = new Map([
  ['Amp gain', 'poly.main.amp.gain'],
  ['Filter cutoff', 'poly.main.filter.cutoff'],
  ['Filter resonance', 'poly.main.filter.resonance'],
  ['Filter drive', 'poly.main.filter.drive'],
  ['Sample start', 'poly.main.sample.start'],
  ['Pitch', 'poly.main.sample.tune'],
  ['Pan', 'poly.main.amp.pan'],
  ['Send · Reverb', 'bus.rev'],
  ['Send · Delay', 'bus.dly'],
  ['LFO 1 depth', 'poly.main.lfo_1.depth'],
]);

export function migrateLegacyMockPatch(patch) {
  const migrated = structuredClone(patch);
  const usedSlots = new Set(
    Object.values(migrated.params ?? {})
      .map(p => p.hostSlot)
      .filter(slot => Number.isInteger(slot) && slot > 0),
  );
  const allocateSlot = nextSlotAllocator(usedSlots);

  for (const module of migrated.modules ?? []) {
    module.canonicalId ??= LEGACY_MOCK_MODULES.get(module.id) ?? `poly.main.${module.id}`;
  }
  for (const bus of migrated.buses ?? []) {
    bus.canonicalId ??= busId(bus.nativePortName ?? bus.id);
  }
  for (const modulator of migrated.modulators ?? []) {
    if (modulator.id === 'Amp envelope') {
      modulator.canonicalId ??= 'poly.main.amp_envelope';
      modulator.provenance ??= { templateId: 'trigger.default_amp', templateRole: 'voice_amplitude' };
    } else {
      modulator.canonicalId ??= `poly.main.${modulator.id.toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_|_$/g, '')}`;
    }
  }
  for (const route of migrated.routes ?? []) {
    const sourceMod = migrated.modulators?.find(m => m.id === route.source);
    route.sourceCanonicalId ??= sourceMod?.canonicalId ?? route.source;
    route.destinationCanonicalId ??= LEGACY_MOCK_DESTINATIONS.get(route.destination) ?? route.destination;
    if (route.source === 'Amp envelope' && route.destination === 'Amp gain') {
      route.canonicalId ??= 'poly.main.route.voice_amplitude';
      route.provenance ??= { templateId: 'trigger.default_amp', templateRole: 'voice_amplitude' };
    } else if (route.source === 'Velocity' && route.destination === 'Amp gain') {
      route.canonicalId ??= 'poly.main.route.layer_velocity_gain';
      route.provenance ??= { templateId: 'trigger.default_velocity', templateRole: 'layer_velocity_gain' };
    } else {
      route.canonicalId ??= `poly.main.route.${route.id ?? 'custom'}`;
    }
  }
  for (const param of Object.values(migrated.params ?? {})) {
    const leaf = param.id.split('.').at(-1);
    param.canonicalId ??= LEGACY_MOCK_DESTINATIONS.get(param.id) ?? `poly.main.param.${param.id.toLowerCase().replace(/[^a-z0-9]+/g, '_').replace(/^_|_$/g, '')}`;
    param.hostSlot = allocateSlot(param.hostSlot ?? legacyHostSlot(param.id));
    param.valueType ??= 'float';
    param.domain ??= inferDomain(leaf, param.min, param.max);
    param.unit ??= inferUnit(leaf, null);
    param.editScope ??= 'instrument';
    param.eligibility ??= { automation: true, modulation: true, preset: true };
    param.updateTiming ??= inferUpdateTiming(leaf, null);
  }
  return migrated;
}

export function discoverSendTargets(patch) {
  const targets = [];
  const seen = new Set();
  const nodeIds = new Set((patch?.nodes ?? []).map(node => node.id));
  for (const chain of patch?.chains ?? []) {
    if (chain.kind !== 'fx' && !['rev', 'dly'].includes(chain.id)) continue;
    if (seen.has(chain.id)) continue;
    seen.add(chain.id);
    targets.push({ id: chain.id, label: chain.name ?? titleCase(chain.id) });
  }
  for (const bus of patch?.buses ?? []) {
    if (bus.id === 'main' || seen.has(bus.id) || nodeIds.has(bus.id)) continue;
    seen.add(bus.id);
    targets.push({ id: bus.id, label: bus.name ?? titleCase(bus.id) });
  }
  return targets;
}

/** @returns {import('./contract').CapabilityManifest} */
export function buildCapabilityManifest({ patch, graph, session, features, moduleTypes } = {}) {
  const buses = (patch?.buses ?? []).map(bus => ({
    id: bus.canonicalId ?? busId(bus.nativePortName ?? bus.id),
    nativePortName: bus.nativePortName ?? bus.id,
    name: bus.nativePortName ?? bus.name ?? bus.id,
    direction: /** @type {'output'} */ ('output'),
    signalType: /** @type {'audio'} */ ('audio'),
    channels: Array.isArray(bus.channels) ? bus.channels.length : (bus.channels ?? 2),
  }));
  const defaultReasons = {
    modulation: 'Modulation routing is unavailable on this connected adapter',
    fx: 'Insert and send FX chains are unavailable on this connected adapter',
    analysis: 'Offline sample analysis is unavailable on this connected adapter',
    multiPoly: 'Multiple poly regions require a kernel graph adapter',
    arbitraryBuses: 'Adding arbitrary output buses requires kernel graph authoring',
  };
  const resolvedFeatures = {
    modulation: false,
    fx: false,
    analysis: false,
    multiPoly: (graph?.modules?.filter(m => m.type === 'poly').length ?? 0) > 1,
    arbitraryBuses: buses.length > 0,
    dynamicHostParameterRescan: false,
    ...features,
  };
  /** @type {Record<string, string>} */
  const unavailableReasons = {};
  for (const [key, reason] of Object.entries(defaultReasons)) {
    if (!resolvedFeatures[key]) unavailableReasons[key] = reason;
  }
  const discoveredModules = moduleTypes
    ?? (graph?.module_definitions ?? []).map(def => ({ name: def.type, category: 'defined' }));
  return {
    moduleTypes: discoveredModules,
    parameters: Object.values(patch?.params ?? {}),
    buses,
    features: resolvedFeatures,
    unavailableReasons,
  };
}

const STRUCTURAL_PRESET_FIELDS = new Set([
  'modules',
  'connections',
  'ports',
  'static_params',
  'module_definitions',
  'preset_surface',
  'buses',
  'chains',
  'polyRegions',
  'triggerMetadata',
]);

export function exportCompatiblePreset(patch) {
  const values = {};
  for (const param of Object.values(patch?.params ?? {})) {
    if (param.eligibility?.preset === false) continue;
    values[param.id] = param.value;
  }
  return {
    name: `${patch?.name ?? 'Untitled'} Preset`,
    instrument: { id: patch?.id ?? 'untitled', preset_schema_version: 1 },
    values,
    assets: {},
    metadata: { author: 'Trigger' },
  };
}

export function applyCompatiblePresetValues(patch, preset) {
  if (!preset || typeof preset !== 'object') throw new Error('Invalid preset document');
  if (preset.metadata && Object.hasOwn(preset.metadata, 'trigger')) {
    throw new Error('Preset cannot declare metadata.trigger');
  }
  for (const field of STRUCTURAL_PRESET_FIELDS) {
    if (Object.hasOwn(preset, field)) {
      throw new Error(`Preset cannot declare structural field ${field}`);
    }
  }
  const next = structuredClone(patch);
  for (const [id, value] of Object.entries(preset.values ?? {})) {
    const param = next.params?.[id];
    if (!param) throw new Error(`Unknown preset parameter ${id}`);
    if (param.eligibility?.preset === false) {
      throw new Error(`Parameter ${id} is not eligible for presets`);
    }
    if (!Number.isFinite(value)) throw new Error(`Invalid preset value for ${id}`);
    param.value = Math.max(param.min ?? 0, Math.min(param.max ?? 1, value));
  }
  return next;
}
