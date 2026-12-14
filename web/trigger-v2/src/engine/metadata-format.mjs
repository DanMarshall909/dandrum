/** Clamp a number to [min, max], returning min if non-finite. */
export function clamp(value, min, max) {
  if (!Number.isFinite(value)) return min;
  return Math.min(max, Math.max(min, value));
}

/** Convert normalized [0, 1] into physical units using ParameterMetadata bounds. */
export function normalizedToPhysical(meta, normalized) {
  const norm = clamp(normalized, 0, 1);
  const min = Number(meta?.minValue ?? 0);
  const max = Number(meta?.maxValue ?? 1);
  if (meta?.valueType === 'bool') {
    return norm >= 0.5 ? 1 : 0;
  }
  if (meta?.valueType === 'enum' && Array.isArray(meta.enumValues) && meta.enumValues.length > 0) {
    const idx = Math.min(meta.enumValues.length - 1, Math.round(norm * (meta.enumValues.length - 1)));
    return idx;
  }
  let physical = min + norm * (max - min);
  if (meta?.valueType === 'int') {
    physical = Math.round(physical);
  } else if (Number.isFinite(meta?.step) && meta.step > 0) {
    physical = Math.round((physical - min) / meta.step) * meta.step + min;
  }
  return clamp(physical, min, max);
}

/** Convert physical value back into normalized [0, 1] using ParameterMetadata bounds. */
export function physicalToNormalized(meta, physical) {
  if (meta?.valueType === 'bool') {
    return Number(physical) >= 0.5 ? 1 : 0;
  }
  if (meta?.valueType === 'enum' && Array.isArray(meta.enumValues) && meta.enumValues.length > 1) {
    const idx = clamp(Math.round(Number(physical)), 0, meta.enumValues.length - 1);
    return idx / (meta.enumValues.length - 1);
  }
  const min = Number(meta?.minValue ?? 0);
  const max = Number(meta?.maxValue ?? 1);
  const span = max - min;
  if (!(span > 0)) return 0;
  return clamp((Number(physical) - min) / span, 0, 1);
}

/** Step a normalized value by discrete deltaSteps using metadata step/enum/range. */
export function stepNormalizedValue(meta, currentNormalized, deltaSteps) {
  if (meta?.valueType === 'bool') {
    return deltaSteps > 0 ? 1 : 0;
  }
  if (meta?.valueType === 'enum' && Array.isArray(meta.enumValues) && meta.enumValues.length > 1) {
    const count = meta.enumValues.length - 1;
    const currentIndex = Math.round(clamp(currentNormalized, 0, 1) * count);
    return clamp(currentIndex + Math.sign(deltaSteps), 0, count) / count;
  }
  const min = Number(meta?.minValue ?? 0);
  const max = Number(meta?.maxValue ?? 1);
  const span = max - min;
  if (!(span > 0)) return clamp(currentNormalized, 0, 1);
  const stepFrac = Number.isFinite(meta?.step) && meta.step > 0 ? meta.step / span : 0.02;
  return clamp(currentNormalized + deltaSteps * stepFrac, 0, 1);
}

/** Format a parameter value strictly from ParameterMetadata without name heuristics. */
export function formatParameterValue(meta, normalizedValue) {
  const norm = clamp(normalizedValue, 0, 1);
  if (meta?.valueType === 'bool') {
    return norm >= 0.5 ? 'On' : 'Off';
  }
  if (meta?.valueType === 'enum' && Array.isArray(meta.enumValues) && meta.enumValues.length > 0) {
    const idx = Math.min(meta.enumValues.length - 1, Math.round(norm * (meta.enumValues.length - 1)));
    return String(meta.enumValues[idx]);
  }
  const physical = normalizedToPhysical(meta, norm);
  const unit = (meta?.unit ?? '').trim();
  const formattedNumber = formatNumber(physical, meta);
  if (!unit) return formattedNumber;
  if (unit === '%' || unit === 'st' || unit === '°') {
    return `${formattedNumber}${unit}`;
  }
  return `${formattedNumber} ${unit}`;
}

