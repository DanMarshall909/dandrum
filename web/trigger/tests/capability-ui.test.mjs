import test from 'node:test';
import assert from 'node:assert/strict';
import {session,yaml as advancedDrumKitYaml,backend} from './native-fixture.mjs';
import {NativeEngine} from '../engine/native-engine.mjs';
import {MockEngine} from '../engine/mock-engine.mjs';
import {Store} from '../engine/store.mjs';
import {ShellPresenter} from '../shell/ShellPresenter.mjs';
import {descriptorFromParameterMetadata} from '../shell/parameter-descriptor.mjs';

test('native controls bind labels, units, domains, and updateTiming from metadata without splitting parameter.id',async t=>{
  const customYaml=advancedDrumKitYaml
    .replace('- { name: start_offset, direction: input, signal: control, channels: 1, default: 0, min: 0, max: 1, maps_to: player.start_offset }',
      '- { name: start_offset, direction: input, signal: control, channels: 1, default: 0, min: 0, max: 1, maps_to: player.start_offset }')
    .replace('- { name: drums.start_offset, maps_to: start_offset }',
      '- { name: opaque_id_42, maps_to: start_offset, host_slot: 24577, display_name: Sample Start, unit: normalised, domain: linear, edit_scope: instrument, update_timing: next_event }')
    .replace('- { name: drums.kick.level, maps_to: kick_level }',
      '- { name: opaque_kick_gain, maps_to: kick_level, host_slot: 8195, display_name: Kick Trim, unit: gain, domain: linear, edit_scope: group, update_timing: live }');

  const nativeSession=session(customYaml);
  const opaqueStart=nativeSession.document.parameters.find(p=>p.id==='opaque_id_42');
  Object.assign(opaqueStart,{name:'Sample Start',hostSlot:24577,valueType:'float',unit:'normalised',domain:'linear',editScope:'instrument',updateTiming:'next_event',groupLabel:'Sampler Timing'});
  const opaqueKick=nativeSession.document.parameters.find(p=>p.id==='opaque_kick_gain');
  Object.assign(opaqueKick,{name:'Kick Trim',hostSlot:8195,valueType:'float',unit:'gain',domain:'linear',editScope:'group',controlGroup:1,updateTiming:'live',groupLabel:'Kick Group'});

  const engine=new NativeEngine({backend:backend(nativeSession),pollMs:0,heartbeatMs:0});
  await engine.initialize();
  const store=new Store(engine),presenter=new ShellPresenter(store);
  t.after(()=>{store.close();engine.close();});

  const model=presenter.buildModel();
  const startSection=model.voiceSecs.find(sec=>sec.title==='Sampler Timing');
  assert.ok(startSection,'expected section grouped by metadata groupLabel rather than id.split');
  const startKnob=startSection.knobs.find(k=>k.key==='opaque_id_42');
  assert.equal(startKnob.label,'Sample Start');
  assert.equal(startKnob.updateTiming,'next_event');
  assert.equal(startKnob.timingCue,'Next note');

  const kickKnob=model.voiceSecs.flatMap(s=>s.knobs).find(k=>k.key==='opaque_kick_gain');
  assert.equal(kickKnob.label,'Kick Trim');
  assert.equal(kickKnob.updateTiming,'live');
  assert.equal(kickKnob.timingCue,'Live');

  const desc=descriptorFromParameterMetadata(engine.getPatch().params.opaque_id_42);
  assert.equal(desc.updateTiming,'next_event');
  assert.equal(desc.kind,'linear');

  const nativePatch=engine.getPatch();
  const kickTrimKnob=kickKnob;
  assert.equal(kickTrimKnob.t,'1');
  assert.equal(kickTrimKnob.descriptor.toPosition(kickTrimKnob.v),kickTrimKnob.v);
  assert.equal(kickTrimKnob.descriptor.toNative(0.5),0.5);
  assert.equal(kickTrimKnob.parse('2'),0.5);

  const intDesc=descriptorFromParameterMetadata({valueType:'integer',domain:'linear',min:1,max:16,default:8});
  assert.equal(intDesc.kind,'integer');
  assert.equal(intDesc.discrete,true);
  assert.equal(intDesc.step,1);

  const boolDesc=descriptorFromParameterMetadata({valueType:'boolean',domain:'boolean',min:0,max:1,default:1});
  assert.equal(boolDesc.kind,'boolean');
  assert.equal(boolDesc.discrete,true);
  assert.deepEqual(boolDesc.values,[0,1]);
  assert.equal(nativePatch.params.opaque_id_42.updateTiming,'next_event');
});

test('routing model exposes an additional valid named bus beyond rev/dly dynamically without routing UI edits',async t=>{
  const engine=new MockEngine({preparationMs:0,preset:'felt-kit'});
  const store=new Store(engine),presenter=new ShellPresenter(store);
  t.after(()=>{store.close();engine.close();});

  await engine.prepared('addCustomBus',[],draft=>{
    draft.buses.push({id:'perc_aux',canonicalId:'bus.perc_aux',nativePortName:'perc_aux',name:'Perc Aux',channels:[1,2]});
    draft.buses.push({id:'sub_mono',canonicalId:'bus.sub_mono',nativePortName:'sub_mono',name:'Sub Mono',channels:[1]});
  });

  store.select({st:'routing',routingSelection:'snare'});
  const model=presenter.buildModel();
  assert.ok(model.busses.some(b=>b.id==='perc_aux'&&b.channels==='1/2'));
  assert.ok(model.busses.some(b=>b.id==='sub_mono'&&b.channels==='1'));
  assert.ok(model.outputs.some(o=>o.id==='perc_aux'&&o.note==='1/2'));
  const snareRow=model.routeRows.find(r=>r.id==='snare');
  assert.ok(snareRow.sendList.some(s=>s.id==='perc_aux'));
  assert.ok(model.routeDestinations.some(d=>d.id==='Send · Perc Aux'));

  await engine.setSend('snare','perc_aux',0.45);
  assert.equal(engine.getPatch().nodes.find(n=>n.id==='snare').sends.perc_aux,0.45);
});

test('unsupported adapter capabilities are disabled and explained truthfully in voice and routing models',async t=>{
  const engine=new NativeEngine({backend:backend(session()),pollMs:0,heartbeatMs:0});
  await engine.initialize();
  const store=new Store(engine),presenter=new ShellPresenter(store);
  t.after(()=>{store.close();engine.close();});

  store.select({st:'voice',kmenu:{x:40,y:40,label:'drums.level'}});
  const voiceModel=presenter.buildModel();
  assert.equal(voiceModel.capabilities.features.modulation,false);
  assert.equal(voiceModel.capabilities.features.fx,false);
  assert.equal(voiceModel.modulationDisabled,true);
  assert.ok(voiceModel.modulationDisabledReason);
  assert.equal(voiceModel.fxDisabled,true);
  assert.ok(voiceModel.fxDisabledReason);
  assert.equal(voiceModel.routeDestinations.some(d=>d.id==='Send · Reverb'),false);
  const kmenuItems=voiceModel.kmenus[0].items;
  assert.equal(kmenuItems.find(item=>item.label==='Modulation').disabled,true);
  assert.equal(kmenuItems.find(item=>item.label==='Learn MIDI').disabled,true);
  assert.equal(kmenuItems.find(item=>item.label==='Map to macro…').disabled,true);

  await assert.rejects(()=>engine.addProcessor('drums','EQ'),error=>error.code==='capabilityUnavailable');
});
