// Components receive values and callbacks; they never reach the host. Trigger's pages keep the
// same rule (`web/trigger/scripts/check-components.mjs`).
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import test from 'node:test';

const IMPORT = /\bfrom\s*['"]([^'"]+)['"]|\bimport\s*\(?\s*['"]([^'"]+)['"]/g;
const HOST_GLOBAL = /__JUCE__|__DANDRUM__/g;
/** What a component may not do: import the engine side, or reach for the host itself. */
export function forbiddenImports(source) {
  const imports = [...source.matchAll(IMPORT)].map((found) => found[1] ?? found[2])
    .filter((path) => /(^|\/)engine\//.test(path) || /native-transport|note-audition/.test(path));
  return [...imports, ...new Set(source.match(HOST_GLOBAL) ?? [])];
}

test('the check names an import of the engine side', () => {
  assert.deepEqual(forbiddenImports("import { selectEngine } from '../engine/select.mjs';"), ['../engine/select.mjs']);
  assert.deepEqual(forbiddenImports("const x = await import('../../trigger/engine/native-transport.mjs');"),
    ['../../trigger/engine/native-transport.mjs']);
  assert.deepEqual(forbiddenImports("import '../engine/select.mjs';"), ['../engine/select.mjs']);
  assert.deepEqual(forbiddenImports("import {x} from'../engine/contract.mjs';"), ['../engine/contract.mjs']);
  assert.deepEqual(forbiddenImports('const backend = window.__JUCE__.backend;'), ['__JUCE__']);
  assert.deepEqual(forbiddenImports("import { padRows } from '../pads.mjs';\nimport React from 'react';\nimport './pads.css';"), []);
});

test('no component imports the engine side', () => {
  const folder = new URL('../src/components/', import.meta.url);
  const files = readdirSync(folder, { recursive: true }).filter((name) => /\.(tsx|ts|mjs|jsx)$/.test(name));
  assert.ok(files.length > 0, 'there should be components to check');
  for (const name of files)
    assert.deepEqual(forbiddenImports(readFileSync(new URL(name, folder), 'utf8')), [],
      `src/components/${name} imports the engine side; pass it values and callbacks`);
});