/** Format physical value without unit suffix for inline numeric editing. */
export function formatEditableValue(meta, normalizedValue) {
  const norm = clamp(normalizedValue, 0, 1);
  if (meta?.valueType === 'bool') {
    return norm >= 0.5 ? 'On' : 'Off';
  }
  if (meta?.valueType === 'enum' && Array.isArray(meta.enumValues) && meta.enumValues.length > 0) {
    const idx = Math.min(meta.enumValues.length - 1, Math.round(norm * (meta.enumValues.length - 1)));
    return String(meta.enumValues[idx]);
  }
  const physical = normalizedToPhysical(meta, norm);
  return formatNumber(physical, meta).replace(/^\+/, '');
}

/** Parse typed text against ParameterMetadata into normalized [0, 1], or null if invalid. */
export function parseParameterInput(meta, rawText) {
  if (typeof rawText !== 'string') return null;
  const trimmed = rawText.trim();
  if (!trimmed) return null;
  const lower = trimmed.toLowerCase();

  if (meta?.valueType === 'bool') {
    if (['on', 'true', '1', 'yes'].includes(lower)) return 1;
    if (['off', 'false', '0', 'no'].includes(lower)) return 0;
    return null;
  }

  if (meta?.valueType === 'enum' && Array.isArray(meta.enumValues) && meta.enumValues.length > 0) {
    const exact = meta.enumValues.findIndex((item) => String(item).toLowerCase() === lower);
    if (exact >= 0) return meta.enumValues.length > 1 ? exact / (meta.enumValues.length - 1) : 0;
    const prefix = meta.enumValues.filter((item) => String(item).toLowerCase().startsWith(lower));
    if (prefix.length === 1) {
      const idx = meta.enumValues.indexOf(prefix[0]);
      return meta.enumValues.length > 1 ? idx / (meta.enumValues.length - 1) : 0;
    }
    const num = Number(trimmed);
    if (Number.isInteger(num) && num >= 0 && num < meta.enumValues.length) {
      return meta.enumValues.length > 1 ? num / (meta.enumValues.length - 1) : 0;
    }
    return null;
  }

  const unit = (meta?.unit ?? '').trim().toLowerCase();
  let stripped = lower;
  if (unit && stripped.endsWith(unit)) {
    stripped = stripped.slice(0, stripped.length - unit.length).trim();
  }
  stripped = stripped.replace(/[%°]$/, '').trim();
  if (!stripped || !/^[+-]?(\d+(\.\d*)?|\.\d+)$/.test(stripped)) return null;
  const parsed = Number(stripped);
  if (!Number.isFinite(parsed)) return null;

  const min = Number(meta?.minValue ?? 0);
  const max = Number(meta?.maxValue ?? 1);
  let physical = clamp(parsed, min, max);
  if (meta?.valueType === 'int') {
    physical = Math.round(physical);
  } else if (Number.isFinite(meta?.step) && meta.step > 0) {
    physical = clamp(Math.round((physical - min) / meta.step) * meta.step + min, min, max);
  }
  return physicalToNormalized(meta, physical);
}

function formatNumber(physical, meta) {
  if (meta?.valueType === 'int') {
    return String(Math.round(physical));
  }
  const step = Number(meta?.step);
  let decimals = 2;
  if (Number.isFinite(step) && step > 0) {
    decimals = Math.min(3, Math.max(0, Math.ceil(-Math.log10(step))));
  } else if (Math.abs(physical) >= 100) {
    decimals = 0;
  } else if (Math.abs(physical) >= 10) {
    decimals = 1;
  }
  const fixed = Number(physical.toFixed(decimals));
  const sign = fixed > 0 && Number(meta?.minValue ?? 0) < 0 ? '+' : '';
  return `${sign}${fixed.toFixed(decimals)}`;
}

/** Return concise timing/scope badge text from ParameterMetadata. */
export function formatTimingBadge(meta) {
  const timing = meta?.updateTiming ?? 'realtime';
  if (timing === 'noteOn') return 'Note-On';
  if (timing === 'structural') return 'Rebuild';
  if (timing === 'audioRate') return 'Audio-Rate';
  return 'Realtime';
}
