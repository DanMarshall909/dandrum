# Screen bindings

A product's screen is a web page. It reaches the product through *calls* it makes and *events* it receives. Both are
declared once, in the product's `bindings.json`, and the page's client, the host's argument checks and the Rust entry
points are generated from that file, so their names and shapes cannot disagree.

This page is the reference for the declaration. To add a call to a product, edit `bindings.json`, run
`./scaffold regenerate <product>`, and write the call's Rust function.

## The declaration

```json
{
  "schemaVersion": 1,
  "calls": [
    { "name": "setSwing",
      "params": { "amount": { "type": "number", "min": 0, "max": 1 } },
      "result": { "amount": { "type": "number", "min": 0, "max": 1 } } },
    { "name": "renamePattern",
      "params": { "slot": { "type": "integer", "min": 0, "max": 15 },
                  "name": { "type": "text", "maxLength": 32 },
                  "pinned": { "type": "boolean" } },
      "result": {} }
  ],
  "events": [
    { "name": "swingChanged", "payload": { "amount": { "type": "number", "min": 0, "max": 1 } } },
    { "name": "patternCleared", "payload": {} }
  ]
}
```

- `schemaVersion` is `1`.
- A **call** has a `name`, `params` and a `result`. The page sends the parameters as one object of named values and
  receives the result as one object of named values. Either may be empty: `{}`.
- An **event** has a `name` and a `payload`, which may be empty.
- `calls` and `events` are both required, and either may be an empty list. A declaration holds these three keys
  and no other.

### Types and limits

Every value has a type and a limit. A value outside its limit is refused before it reaches Rust.

| Type | Limits | In Rust | Notes |
|---|---|---|---|
| `boolean` | none | `bool` | |
| `integer` | `min`, `max` | `i32` | Whole numbers within 32 bits. |
| `number` | `min`, `max` | `f64` | Limits within 2^53 either side of zero. Exact to 15 decimal places. |
| `text` | `maxLength` | `&str` in, `String` out | Bytes of UTF-8, from 1 to 4096. No zero character. |

A web view carries a number as text with 15 decimal places, so a number comes back exact to that many places and a
number smaller than that comes back as zero.

### Names

A name is letters and digits starting with a lower-case letter, such as `setSwing`. Generation fails, naming the entry
and the rule, when a name:

- is declared twice, or is both a call and an event;
- is a reserved word in JavaScript, C++ or Rust, in either its own form or its `snake_case` form;
- is a name every JavaScript object already has, such as `toString`;
- is `raise`, which the silent stand-in uses;
- is one of Dandrum's own calls or events (below);
- is the name of an event's subscription function: an event `swingChanged` is subscribed to with
  `onSwingChanged`, so no call may be named `onSwingChanged`.

## What is generated

`./scaffold regenerate <product>` writes these into the product's `generated/` folder. They are checked in, begin with
a line saying they are generated, and `./scaffold check` fails when one differs from what the declaration generates.

| File | Holds |
|---|---|
| `bindings.mjs` | The page's client: `createBindings(backend)` gives one function for each call and one subscription for each event. |
| `silent-bindings.mjs` | A stand-in for the host, for a browser preview and for page tests. It makes no sound. |
| `Bindings.h` | The host's side: every call checked against the declaration, then passed to Rust. |
| `bindings_abi.h` | The C records and functions shared by the host and Rust, with their sizes and offsets asserted. |
| `bindings.rs` | The Rust side: a record for each call and event, and the functions the host calls. |

The generator itself is `scripts/generate-screen-bindings.mjs`. `./scaffold` runs it for a product; it is run by hand
only for a declaration outside a product.

## The page

```js
import { createBindings } from '../generated/bindings.mjs';

const bindings = createBindings(window.__JUCE__.backend);
const { amount } = await bindings.setSwing({ amount: 0.6 });
const stop = bindings.onSwingChanged(({ amount }) => show(amount));
```

A call returns a promise of its result. A refused call rejects with a `BindingError`, whose `code` is one of:

