import React from 'react';
import { registerPanel, resolvePanel, setDefaultPanel } from '../registry/ComponentRegistry.mjs';
import { MetadataAutoPanel } from '../registry/MetadataAutoPanel.jsx';
import { TriggerProvider } from '../state/TriggerContext.jsx';
import { usePatch } from '../state/hooks.mjs';
import { FaultLogDrawer } from './FaultLogDrawer.jsx';
import { HeaderBar } from './HeaderBar.jsx';
import { Playbar } from './Playbar.jsx';
import { SimpleSamplerPanel } from './SimpleSamplerPanel.jsx';

setDefaultPanel(MetadataAutoPanel);
registerPanel('simple_sampler', SimpleSamplerPanel);

function Shell({ overrideModuleType }) {
  const { document } = usePatch();
  const moduleType = overrideModuleType ?? document?.moduleType ?? 'simple_sampler';
  const ActivePanel = resolvePanel(moduleType);

  return (
    <div className="dd-app-shell">
      <HeaderBar />
      <main className="dd-main">{ActivePanel ? <ActivePanel moduleType={moduleType} /> : null}</main>
      <Playbar />
      <FaultLogDrawer />
    </div>
  );
}

export function TriggerApp({ client, overrideModuleType }) {
  return (
    <TriggerProvider client={client}>
      <Shell overrideModuleType={overrideModuleType} />
    </TriggerProvider>
  );
}
