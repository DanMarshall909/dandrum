const ROLE_SUFFIXES = [
  ['start', ['start_offset']],
  ['end', ['end_offset']],
  ['fadeIn', ['fade_in_ms']],
  ['fadeOut', ['fade_out_ms']],
  ['zeroSnap', ['snap_zero_crossing']],
  ['pitch', ['pitch_semitones', 'pitch_ratio']],
  ['loopMode', ['loop_mode']],
  ['loopStart', ['loop_start']],
  ['loopEnd', ['loop_end']],
  ['loopFade', ['loop_fade']],
  ['level', ['level']],
  ['pan', ['pan']],
];

const DEFAULT_CHROMATIC_PADS = [
  { note: 60, label: 'C3', key: 'KeyA', keyHint: 'A' },
  { note: 62, label: 'D3', key: 'KeyS', keyHint: 'S' },
  { note: 64, label: 'E3', key: 'KeyD', keyHint: 'D' },
  { note: 65, label: 'F3', key: 'KeyF', keyHint: 'F' },
  { note: 67, label: 'G3', key: 'KeyG', keyHint: 'G' },
  { note: 69, label: 'A3', key: 'KeyH', keyHint: 'H' },
  { note: 71, label: 'B3', key: 'KeyJ', keyHint: 'J' },
  { note: 72, label: 'C4', key: 'KeyK', keyHint: 'K' },
];

const QWERTY_BINDINGS = [
  { key: 'KeyA', keyHint: 'A' },
  { key: 'KeyS', keyHint: 'S' },
  { key: 'KeyD', keyHint: 'D' },
  { key: 'KeyF', keyHint: 'F' },
  { key: 'KeyG', keyHint: 'G' },
  { key: 'KeyH', keyHint: 'H' },
  { key: 'KeyJ', keyHint: 'J' },
  { key: 'KeyK', keyHint: 'K' },
];

function matchRoleCandidate(parameters, suffixes) {
  const matches = parameters.filter((param) => {
    const id = String(param?.id ?? '');
    return suffixes.some((suffix) => id === suffix || id.endsWith(`.${suffix}`));
  });
  if (matches.length === 0) return null;
  matches.sort((a, b) => {
    const depthDiff = String(a.id).split('.').length - String(b.id).split('.').length;
    if (depthDiff !== 0) return depthDiff;
    const rank = (id) => suffixes.findIndex((s) => id === s || id.endsWith(`.${s}`));
    return rank(String(a.id)) - rank(String(b.id));
  });
  return matches[0].id;
}

export function resolveSamplerParameterIds(parameters = []) {
  const roles = {};
  const claimed = new Set();
  for (const [role, suffixes] of ROLE_SUFFIXES) {
    const id = matchRoleCandidate(parameters, suffixes);
    roles[role] = id;
    if (id) claimed.add(id);
  }
  const extraParameters = parameters.filter((param) => !claimed.has(param?.id));
  return { roles, extraParameters };
}

function formatZoneLabel(id, note) {
  const cleaned = String(id ?? '')
    .replace(/[_-]+/g, ' ')
    .replace(/\s+(soft|hard|alt|[ab])$/i, '')
    .trim();
  return cleaned ? `${cleaned} (${note})` : `Note ${note}`;
}

export function resolvePlaybarPads(document) {
  const zones = (document?.maps ?? []).flatMap((map) => map?.zones ?? []);
  if (zones.length === 0) return DEFAULT_CHROMATIC_PADS;

  const hasWideRange = zones.some(
    (z) => Number(z?.keyHigh ?? 0) - Number(z?.keyLow ?? 0) >= 12
      || (Number(z?.keyLow ?? 0) <= 60 && Number(z?.keyHigh ?? 0) >= 72),
  );
  if (hasWideRange) return DEFAULT_CHROMATIC_PADS;

  const byNote = new Map();
  for (const zone of zones) {
    const note = Number(zone?.keyLow);
    if (!Number.isFinite(note) || byNote.has(note)) continue;
    byNote.set(note, formatZoneLabel(zone?.id, note));
  }
  const entries = Array.from(byNote.entries())
    .sort((a, b) => a[0] - b[0])
    .slice(0, QWERTY_BINDINGS.length);
  if (entries.length === 0) return DEFAULT_CHROMATIC_PADS;

  return entries.map(([note, label], index) => ({
    note,
    label,
    key: QWERTY_BINDINGS[index].key,
    keyHint: QWERTY_BINDINGS[index].keyHint,
  }));
}
