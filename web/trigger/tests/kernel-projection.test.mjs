import test from 'node:test';
import assert from 'node:assert/strict';
import {parse} from 'yaml';
import {session,yaml as advancedDrumKitYaml,backend} from './native-fixture.mjs';
import {patchFromSession,compileNativePatch} from '../engine/native-document.mjs';
import {NativeEngine} from '../engine/native-engine.mjs';
import {MockEngine} from '../engine/mock-engine.mjs';
import {
  DYNAMIC_HOST_SLOT_BASE,
  LEGACY_ADVANCED_DRUMS_SLOTS,
  applyCompatiblePresetValues,
  buildCapabilityManifest,
  exportCompatiblePreset,
  legacyHostSlot,
  migrateLegacyMockPatch,
} from '../engine/kernel-projection.mjs';

test('canonical scoped identities and template provenance stay stable across display-name renames',()=>{
  const engine=new MockEngine({preparationMs:0,preset:'felt-kit'});
  const initial=engine.getPatch();
  const ampMod=initial.modulators.find(m=>m.id==='Amp envelope');
  const ampRoute=initial.routes.find(r=>r.source==='Amp envelope'&&r.destination==='Amp gain');
  const startParam=initial.params.Start;
  assert.equal(ampMod.canonicalId,'poly.main.amp_envelope');
  assert.equal(ampMod.provenance?.templateRole,'voice_amplitude');
  assert.equal(ampRoute.canonicalId,'poly.main.route.voice_amplitude');
  assert.equal(ampRoute.destinationCanonicalId,'poly.main.amp.gain');
  const velRoute=initial.routes.find(r=>r.source==='Velocity'&&r.destination==='Amp gain');
  assert.equal(velRoute.provenance?.templateRole,'layer_velocity_gain');
  assert.equal(startParam.updateTiming,'next_event');
  assert.ok(Number.isInteger(startParam.hostSlot)&&startParam.hostSlot>=DYNAMIC_HOST_SLOT_BASE);

  const renamed=structuredClone(initial);
  renamed.modulators.find(m=>m.id==='Amp envelope').name='Primary Volume Env';
  renamed.buses.find(b=>b.id==='main').name='Studio Out';
  renamed.params.Start.name='Sample Offset';
  const remigrated=migrateLegacyMockPatch(renamed);
  assert.equal(remigrated.modulators.find(m=>m.id==='Amp envelope').canonicalId,'poly.main.amp_envelope');
  assert.equal(remigrated.buses.find(b=>b.id==='main').canonicalId,'bus.main');
  assert.equal(remigrated.params.Start.hostSlot,startParam.hostSlot);
  assert.equal(remigrated.params.Start.canonicalId,startParam.canonicalId);
  engine.close();
});

test('legacy mock identifiers migrate deterministically without altering stored values',()=>{
  const legacy={
    id:'legacy-kit',name:'Legacy Kit',
    nodes:[{id:'root',name:'Legacy Kit',kind:'instrument',parent:null}],
    assets:[],regions:[],rules:[],selectors:{},
    modules:[{id:'sample',type:'Sample player',params:{mode:'once',start:.25}},{id:'amp',type:'Amplifier',params:{level:.8}}],
    params:{Start:{id:'Start',name:'Start',value:.25,default:.012,min:0,max:1,unit:'normalised'}},
    modulators:[{id:'Amp envelope',name:'Amp envelope',kind:'envelope',slot:null,shape:'adsr',config:{attack:.1},locked:true}],
    routes:[{id:'amp-route',source:'Amp envelope',destination:'Amp gain',amount:.9,polarity:'Uni',curve:'Exp',on:true,locked:true}],
    macros:[],
    buses:[{id:'main',name:'Main',channels:[1,2]},{id:'rev',name:'Reverb',channels:[1,2]},{id:'dly',name:'Delay',channels:[1,2]}],
    chains:[],history:[],midiLearn:null,
    voicePolicy:{mode:'poly',limit:16,steal:'oldest',sameNote:'retrigger',glide:0},
  };
  const migrated=migrateLegacyMockPatch(legacy);
  assert.equal(migrated.params.Start.value,.25);
  assert.equal(migrated.params.Start.updateTiming,'next_event');
  assert.equal(migrated.routes[0].amount,.9);
  assert.equal(migrated.routes[0].destinationCanonicalId,'poly.main.amp.gain');
  assert.equal(migrated.buses.find(b=>b.id==='rev').canonicalId,'bus.rev');
  assert.equal(migrated.buses.find(b=>b.id==='dly').canonicalId,'bus.dly');
  assert.equal(migrated.modules.find(m=>m.id==='sample').canonicalId,'poly.main.sample');
  assert.equal(migrated.modules.find(m=>m.id==='amp').canonicalId,'poly.main.amp');
});

