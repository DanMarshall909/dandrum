import {parse,stringify} from 'yaml';
import {emptyPatch} from './presets.mjs';
import {
  DYNAMIC_HOST_SLOT_BASE,
  buildCapabilityManifest,
  deriveParameterMetadata,
  discoverBusesFromGraph,
  legacyHostSlot,
} from './kernel-projection.mjs';

const clone=value=>structuredClone(value);
const readable=id=>id.replace(/[_.-]+/g,' ');
const unsupported=feature=>{throw new Error(`${feature} is unsupported by the native sampler`);};
const selectedResource=value=>typeof value==='string'&&/^selected\/[a-f0-9]{64}\.wav$/.test(value);
const finite=(value,name)=>{if(!Number.isFinite(value))throw new Error(`Invalid ${name}`);return value;};
export function compiledNativeZoneId(rule){
  return rule.nativeMapId&&rule.nativeZoneId
    &&rule.id===`${rule.nativeMapId}.${rule.nativeZoneId}`?rule.nativeZoneId:rule.id;
}
export function absoluteSamplePath(path,sourcePath){
  if(typeof path!=='string'||!path||path.includes('://'))throw new Error('Native samples require an absolute file URI');
  if(path.startsWith('/'))return path;
  if(!sourcePath?.startsWith('/'))throw new Error('Native sample source provenance is unavailable');
  const parts=sourcePath.slice(0,sourcePath.lastIndexOf('/')).split('/');
  for(const part of path.split('/')){if(part==='..')parts.pop();else if(part!=='.'&&part)parts.push(part);}
  return parts.join('/');
}

function relativeSamplePath(uri,sourcePath){
  const root=sourcePath?.slice(0,sourcePath.lastIndexOf('/'));
  if(!root?.startsWith('/')||!uri.startsWith(root+'/'))throw new Error('Native sample is outside the instrument authoring root; choose a staged sample');
  const relative=uri.slice(root.length+1);
  if(!relative||relative.split('/').some(part=>!part||part==='.'||part==='..')||relative.includes('\\'))throw new Error('Native sample path must be canonical beneath the authoring root');
  return relative;
}

function projectModulesFromGraph(graph){
  const raw=(graph?.modules??[]).filter(module=>!['midi_input','audio_output'].includes(module.type));
  if(!raw.length||raw.every(module=>['audio_mixer','control_mixer'].includes(module.type))){
    return [{id:'sample',canonicalId:'poly.main.sample',type:'Sample player',params:{mode:'once'},paramIds:{}}];
  }
  const defs=new Map((graph?.module_definitions??[]).map(def=>[def.type,def]));
  const projected=[],usedIds=new Set();
  const allocId=preferred=>{let id=preferred;if(!usedIds.has(id)){usedIds.add(id);return id;}let i=2;while(usedIds.has(`${preferred}_${i}`))i+=1;id=`${preferred}_${i}`;usedIds.add(id);return id;};
  for(const module of raw){
    if(module.type==='sample_map_player'||module.type==='sample_player'){
      projected.push({id:allocId('sample'),canonicalId:'poly.main.sample',nativeId:module.id,nativeType:module.type,type:'Sample player',params:{mode:'once'},paramIds:{}});
    }else if(module.type==='poly'){
      const def=defs.get(module.static?.definition);
      const inner=(def?.modules??[]).filter(item=>!['midi_input','audio_output'].includes(item.type));
      if(inner.length){
        for(const item of inner){
          const isSampler=item.type==='sample_player'||item.type==='sample_map_player';
          projected.push({id:allocId(isSampler?'sample':`${module.id}.${item.id}`),canonicalId:`poly.${module.id}.${item.id}`,nativeId:item.id,nativeType:item.type,type:isSampler?'Sample player':item.type,params:clone(item.static??{}),paramIds:{}});
        }
      }else{
        projected.push({id:allocId(module.id),canonicalId:`poly.${module.id}`,nativeId:module.id,nativeType:module.type,type:module.type,params:clone(module.static??{}),paramIds:{}});
      }
    }else{
      projected.push({id:allocId(module.id),canonicalId:`root.${module.id}`,nativeId:module.id,nativeType:module.type,type:module.type,params:clone(module.static??{}),paramIds:{}});
    }
  }
  return projected;
}

