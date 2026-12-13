import {test,expect} from './fixtures.mjs';
import {session,editorProfile} from '../native-fixture.mjs';

test.beforeEach(async({page})=>{
  await page.addInitScript(profile=>{window.__TEST_EDITOR_PROFILE__=profile;},editorProfile());
});

test('native ParameterKnob renders physical values, writes valid 0..1 floats, shows next_event cues, and disables unsupported pages',async({page})=>{
  await page.addInitScript(initial=>{
    window.nativeCalls=[];
    window.__DANDRUM__={protocolVersion:1,backendId:'juce-free',capabilities:{metering:false,sourceWaveforms:false,windowTitle:false,editorResize:false},backend:{
      addEventListener:()=>0,removeEventListener:()=>{},getNativeFunction:name=>async(...args)=>{
        window.nativeCalls.push([name,...args]);
        if(name==='negotiateEditorProtocol')return window.__TEST_EDITOR_PROFILE__;
        if(name==='getSamplerSession')return initial;
        if(name==='getParameterState')return {generation:7,sequence:0,parameters:[]};
        if(['beginGesture','setParameter','endGesture'].includes(name))return {status:'accepted',generation:7};
        return true;
      },
    }};
  },session());
  await page.goto('/');

  const levelKnob=page.locator('[data-knob="drums.level"]');
  const levelSlider=levelKnob.locator('[role="slider"]');
  await expect(levelSlider).toBeVisible();
  await expect(levelSlider).toHaveAttribute('aria-valuetext','1');
  await expect(levelSlider).toHaveAttribute('aria-valuenow','0.25');

  const panSlider=page.locator('[data-knob="drums.pan"] [role="slider"]');
  await expect(panSlider).toHaveAttribute('aria-valuetext','0');
  await expect(panSlider).toHaveAttribute('aria-valuenow','0.5');

  const startWrap=page.locator('[data-knob="drums.start_offset"]');
  await expect(startWrap).toHaveAttribute('data-update-timing','next_event');
  await expect(startWrap.locator('.timing-cue')).toHaveText('Next note');

  const box=await levelSlider.boundingBox();
  await page.mouse.move(box.x+box.width/2,box.y+box.height/2);
  await page.mouse.down();
  await page.mouse.move(box.x+box.width/2,box.y+box.height/2-100,{steps:6});
  await expect.poll(()=>page.evaluate(()=>window.nativeCalls.filter(c=>c[0]==='setParameter').length)).toBeGreaterThan(0);
  await page.mouse.up();
  const sentValues=await page.evaluate(()=>window.nativeCalls.filter(c=>c[0]==='setParameter'&&c[1]==='drums.level').map(c=>c[2]));
  expect(sentValues.length).toBeGreaterThan(0);
  expect(sentValues.every(v=>Number.isFinite(v)&&v>=0&&v<=1)).toBe(true);
  expect(sentValues.at(-1)).toBeGreaterThan(0.25);

  await page.getByRole('tab',{name:/^(Mod|Modulation)/}).click();
  await expect(page.locator('[data-capability-note="modulation"]')).toBeVisible();
  await expect(page.getByRole('button',{name:'Add route',exact:true})).toBeDisabled();
  await expect(page.getByRole('button',{name:'Add modulator',exact:true})).toBeDisabled();

  await page.getByRole('tab',{name:/^Effects/}).click();
  await expect(page.locator('[data-capability-note="fx"]')).toBeVisible();
});

test('mock Effects and Routing workspaces show dynamic counts and VoiceTemplateDialog choices',async({page})=>{
  await page.goto('/');
  await page.getByRole('button',{name:/^Patch/}).click();
  await page.getByRole('button',{name:'Load Felt Kit',exact:true}).click();
  await expect(page.getByRole('banner').getByRole('status')).toContainText('Ready');

  await page.getByRole('tab',{name:/^Effects/}).click();
  await expect(page.getByRole('main').getByText('3 groups',{exact:true})).toBeVisible();
  await expect(page.getByRole('main').getByText('2 busses',{exact:true})).toBeVisible();

  await page.getByRole('tab',{name:'Voice',exact:true}).click();
  await page.getByRole('button',{name:'Edit template…',exact:true}).click();
  const dialog=page.getByRole('dialog',{name:'Voice template',exact:true});
  await expect(dialog).toBeVisible();
  await expect(dialog.getByRole('button',{name:/^Add module/})).toBeVisible();
});
