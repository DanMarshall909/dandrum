import assert from 'node:assert/strict';
import test from 'node:test';
import {
  registerPanel,
  registeredModuleTypes,
  resolvePanel,
  setDefaultPanel,
} from '../../src/registry/ComponentRegistry.mjs';

test('ComponentRegistry resolves specialized module panels and falls back to default panel for unknown types', () => {
  const AutoFallback = () => 'auto';
  const SamplerPanel = () => 'sampler';

  setDefaultPanel(AutoFallback);
  registerPanel('simple_sampler', SamplerPanel);

  assert.equal(resolvePanel('simple_sampler'), SamplerPanel);
  assert.equal(resolvePanel('unknown_module_xyz'), AutoFallback);
  assert.equal(registeredModuleTypes().includes('simple_sampler'), true);
});