/** Project prepared frame bounds rather than inventing duration or sample metadata. */
export function patchFromSession(session){
  const {document,sourcePath}=session,graph=parse(session.yaml);
  if(!document||!Number.isInteger(document.generation)||!graph)throw new Error('Native sampler session is unavailable');
  const patch=emptyPatch();patch.macros=[];patch.id=document.instrumentId;patch.name=graph.metadata?.name??document.instrumentId;
  if(graph.metadata?.trigger&&typeof graph.metadata.trigger==='object')patch.triggerMetadata=clone(graph.metadata.trigger);
  patch.nodes[0].name=patch.name;
  patch.modules=projectModulesFromGraph(graph);
  patch.polyRegions=(graph.modules??[]).filter(module=>module.type==='poly').map(module=>({id:module.id,static:clone(module.static??{})}));
  const player=graph.modules?.find(module=>module.type==='sample_map_player');
  patch.voicePolicy.limit=player?.static?.max_voices??16;patch.voicePolicy.steal=player?.static?.voice_steal??'oldest';
  const usedSlots=new Set();
  for(const param of document.parameters??[]){
    const alias=graph.preset_surface?.parameters?.find(item=>item.name===param.id);
    const slot=param.hostSlot??alias?.host_slot??legacyHostSlot(param.id);
    if(Number.isInteger(slot)&&slot>0)usedSlots.add(slot);
  }
  let dynamicSlot=DYNAMIC_HOST_SLOT_BASE;
  const allocateSlot=explicit=>{
    if(Number.isInteger(explicit)&&explicit>0){usedSlots.add(explicit);return explicit;}
    while(usedSlots.has(dynamicSlot))dynamicSlot+=1;
    const assigned=dynamicSlot;usedSlots.add(assigned);dynamicSlot+=1;return assigned;
  };
  for(const param of document.parameters??[]){
    const alias=graph.preset_surface?.parameters?.find(item=>item.name===param.id);
    const port=alias?graph.ports?.find(item=>item.name===alias.maps_to):null;
    const meta=deriveParameterMetadata(param,port,alias,allocateSlot);
    patch.params[param.id]={...meta,value:param.normalisedValue,default:param.normalisedDefaultValue,min:0,max:1,physicalMin:param.minValue,physicalMax:param.maxValue,nativeScope:param.scope,nativeControlGroup:param.controlGroup};
    const label={pitch_ratio:'Tune',start_offset:'Start',level:'Gain',pan:'Pan'}[param.id.split('.').at(-1)];
    if(label&&param.scope==='instrument'&&!patch.modules[0].paramIds[label])patch.modules[0].paramIds[label]=param.id;
  }
  patch.buses=discoverBusesFromGraph(graph,document.buses);
  patch.capabilities=buildCapabilityManifest({patch,graph,session});
  for(const source of document.sources??[]){
    const declared=graph.assets?.sample_sources?.find(item=>item.id===source.id);
    if(!declared)throw new Error(`Native source ${source.id} has no file provenance`);
    const frameCount=Number(source.frameCount),duration=frameCount/source.sampleRateHz;
    if(!Number.isSafeInteger(frameCount)||frameCount<1||!Number.isFinite(duration)||duration<=0)throw new Error('Invalid native source geometry');
    const reference=declared.path??declared.resource?.uri;
    const uri=selectedResource(reference)?reference:absoluteSamplePath(reference,sourcePath);
    patch.assets.push({id:source.id,name:uri.split('/').at(-1),uri,state:'loaded',cached:true,duration,sampleRate:source.sampleRateHz,bits:0,channels:source.channelCount,frameCount});
    for(const region of source.regions??[]){
      const nativeMode=region.playbackMode??(region.loop?'looped':'one_shot');
      const playback={one_shot:'once',gated:'gated',looped:'loop'}[nativeMode];
      if(!playback)unsupported(`Playback mode ${nativeMode}`);
      patch.regions.push({id:`${source.id}.${region.id}`,nativeId:region.id,assetId:source.id,name:readable(region.id),kind:'sample',start:Number(region.startFrame)/frameCount,end:Number(region.endFrame)/frameCount,root:region.rootNote,reverse:region.reverse??false,gain:region.gainDb??0,pan:region.pan??0,fades:{in:(region.fadeInMs??0)/(duration*1000),out:(region.fadeOutMs??0)/(duration*1000)},playback,loop:region.loop?{mode:region.loop.mode,start:Number(region.loop.startFrame)/frameCount,end:Number(region.loop.endFrame)/frameCount,crossfade:(region.loop.crossfadeMs??0)/(duration*1000)}:null});
    }
  }
  for(const map of document.maps??[]){
    patch.nodes.push({id:map.id,name:readable(map.id),kind:'group',parent:'root',output:'inherit',sends:{}});
    const grouped=new Map();
    for(const zone of map.zones??[]){
      const source=document.sources[zone.sourceIndex],region=source?.regions[zone.regionIndex];if(!region)throw new Error('Invalid native zone source');
      const regionId=`${source.id}.${region.id}`,target=`${map.id}.sound.${zone.controlGroup??zone.keyLow}`;
      if(!patch.nodes.some(node=>node.id===target))patch.nodes.push({id:target,name:readable(zone.id),kind:'sound',parent:map.id,note:zone.keyLow,output:'inherit',sends:{},nativeControlGroup:zone.controlGroup});
      const key=zone.roundRobinGroup
        ? (zone.roundRobinGroup.startsWith(`${map.id}.`)?zone.roundRobinGroup:`${map.id}.${zone.roundRobinGroup}`)
        : null;
      if(key){
        const first=grouped.get(key);
        if(first&&['keyLow','keyHigh','velocityLow','velocityHigh','controlGroup'].some(field=>first[field]!==zone[field]))unsupported('Round robin candidates with different mapping bounds');
        if(!grouped.has(key)){
          grouped.set(key,zone);
          patch.selectors[key]={policy:map.selectionMode==='random_weighted'?'weighted':'rr',reset:'per-note',candidates:[]};
        }
        const selector=patch.selectors[key];
        const duplicate=selector.candidates.some(candidate=>candidate.id===regionId);
        selector.candidates.push({id:duplicate?`${map.id}.${zone.id}`:regionId,...(duplicate?{nativeSource:regionId}:{}),name:readable(zone.id),nativeZoneId:zone.id,weight:zone.weight??1,muted:false,solo:false,gain:zone.gainDb??0,pan:zone.pan??0,tune:zone.pitchSemitones??0,nativeChokeGroup:zone.chokeGroup});
      }
      if(key&&grouped.get(key)!==zone)continue;
      const root=patch.regions.find(item=>item.id===regionId)?.root??zone.keyLow;
      patch.rules.push({id:`${map.id}.${zone.id}`,nativeMapId:map.id,nativeZoneId:zone.id,group:map.id,target,name:readable(zone.id),source:key??regionId,noteLo:zone.keyLow,noteHi:zone.keyHigh,velLo:zone.velocityLow,velHi:zone.velocityHigh,root,nativeInitialRoot:root,nativeControlGroup:zone.controlGroup,nativeChokeGroup:zone.chokeGroup,nativeGain:zone.gainDb,nativePan:zone.pan,nativeTune:zone.pitchSemitones});
    }
  }
  return patch;
}