| Code | When |
|---|---|
| `not_an_object` | The values are not one object of named values. |
| `unknown_argument` | A value is named that the declaration does not have. |
| `missing_argument` | A declared value is not given. |
| `wrong_type` | A value is not of its declared type. |
| `out_of_range` | A number is outside its `min` and `max`. |
| `too_long` | Text is longer than its `maxLength`. |
| `unknown_call` | The host has no call of that name. |
| `unknown_event` | The stand-in was asked to raise an event the declaration does not have. |
| `refused` | The values were as declared and the product would not do it. The message says why. |
| `bad_result` | The implementation failed, or answered something the declaration does not allow. |
| `bad_event` | An event arrived whose payload is not as declared. It does not reach its listeners; `onBadEvent` is told. |

The client, the host and the stand-in make the same checks in the same order, so a value with several faults gets the
same code from each. `createSilentBindings(implementations)` from `silent-bindings.mjs` gives the same functions with
no host. A call with no implementation answers the least value of each field, and `raise(event, payload)` sends an
event to the page as the host would.

## The Rust side

Each call is one function in a file of its own, `core/src/calls/<call_in_snake_case>.rs`. The generated code names
every such function, so a call with no file does not build. `./scaffold add call` writes a starting point for the
file: the function with the signature the bindings expect and a test, both stopping at `todo!`, so that the product
builds and the test fails until the function is written. `--starters` prints the same starting points as JSON.

```rust
use crate::bindings::{SetSwingArgs, SetSwingReply, SwingChangedEvent, raise_swing_changed};

pub fn set_swing(args: SetSwingArgs) -> SetSwingReply {
    let amount = args.amount.min(0.75);
    // An event tells every open screen. It is refused, not dropped, when the queue is full.
    let _ = raise_swing_changed(SwingChangedEvent { amount });
    SetSwingReply { amount }
}
```

- The host has checked every value before the function is called.
- Text is lent for the length of the call. An implementation that tries to keep it does not build.
- A result outside its declared limits, text that is too long, or a panic reaches the page as `bad_result`. The host
  goes on answering.

### Events

`raise_<event>` checks the payload against the declaration and puts the event in a queue of 256. It answers
`Err(RaiseError::NotAsDeclared)` for a payload outside its limits and `Err(RaiseError::QueueFull)` when the host has
not yet taken 256 earlier events. The host takes the events about 30 times a second on its message thread and sends
each to the page.

Raising takes a lock, so an event is never raised from the audio callback. A web view receives events only while it is
visible, so a page reads the state it needs when it is shown and uses events to stay current.

## Dandrum's own calls

Every product's screen has these, whatever its own declaration says. They are declared in
`src/juce-web/screen-bindings.json` and answered by the host.

| Call | Parameters | Result |
|---|---|---|
| `noteOn` | `note` 0 to 127, `velocity` 0.01 to 1 | none |
| `noteOff` | `note` 0 to 127 | none |
| `noteHeartbeat` | none | none |
| `getState` | none | `title`, `kind`, `ready`, `error` |
| `getControl` | `name` | `normalised` 0 to 1, `value`, `text` |
| `setControl` | `name`, `normalised` 0 to 1 | `normalised`, `value`, `text` |

- A held note ends when the page has sent no note call and no heartbeat for two seconds. A page sends
  `noteHeartbeat` each second while it holds a note, so that a page which stops answering cannot leave a note
  sounding.
- A control is a control input of the product's patch, named for its port. `normalised` is the place of its knob,
  `value` is the port's own value and `text` is what a host shows for it. `setControl` moves the knob as a host's own
  editor would, so the host hears of it and can record it.
- `getControl` and `setControl` are refused with the code `refused` for a name the product does not have; the message
  lists the controls there are.
- `ready` is false, and `error` says why, when the product's patch did not load.

The event `controlChanged` carries `name`, `normalised`, `value` and `text`. A page that is showing is told whenever
a control changes, whether the page, the host or automation changed it. A page reads each control with `getControl`
when it starts: the first telling may come before it listens. A change the page made itself comes back as an event
too, a moment later, so a page that must not show an older value during a fast drag takes its own value until the drag ends. The
starter page shows every event as it comes.
