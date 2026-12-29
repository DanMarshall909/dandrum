## Why

A control input port with two channels, such as `in` of `control_to_audio` with `channels: 2`, reads its default on the
first channel only. The second one reads 0, so a stereo level set by a default or a knob plays on the left alone (#62).

## What Changes

- An unconnected control input port reads its effective default on every channel.
- **Changes sound**: a patch that sets a multi-channel control input by default now plays it on every channel. The
  render baseline names the checked-in documents this changes.

## Capabilities

### Modified Capabilities

- `graph-kernel`: "Unconnected inputs read defaults" covers every channel.

## Impact

- `src/rust-engine/src/graph_processor/render_plan.rs`.
- C++ tests that recorded the silent right channel of their fixture now expect the left channel's signal on both.
  They can no longer notice swapped channels at processor level. `PluginMeterCaptureTest` and `PluginLiveServiceTest`
  still do, with unequal channels.