function validateCapabilities(patch,declaredBuses,declaredModuleIds=new Set(['sample'])){
  if(patch.modules.some(module=>module.bypassed||(module.type!=='Sample player'&&!declaredModuleIds.has(module.id))))unsupported('Voice modules and bypass');
  if(patch.modules.some(module=>module.type==='Sample player'&&module.params.mode&&module.params.mode!=='once'))unsupported('Voice playback modes');
  if(patch.modulators.length||patch.routes.length||patch.macros.some(macro=>macro.bindings?.length||macro.value))unsupported('Modulation and macros');
  if(patch.chains.some(chain=>chain.modules.length||chain.muted||chain.level)||patch.buses.some(bus=>!declaredBuses.has(bus.id)||bus.muted||bus.level))unsupported('FX and additional output buses');
  if(patch.nodes.some(node=>(node.output&& !['inherit','main'].includes(node.output))||Object.values(node.sends??{}).some(Boolean)))unsupported('Output routing and sends');
  if(patch.history.some(op=>op.on&&(op.name==='Normalize'||op.config?.snap)))unsupported('Normalization and zero crossing analysis');
  if(patch.midiLearn)unsupported('MIDI learn');
  const policy=patch.voicePolicy;
  if(policy.mode!=='poly'||policy.glide||policy.exclusiveGroup||policy.sameNote!=='retrigger')unsupported('Mono, legato, glide and same note policies');
  if(!Number.isInteger(policy.limit)||policy.limit<1||policy.limit>128||!['oldest','quietest','reject_new'].includes(policy.steal))unsupported('Voice allocation policy');
}

