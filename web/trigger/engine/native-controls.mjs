import {descriptorFromParameterMetadata} from '../shell/parameter-descriptor.mjs';

const TIMING_CUES={live:'Live',next_event:'Next note',preparation:'On prepare'};

/** Bind only controls actually published by the native instrument. */
export function nativeControls(presenter,model){
  const patch=presenter.props.store.getSnapshot().patch,rule=patch.rules.find(rule=>rule.id===presenter.state.zoneSel);
  const groups=new Map();
  const knob=parameter=>{
    const descriptor=descriptorFromParameterMetadata(parameter,{normalized:true});
    const updateTiming=descriptor.updateTiming;
    const label=parameter.name&&parameter.name!==parameter.id
      ?parameter.name
      :parameter.id.split('.').at(-1).replace(/_/g,' ');
    return {
      label,
      key:parameter.id,
      v:parameter.value,
      default:parameter.default,
      t:descriptor.format(parameter.value),
      mods:[],
      bi:descriptor.bipolar,
      descriptor,
      updateTiming,
      timingCue:TIMING_CUES[updateTiming]??'Live',
      eligibility:descriptor.eligibility,
      parse:text=>{const result=descriptor.parseEdit(text);return result.valid?result.position:null;},
      set:value=>presenter.changeParameter(parameter.id,value),
    };
  };
  for(const parameter of Object.values(patch.params)){
    const label=parameter.groupLabel??(parameter.id.includes('.')?parameter.id.split('.').slice(0,-1).join(' · '):(parameter.editScope??'Instrument'));
    if(!groups.has(label))groups.set(label,[]);
    groups.get(label).push(knob(parameter));
  }
  model.voiceSecs=Array.from(groups,([title,knobs])=>({id:title,title,sub:'Native sampler controls',ann:'Exposed native parameters',hasSeg:false,knobs}));
  // Region controls prepare real asset geometry; remaining controls use native metadata scopes.
  const nativeRuleGroup=rule?.nativeControlGroup;
  const selected=Object.values(patch.params).filter(parameter=>{
    const isGroupScope=parameter.editScope?parameter.editScope==='group':parameter.nativeScope==='sampleGroup';
    return !isGroupScope||(parameter.nativeControlGroup??parameter.controlGroup)===nativeRuleGroup;
  });
  model.sampleKnobGroups=[model.sampleKnobGroups[0],{title:'Native controls',ann:'Exposed native parameters',knobs:selected.map(knob)}];
}
