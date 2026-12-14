import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import { checkWorkspace } from '../../scripts/check-components.mjs';

test('check-components passes on web/trigger-v2 and catches every injected guardrail violation', () => {
  const repoPackageRoot = path.resolve(import.meta.dirname, '../..');
  assert.deepEqual(checkWorkspace(repoPackageRoot), []);

  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'trigger-v2-guard-'));
  try {
    fs.mkdirSync(path.join(tmp, 'src/components'), { recursive: true });
    fs.writeFileSync(
      path.join(tmp, 'src/components/Bad.jsx'),
      [
        "import { x } from '../engine/preview-client.mjs';",
        'const a = "_ds_bundle.js";',
        'const b = "Felt Kit";',
        ...Array.from({ length: 205 }, (_, i) => `const l${i} = ${i};`),
      ].join('\n'),
    );
    const violations = checkWorkspace(tmp);
    assert.equal(violations.some((v) => v.includes('forbidden bundle reference')), true);
    assert.equal(violations.some((v) => v.includes('forbidden hard-coded fixture name')), true);
    assert.equal(violations.some((v) => v.includes('exceeds 200-line component ceiling')), true);
    assert.equal(violations.some((v) => v.includes('forbidden direct engine/ import')), true);
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
});