function samplerBindings(graph,session){
  const kinds=new Set(['pitch_ratio','start_offset','level','pan','variation']);
  const inputs=graph.ports.filter(port=>port.direction==='input');
  const bindings=(graph.preset_surface?.parameters??[]).map(alias=>{
    const port=inputs.find(port=>port.name===alias.maps_to),parameter=session.document.parameters.find(parameter=>parameter.id===alias.name),kind=alias.name.split('.').at(-1);
    if(!port||port.signal!=='control'||port.channels!==1||!parameter||!kinds.has(kind)
      ||!['instrument','sampleGroup'].includes(parameter.scope)
      ||(parameter.scope==='sampleGroup'&&(!Number.isInteger(parameter.controlGroup)||parameter.controlGroup<1||parameter.controlGroup>8)))unsupported('Empty sampler control bindings');
    return {port,target:(parameter.scope==='sampleGroup'?`group_${parameter.controlGroup}_`:'')+kind};
  });
  if(bindings.length!==inputs.length||new Set(bindings.map(binding=>binding.port)).size!==inputs.length)unsupported('Empty sampler control surface');
  const outputs=graph.ports.filter(port=>port.direction==='output');
  if(outputs.length!==1||outputs[0].signal!=='audio'||outputs[0].channels!==2)unsupported('Empty sampler output surface');
  return {bindings,output:outputs[0]};
}
function restoreSamplerGraph(graph,session){
  if(graph.assets||graph.connections?.length||graph.modules?.some(module=>!['audio_mixer','control_mixer'].includes(module.type)))unsupported('Empty sampler graph');
  const {bindings,output}=samplerBindings(graph,session);
  for(const {port,target} of bindings)port.maps_to=`player.${target}`;
  output.maps_from='player.audio';
  graph.modules=[{id:'midi',type:'midi_input'},{id:'player',type:'sample_map_player',static:{sample_map:'trigger',channels:2,max_voices:16,voice_steal:'oldest',choke_mode:'cut'}}];
  graph.connections=[{from:'midi.events',to:'player.note'}];
}
function retainSilentSurface(graph,session,patch){
  if(patch.voicePolicy.limit!==16||patch.voicePolicy.steal!=='oldest')unsupported('Voice policy without a mapped sampler');
  const {bindings,output}=samplerBindings(graph,session),player=graph.modules.find(module=>module.type==='sample_map_player');
  if(bindings.some(({port,target})=>port.maps_to!==`${player.id}.${target}`))unsupported('Empty sampler control bindings');
  graph.modules=[{id:'empty_audio',type:'audio_mixer',static:{channels:2}}];
  bindings.forEach(({port},index)=>{const id=`empty_control_${index}`;port.maps_to=`${id}.inputs`;graph.modules.push({id,type:'control_mixer',static:{channels:1}});});
  output.maps_from='empty_audio.mix';graph.connections=[];delete graph.assets;
}