test('established advanced-drums native session projects 23 legacy slots, buses, and CapabilityManifest',async t=>{
  const engine=new NativeEngine({backend:backend(session()),pollMs:0,heartbeatMs:0});
  t.after(()=>engine.close());
  await engine.initialize();
  const patch=engine.getPatch();
  const manifest=engine.getCapabilities();

  assert.equal(Object.keys(patch.params).length,LEGACY_ADVANCED_DRUMS_SLOTS.length);
  for(const [slot,id] of LEGACY_ADVANCED_DRUMS_SLOTS){
    assert.equal(legacyHostSlot(id),slot);
    assert.equal(patch.params[id].hostSlot,slot);
  }
  assert.equal(patch.params['drums.start_offset'].updateTiming,'next_event');
  assert.equal(patch.params['drums.kick.start_offset'].updateTiming,'next_event');
  assert.equal(patch.params['drums.pan'].domain,'pan');
  assert.equal(patch.params['drums.kick.level'].editScope,'group');
  assert.equal(patch.params['drums.level'].editScope,'instrument');

  assert.equal(manifest.buses.length,1);
  assert.equal(manifest.buses[0].name,'master');
  assert.equal(manifest.buses[0].channels,2);
  assert.equal(manifest.features.modulation,false);
  assert.equal(manifest.features.fx,false);
  assert.ok(manifest.unavailableReasons.modulation);
  assert.ok(manifest.unavailableReasons.fx);
});

