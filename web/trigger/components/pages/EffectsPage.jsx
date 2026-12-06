import React from 'react';
import {ProcessorStack} from '../ProcessorStack.jsx';
import * as DD from '../design-system/index.jsx';
export function EffectsPage({model}) {
  const inserts=model.insertLayers?.length??0,fxs=model.fxLayers?.length??0;
  return <>{model.isFx && <>
        {model.ann && <><span style={{"font": "500 11px/16px var(--font-value)","color": "var(--dd-warn)","background": "var(--dd-warn-wash)","border": "1px dashed var(--dd-warn)","borderRadius": "2px","padding": "0 5px","alignSelf": "flex-start"}}>Processors are ordinary DSP Modules inserted by Connection; no “sampler effect” type</span></>}
        {model.fxDisabled&&model.fxDisabledReason&&<div role="note" data-capability-note="fx" style={{"padding":"6px 12px","font":"500 12px/1.35 var(--font-ui)","color":"var(--dd-paper-3)","background":"var(--dd-ink-2)","border":"1px solid var(--dd-line-1)","borderRadius":"6px"}}>{model.fxDisabledReason}</div>}
        <ProcessorStack model={model} layers={model.insertLayers} title="Group inserts" subtitle="Processed left to right before the output bus" outputs={model.outputs} countLabel={`${inserts} ${inserts===1?'group':'groups'}`}></ProcessorStack>
        <ProcessorStack model={model} layers={model.fxLayers} title="FX busses" subtitle="Fed by sends on the Routing page" outputs={model.outputs} countLabel={`${fxs} ${fxs===1?'bus':'busses'}`}></ProcessorStack>
      </>}</>; }