/** A validated sampler graph is compiled before any native transaction is admitted. */
export function compileNativePatch(patch,session,{retainPublicSurface=false}={}){
  const graph=clone(parse(session.yaml));
  const declaredBuses=new Set(discoverBusesFromGraph(graph,session.document?.buses).map(bus=>bus.id));
  const declaredModuleIds=new Set(projectModulesFromGraph(graph).map(module=>module.id));
  validateCapabilities(patch,declaredBuses,declaredModuleIds);
  if(!graph.modules?.some(module=>module.type==='sample_map_player')){
    if(!retainPublicSurface)throw new Error('Native sampler graph has no sample map player');
    restoreSamplerGraph(graph,session);
  }
  const publicIds=new Set((graph.preset_surface?.parameters??[]).map(parameter=>parameter.name));
  if(Object.keys(patch.params).some(id=>!publicIds.has(id)))unsupported('Controls absent from the native parameter surface');
  const metadata=clone(graph.metadata??{});
  metadata.name=patch.name;
  if(patch.triggerMetadata&&typeof patch.triggerMetadata==='object')metadata.trigger=clone(patch.triggerMetadata);
  else delete metadata.trigger;
  graph.metadata=metadata;
  const sourceIds=new Map(),regionRefs=new Map(),compiledRegions=new Map();
  const sources=patch.assets.map(asset=>{
    if(asset.state!=='loaded'||(!asset.uri.startsWith('/')&&!selectedResource(asset.uri))||asset.render)throw new Error('Native sampler requires real decoded sample assets');
    const id=asset.id.replace(/[^a-zA-Z0-9_-]/g,'_');if([...sourceIds.values()].includes(id))throw new Error('Duplicate native source ID');sourceIds.set(asset.id,id);
    const frames=asset.frameCount??Math.round(asset.duration*asset.sampleRate);
    if(!Number.isSafeInteger(frames)||frames<1)throw new Error('Invalid native sample frame count');
    const regions=patch.regions.filter(region=>region.assetId===asset.id).map(region=>{
      const regionId=region.nativeId??region.id.replace(/[^a-zA-Z0-9_-]/g,'_');regionRefs.set(region.id,`${id}.${regionId}`);
      const frame=value=>Math.round(finite(value,'region frame')*frames),milliseconds=value=>finite(value,'fade duration')*asset.duration*1000;
      const result={id:regionId,start_frame:frame(region.start),end_frame:frame(region.end),reverse:!!region.reverse,fade_in_ms:milliseconds(region.fades?.in??0),fade_out_ms:milliseconds(region.fades?.out??0)};
      if(result.start_frame<0||result.end_frame>frames||result.end_frame<=result.start_frame)throw new Error('Invalid native sample region');
      const playbackMode={once:'one_shot',gated:'gated',loop:'looped'}[region.playback??'once'];
      if(!playbackMode)unsupported('Region playback mode');
      result.playback_mode=playbackMode;
      if(region.root!=null)result.root_note=region.root;if(region.gain)result.gain_db=region.gain;if(region.pan)result.pan=region.pan;
      if(region.tune||region.choke)unsupported('Per-region tuning and choke; use candidate controls');
      if(region.loop){
        if(playbackMode!=='looped'||(region.loop.mode??'forward')!=='forward')unsupported('Ping pong, sustain and inactive loops');
        result.loop={mode:'forward',start_frame:frame(region.loop.start),end_frame:frame(region.loop.end),crossfade_ms:milliseconds(region.loop.crossfade??0)};
        const loopFrames=result.loop.end_frame-result.loop.start_frame;
        if(result.loop.start_frame<result.start_frame||result.loop.end_frame>result.end_frame||loopFrames<=0
          ||result.loop.crossfade_ms<0||result.loop.crossfade_ms*asset.sampleRate/1000>loopFrames/2)throw new Error('Invalid native loop window or crossfade');
      }
      else if(playbackMode==='looped')throw new Error('Loop playback requires loop points');
      compiledRegions.set(`${id}.${regionId}`,result);
      return result;
    });
    // An unassigned library file still needs a prepared region for real waveform decoding.
    if(!regions.length)regions.push({id:'whole',start_frame:0,end_frame:frames});
    return {id,path:selectedResource(asset.uri)?asset.uri:relativeSamplePath(asset.uri,session.sourcePath),regions};
  });
  const modes=new Set(),zones=[];
  function expand(source,path=[],controls={}){
    if(path.includes(source))throw new Error('Native selector cycle');
    const selector=patch.selectors[source];
    if(!selector){const ref=regionRefs.get(source)??regionRefs.get(patch.regions.find(region=>region.assetId===source)?.id);if(!ref)throw new Error(`Native mapping source unavailable: ${source}`);return [{region:ref,...controls}];}
    if(path.length)unsupported('Nested selector policies');
    const active=selector.candidates.filter(candidate=>!candidate.muted&&(!selector.candidates.some(c=>c.solo)||candidate.solo));
    if(['stack','velocity'].includes(selector.policy)&&active.length>1)unsupported('Stack and velocity crossfade selectors');
    if(!['stack','rr','weighted','random'].includes(selector.policy))unsupported('Selector policy');
    if(selector.policy!=='stack')modes.add(['weighted','random'].includes(selector.policy)?'random_weighted':'round_robin');
    return active.flatMap(candidate=>{
      if(candidate.output&&!['inherit','main'].includes(candidate.output))unsupported('Candidate output routing');
      if(candidate.velLo!=null||candidate.velHi!=null)unsupported('Per candidate velocity windows');
      return expand(candidate.nativeSource??candidate.id,[...path,source],{...controls,round_robin_group:source,nativeZoneId:candidate.nativeZoneId,weight:selector.policy==='random'?1:candidate.weight??1,gain_db:candidate.gain??0,pan:candidate.pan??0,pitch_semitones:candidate.tune??0,choke_group:candidate.nativeChokeGroup});
    });
  }
  for(const rule of patch.rules){
    if(!rule.source)continue;
    const target=patch.nodes.find(node=>node.id===rule.target);
    for(const [index,candidate] of expand(rule.source).entries()){
      // Original drum maps may intentionally omit root_note (fixed-pitch hits).
      // Explicit mapping root edits get their own region, preserving shared sources.
      const rootChanged=rule.root!=null&&(rule.nativeInitialRoot==null||rule.root!==rule.nativeInitialRoot);
      if(rootChanged){
        if(!Number.isInteger(rule.root)||rule.root<0||rule.root>127)throw new Error('Invalid native mapping root');
        const original=compiledRegions.get(candidate.region);
        if(original.root_note!==rule.root){
          const source=sources.find(source=>candidate.region.startsWith(source.id+'.'));
          const id=original.id+'__root_'+rule.root;
          if(!source.regions.some(region=>region.id===id))source.regions.push({...clone(original),id,root_note:rule.root});
          candidate.region=`${source.id}.${id}`;
        }
      }
      const nativeZoneId=compiledNativeZoneId(rule);
      const {nativeZoneId:origin,...properties}=candidate;
      const ownsOrigin=!!rule.nativeMapId&&!!rule.nativeZoneId&&rule.id===`${rule.nativeMapId}.${rule.nativeZoneId}`;
      const zone={id:ownsOrigin&&origin!=null?origin:(index?`${nativeZoneId}_${index}`:nativeZoneId),region:candidate.region,key_range:[rule.noteLo,rule.noteHi],velocity_range:[rule.velLo,rule.velHi]};
      Object.assign(zone,{gain_db:rule.nativeGain,pan:rule.nativePan,pitch_semitones:rule.nativeTune,choke_group:rule.nativeChokeGroup,control_group:target?.nativeControlGroup??rule.nativeControlGroup},properties);
      for(const key of Object.keys(zone))if(zone[key]==null||zone[key]==='')delete zone[key];
      zones.push(zone);
    }
  }
  if(modes.size>1)unsupported('Mixed random and round robin maps');
  if(!zones.length){
    if(retainPublicSurface){
      if(sources.length)unsupported('Unmapping all rules while retaining sample assets');
      retainSilentSurface(graph,session,patch);return stringify(graph);
    }
    // An unconnected summing input is exact zero audio in the real graph engine.
    graph.modules=[{id:'silence',type:'audio_mixer',static:{channels:2}}];graph.connections=[];
    graph.ports=[{name:'master',direction:'output',signal:'audio',channels:2,maps_from:'silence.mix'}];
    delete graph.preset_surface;delete graph.assets;
    if(sources.length)graph.assets={sample_sources:sources};
    return stringify(graph);
  }
  for(let i=0;i<zones.length;i++)for(let j=i+1;j<zones.length;j++){
    const a=zones[i],b=zones[j],overlap=a.key_range[0]<=b.key_range[1]&&b.key_range[0]<=a.key_range[1]&&a.velocity_range[0]<=b.velocity_range[1]&&b.velocity_range[0]<=a.velocity_range[1];
    if(overlap&&(!a.round_robin_group||a.round_robin_group!==b.round_robin_group))unsupported('Overlapping stacked sample rules');
  }
  const oldMap=graph.assets?.sample_maps?.[0],mapId=oldMap?.id??'trigger';
  graph.assets={sample_sources:sources,sample_maps:[{id:mapId,selection_seed:oldMap?.selection_seed??2026,selection_mode:[...modes][0]??'first_match',zones}]};
  for(const module of graph.modules)if(module.type==='sample_map_player')module.static={...module.static,sample_map:mapId,max_voices:patch.voicePolicy.limit,voice_steal:patch.voicePolicy.steal};
  for(const parameter of graph.preset_surface?.parameters??[]){
    const value=patch.params[parameter.name]?.value,port=graph.ports?.find(item=>item.name===parameter.maps_to);
    if(value!=null&&port){finite(value,'parameter');if(value<0||value>1)throw new Error('Invalid normalized native parameter');port.default=port.min+value*(port.max-port.min);}
  }
  return stringify(graph);
}