test('native projection round-trips multi-module voice graphs, additional named buses, and metadata.trigger',async t=>{
  const extraYaml=advancedDrumKitYaml
    .replace('metadata: { name: Advanced Drum Kit }','metadata:\n  name: Advanced Drum Kit\n  trigger:\n    group_order: [drums, synth]\n    compact: true')
    .replace('- { name: master, direction: output, signal: audio, channels: 2, maps_from: player.audio }',
      '- { name: master, direction: output, signal: audio, channels: 2, maps_from: player.audio }\n  - { name: perc_aux, direction: output, signal: audio, channels: 2, maps_from: player.audio }\n  - { name: sub_mono, direction: output, signal: audio, channels: 1, maps_from: sub_gain.audio_out }')
    .replace('- { id: player, type: sample_map_player, static: { sample_map: kit, channels: 2, max_voices: 8, voice_steal: oldest, choke_mode: cut } }',
      '- { id: player, type: sample_map_player, static: { sample_map: kit, channels: 2, max_voices: 8, voice_steal: oldest, choke_mode: cut } }\n  - { id: sub_gain, type: gain, static: { channels: 1 } }')
    .replace('- { name: drums.level, maps_to: level }',
      '- { name: drums.level, maps_to: level, host_slot: 4099, display_name: Kit Trim, template_id: trigger.default_amp, template_role: voice_amplitude }');

  const nativeSession=session(extraYaml);
  const patch=patchFromSession(nativeSession);
  assert.equal(patch.triggerMetadata.compact,true);
  assert.deepEqual(patch.triggerMetadata.group_order,['drums','synth']);
  assert.equal(patch.params['drums.level'].name,'Kit Trim');
  assert.equal(patch.params['drums.level'].hostSlot,4099);
  assert.equal(patch.params['drums.level'].provenance?.templateRole,'voice_amplitude');
  assert.ok(patch.buses.some(b=>b.id==='perc_aux'&&b.channels.length===2));
  assert.ok(patch.buses.some(b=>b.id==='sub_mono'&&b.channels.length===1));
  assert.ok(patch.modules.some(m=>m.id==='sub_gain'&&m.canonicalId==='root.sub_gain'&&m.type==='gain'));

  const recompiled=parse(compileNativePatch(patch,nativeSession));
  assert.equal(recompiled.metadata.trigger.compact,true);
  assert.ok(recompiled.ports.some(p=>p.name==='perc_aux'&&p.channels===2));
  assert.ok(recompiled.ports.some(p=>p.name==='sub_mono'&&p.channels===1));
  assert.ok(recompiled.modules.some(m=>m.id==='sub_gain'&&m.type==='gain'));

  const clearedPatch=structuredClone(patch);
  delete clearedPatch.triggerMetadata;
  const recompiledCleared=parse(compileNativePatch(clearedPatch,nativeSession));
  assert.equal(recompiledCleared.metadata.trigger,undefined);

  const polyYaml=`
metadata: { name: Poly Combo }
module_definitions:
  - type: hybrid_voice
    ports:
      - { name: audio, direction: output, signal: audio, channels: 2, maps_from: mix.mix }
    modules:
      - { id: player, type: sample_player, static: { source: kick, region: hit, channels: 2 } }
      - { id: sub_osc, type: oscillator, static: { waveform: sine, channels: 2 } }
      - { id: mix, type: audio_mixer, static: { channels: 2 } }
    connections:
      - { from: player.audio, to: mix.inputs }
      - { from: sub_osc.audio, to: mix.inputs }
ports:
  - { name: master, direction: output, signal: audio, channels: 2, maps_from: voices.audio }
modules:
  - { id: midi, type: midi_input }
  - { id: voices, type: poly, static: { definition: hybrid_voice, max_voices: 4 } }
`;
  const polySession={yaml:polyYaml,sourcePath:'/repo/poly.yaml',connection:nativeSession.connection,document:{generation:1,instrumentId:'poly-combo',sources:[],maps:[],parameters:[],outputBuses:[{id:'master',name:'Master',main:true,channels:['left','right']}]}};
  const polyPatch=patchFromSession(polySession);
  assert.ok(polyPatch.modules.some(m=>m.canonicalId==='poly.voices.player'&&m.type==='Sample player'));
  assert.ok(polyPatch.modules.some(m=>m.canonicalId==='poly.voices.sub_osc'&&m.type==='oscillator'));
  assert.ok(polyPatch.modules.some(m=>m.canonicalId==='poly.voices.mix'&&m.type==='audio_mixer'));

  const engine=new NativeEngine({backend:backend(nativeSession),pollMs:0,heartbeatMs:0});
  t.after(()=>engine.close());
  await engine.initialize();
  const before=engine.getPatch();
  await assert.rejects(()=>engine.addModulator('lfo'),error=>error.code==='capabilityUnavailable');
  assert.deepEqual(engine.getPatch(),before);
});

test('compatible presets exclude metadata.trigger and update only declared parameter values',()=>{
  const engine=new MockEngine({preparationMs:0,preset:'felt-kit'});
  const patch=engine.getPatch();
  patch.triggerMetadata={group_order:['drums'],compact:true};
  const preset=exportCompatiblePreset(patch);
  assert.equal(preset.metadata?.trigger,undefined);
  assert.equal(preset.modules,undefined);
  assert.ok(Object.keys(preset.values).length>0);

  assert.throws(()=>applyCompatiblePresetValues(patch,{...preset,metadata:{trigger:{compact:false}}}),/metadata\.trigger|structural/i);
  assert.throws(()=>applyCompatiblePresetValues(patch,{...preset,modules:[]}),/structural/i);

  const nextPreset={...preset,values:{...preset.values,Gain:0.42}};
  const updated=applyCompatiblePresetValues(patch,nextPreset);
  assert.equal(updated.params.Gain.value,0.42);
  assert.deepEqual(updated.triggerMetadata,{group_order:['drums'],compact:true});
  assert.equal(updated.params.Gain.hostSlot,patch.params.Gain.hostSlot);
  assert.equal(updated.modules.length,patch.modules.length);
  engine.close();
});
