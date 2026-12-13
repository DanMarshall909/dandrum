# Trigger — Product & UX Vision

> **Status:** Living document — updated iteratively as product scope, sound-container contracts, and modular UX takes are refined.
> **Architecture Companion:** See [Component & Extensibility Architecture](component-architecture.md) for the codebase modularity audit, 4-layer target architecture, and standing component-design guardrails.

## Purpose

Define Trigger from first principles as a musician's everyday front door to the DanDrum engine—organizing around musical workflows (**browse, build, edit, mix, perform, reuse**) rather than mirroring a traditional Kontakt-style sampler layout.

> **North Star:** A musical instrument platform that goes as deep as you want—across both audio (`D5`) and UI (`D8`)—so musicians play immediately at the top and, with AI-assisted development amplifying every altitude, can build, audition, refine, and share the instrument of their dreams inside one self-contained, portable container without ever hitting an artificial ceiling.

---

## Core Product Pillars

1. **Everyday access to the DanDrum engine via modular UX takes**
   - Beatmaking, playable instruments, sound design, audio FX processing, and live performance are not separate tools or incompatible formats; they are different **UX takes** over the same live patch and engine capabilities—handling both generated sounds and incoming DAW audio/sidechain signals.
   - All takes share one set of core design principles, one interaction grammar, and one unified undo/state model.

2. **Self-contained Sound and Patch containers**
   - When external audio (samples, loops, impulse responses) or other external assets are added to a Sound, Trigger copies them into that Sound's own container so playback never depends on external disk paths.
   - Everything needed to play back a Sound—owned audio/IR assets, DanDrum defined modules, non-destructive prep operations, layering/selection rules, voice shaping, control-signal routing, and insert FX—lives inside its container.
   - **Text-first by default:** Everything authored—even at Altitude 1—is stored as clean, human-readable, diffable structured text (YAML and source files); only genuinely binary assets (owned audio/IR files, optional preview clips, and optional compiled sandboxed DSP artifacts paired with their canonical Rust source) are binary.
   - The original source location (`originPath`) is retained purely as a non-critical browsing link for stepping through sibling assets and hot-swapping alternatives in context.

3. **Two-tier, source-agnostic browsing (Bitwig-style)**
   - **Synth sounds, samples, and FX presets are browsed identically:** Musicians browse by musical role and character (`Kick`, `Snare`, `Bass`, `Pad`, `Analog`, `Punchy`, `Sub`, `Reverb`, `Comp`, `Space`) across synthesized drum voices, synth presets, sampled Sounds, hybrid Sounds, raw WAVs, loops, full kits, and FX presets/chains—with optional source-type filters (`All | Synth | Sample | Hybrid | Loop | Kit | FX`), instant click/arrow-key auditioning, and live hot-swap regardless of source type.
   - **Lightweight inline browser:** Keeps the musician in flow—quick search, filter, preview, and drag-and-drop directly into pads, key zones, layers, voices, buses, or sends.
   - **Modal library / hot-swap browser:** Opens on demand for deeper exploration (tags, categories, collections, favourites, recents, metadata) or context-aware hot-swapping where stepping through items auditions live in place (Enter confirms, Esc reverts).

4. **Opinionated, progressive-altitude UI framework for new components**
   - Adding a tailored UI for a new DanDrum primitive, defined module, or instrument starts as high-level as possible and drops to lower levels only when prudent—avoiding the "no-code layout DSL" trap while exploiting UI modularity to the fullest.
   - Every new module gets a usable automatic panel from its declared parameter metadata immediately; tailored UIs compose reusable domain widgets and pre-bound familiar controls in minimal, type-checked code—inheriting control physics, modulation rings, timing/scope cues, undo/redo, Macro binding, MIDI learn, capability gating, and density adaptation automatically—with full custom code always available when bespoke visuals or interactions are warranted.

---

## End-to-End User Stories

### 1. Browse, Discover & Audition

- **US-1.1 — Source-agnostic inline browsing:** While building or editing, I can use a compact inline browser to search, filter, arrow-key audition, and drag **synthesized sounds, synth presets, sampled Sounds, raw samples, kits, or FX presets/chains** directly into my patch (onto pads, zones, voices, buses, or sends) with identical speed and ergonomics—without losing my workspace context.
- **US-1.2 — Deep modal library & hot-swap browser:** When exploring larger collections or replacing a sound or effect, I can open a Bitwig-style modal browser to filter across **Patches**, **Presets**, **Sounds (kit pieces)**, **Synth Voices**, **FX Presets & Chains**, **Samples**, **Loops**, and **IRs** by musical role (`Kick`, `Snare`, `Bass`, `Lead`, `Comp`, `Reverb`, `Delay`), character tags, source kind (`Synth | Sample | Hybrid | FX`), collections, favourites, and recents—showing latency impact metadata on FX items before I drop them into a live voice or bus.
- **US-1.3 — Context-aware hot-swap & sibling stepping:** From any pad, layer, or voice, I can trigger hot-swap to browse compatible alternatives (whether synthesized or sampled), audition each candidate live against my running sequence as I arrow through the list (`Enter` commits, `Esc` reverts), or step prev/next across siblings in the original sample folder (`originPath`) or synth-sound category.
- **US-1.4 — Instant audition for both synth & audio:** Scrolling through synth presets or synthesized drum voices previews as instantaneously as scrolling through WAV samples—via MIDI, computer keyboard, an always-reachable play strip, or automatic preview-on-select.

### 2. Start & Assemble Content

- **US-2.1 — Intent-first starting points:** I can start from what I am making (**Synthesized Drum Kit**, **Sampled / Hybrid Drum Kit**, **Playable Instrument**, **Sliced Loop**, **Synth / Hybrid Sound**, **Audio FX Chain / Processor**, or **Empty**), or simply drop audio, FX presets, or synth voices onto Trigger and get an immediately working result.
- **US-2.2 — Instant single-sound playability:** Dropping one sample or picking one DanDrum synth or drum-voice defined module makes it playable immediately with zero mandatory setup dialogs.
- **US-2.3 — Self-contained sound capture on add:** Whenever I add external audio (sample, loop, IR) to a Sound, Trigger copies it into that Sound's own container and records the original path as a non-critical browsing link—so the Sound always plays back even if the original folder moves or disappears. A purely synthesized Sound requires no audio assets at all.
- **US-2.4 — Build synthesized kits, sample kits, multisamples, sliced loops, and hybrids on one model:**
  - Build a **fully synthesized drum kit** with zero audio files by placing drum-synth voices (e.g., kick, snare, hat, clap, perc defined modules) directly onto pads, shaping each voice per pad, and grouping/choking them naturally.
  - Drag samples or pre-built Sounds onto pads or keys to assemble sampled or hybrid kits with choke groups and submix groups.
  - Swap or combine source types on any pad (pure synth → hybrid synth + sample → sample) without losing pad mapping, choke group, mix level, or routing.
  - Drop multi-sample folders with smart pitch, velocity, and round-robin inference and a review/override step before committing.
  - Slice loops/breaks (transients, tempo grid, or manual) and play slices immediately.
  - Combine samples, sliced loops, and DanDrum synth defined modules as equal, layerable sources inside the same Sound or Patch.
- **US-2.5 — Expressive variation directly on a Sound:** I can add velocity layers (with smooth crossfades), round-robin/random/weighted alternates, and subtle per-hit variation directly where I am working on that Sound.
- **US-2.6 — Replace vs. `Shift`-drop layering & batch overwrite preview:** Dropping onto an occupied pad replaces its content by default while preserving pad mapping, choke group, mix level, and routing; holding `Shift` while dropping adds a layer instead—with clear drop-target highlighting and a batch-drop preview showing which occupied pads will be overwritten before committing.
- **US-2.7 — Drag sliced grooves to the DAW as MIDI:** After slicing a break or loop, I can drag or export a MIDI clip that triggers those slices at their original onset timing straight into the DAW arrangement.
- **US-2.8 — Live audio capture & resampling:** I can record incoming DAW audio (or resample Trigger's own output) directly onto a pad or Sound—with threshold-triggered or bar-synced capture—automatically storing the captured audio inside the Sound's self-contained container.
- **US-2.9 — Freeze / bounce / auto-sample to cached audio:** I can render a synthesized DanDrum Sound, heavy FX stack, or full Patch into cached audio or a playable multisample inside its container—retaining the originating synth/patch recipe so I can unfreeze, tweak, and re-render later without losing expressive control.
- **US-2.10 — AI-assisted instrument & sound definition:** From any scope or altitude (`Patch`, `Group`, `Pad/Sound`, `Layer`, `FX Chain`, `Modulator`, `Graph`, `YAML`, or `Component UI`), I can click an unobtrusive **✨** button to open an optional quick inline prompt popover and launch my configured agent of choice (`Codex`, `Claude`, `Antigravity / agy`, or custom CLI/IDE) connected to a session-scoped **DanDrum MCP server** with full human-parity Patch editing, live auditioning, audio analysis, and diagnostics—letting me reach deeper altitudes (`D5` / `D8`) than I am comfortable authoring by hand while keeping every resulting graph, module, script, or UI 100% inspectable, hand-editable, and reversible via normal Undo/Redo and A/B compare.

### 3. Edit, Sculpt & Modulate

- **US-3.1 — Non-destructive audio prep:** I can trim, fade, reverse, loop seamlessly (with crossfade and seam view), and normalize audio inside a Sound non-destructively—reordering, bypassing, or undoing steps without altering the owned source audio.
- **US-3.2 — Continuous sound shaping while playing:** I can shape pitch, playback mode, envelopes, filter, voice policy (poly/mono/legato/glide/choke), and immediate musical synthesis controls (such as pitch sweep, decay, punch, snap, noise, and tone on synthesized drum voices) directly where I am working while continuously playing notes or MIDI—leaving deeper module and graph editing one switch away in Sound Design.
- **US-3.3 — Accessible motion & modulation (including smoothed audio-to-control):**
  - I can connect velocity, envelopes, LFOs, macros, aftertouch, or random variation via control signals to any musical control with minimal clicks, see live range/motion on the control itself, and replace or detach default assignments (such as amplitude envelope routing).
  - I can tap **any internal audio signal** (an individual Sound, pad/voice, layer, group bus, send bus, or output bus) **or** any **external host audio/sidechain named bus** and convert it into a **control signal** via `envelope_follower`—with dedicated **smoothing controls** (attack/release or rise/fall slew, plus gain/threshold/curve/invert) and live feedback of the smoothed signal so it can smoothly drive any parameter across the Patch (e.g., Kick ducking a Break or Bass, Snare opening a Reverb send, or one layer modulating another's filter).
  - Where an internal tap feeds back into an upstream parameter, Trigger surfaces and enforces DanDrum's explicit `feedback_delay` boundary rather than failing silently.
- **US-3.4 — Multi-selection & batch editing:** I can select multiple pads, slices, or zones and edit shared settings (gain, pan, tune, choke, named bus output, filter) together with clear `Mixed` indicators.
- **US-3.5 — Seamless switching between UX takes:** While working on a kit in a beatmaking view, I can switch to a sound-design view to deeply sculpt one Sound (e.g., layer a synth sub and modulate its filter), then return—editing the exact same live Patch with zero conversion or lost state.
- **US-3.6 — Fearless experimentation:** I can bypass any layer, module, effect, or control-signal route, A/B compare, and reliably undo/redo every musical edit across the whole Patch.
- **US-3.7 — Standard playable expression & key-tracking:** I can use pitch bend (with configurable range), mod wheel, sustain pedal (CC64), release triggers (e.g., piano key-off or hi-hat foot splash), and note/key-tracking modulation scaling (such as keyboard position scaling how strongly velocity drives an EQ or filter) naturally across synthesized and sampled Sounds.
- **US-3.8 — Host tempo sync & independent time/pitch:** I can sync LFOs, delays/echoes, and sliced loops cleanly to DAW BPM, and choose explicitly between classic repitch playback and independent time-stretch / pitch-shift modes where supported.
- **US-3.9 — Coherent multi-mic layers & generic blend axes:** I can link round-robin or alternate selection across related layers (such as close, overhead, and room mic layers picking the same take together) and drive layer selection or crossfade blends from any control-signal modulator or Macro, not only keyboard velocity.
- **US-3.10 — Explicit editing scope & inheritance:** I can always see which scope I am editing (`Instrument → Group → Sound → Layer`), distinguish inherited values from local overrides before making an edit, and reset any override back to its inherited value cleanly.
- **US-3.11 — Progressive graph & YAML authoring (`D5`):** When I need deeper routing or custom synthesis beyond curated controls, I can opt into Trigger's live Signal Flow / Module Graph (Level 2) to inspect or rewire real DanDrum modules, `poly` regions, named buses, and `feedback_delay` boundaries, or open the YAML escape hatch, defined modules, and script modules (Level 3) with live validation—badging hand-authored wiring as **Custom Graph** so curated views never silently overwrite it.
- **US-3.12 — Custom Rust DSP primitives when needed (eventual):** As an instrument or plugin developer, when curated controls, graph routing, defined modules, and script modules are not enough, I can eventually write my own realtime-safe Rust DSP primitive implementing DanDrum's port, latency, and parameter-metadata contracts—packaged directly inside the Patch or Sound container as Rust source plus a portable sandboxed build (such as WASM, with optional trusted local native compilation for maximum performance) behind an explicit trust gate—automatically discovered by the engine and immediately given a playable UI via `D8` so I can select whatever altitude I need without ever being locked into an artificial depth.

### 4. Mix, Route & Perform

- **US-4.1 — In-place balancing & draggable FX across voices, buses, and sends:** I can balance levels, pan, mute, and solo right where I work, and drag **effect modules or saved FX presets/chains** directly onto **individual voices/Sounds, group/output buses, or send buses** (including a `+ New Send` drop target)—then reorder, bypass, hot-swap presets in place, and tweak sends alongside the FX buses they feed.
- **US-4.2 — Bidirectional DAW routing (audio in, sidechain & multi-out):**
  - Everything plays out of a stereo `main` named bus by default; breaking out any Sound or group to a dedicated named output bus takes one click.
  - I can route live DAW audio into Trigger via an input named bus to use DanDrum as an **insert or send FX processor** (or layer/gate live audio alongside instruments).
  - Directly on dynamics processors (for sidechain compression/gating) and **audio-to-control modulators** (`envelope_follower` with configurable smoothing), one unified tap picker lets me choose **Self**, **any internal audio signal** (individual Sound, pad/voice, layer, group bus, or send bus), or an **external host audio/sidechain named bus**.
- **US-4.3 — Curated performance surface:** I can bind key musical parameters to named Macros (with custom ranges, MIDI learn, and DAW automation) and collapse Trigger to a focused **Perform** view for tracking or live play.
- **US-4.4 — Real-time latency visibility & attribution:** I can always see the Patch's total reported latency (in `ms` and samples) and inspect which modules, chains, or compensation branches contribute to it—updating immediately whenever I add, bypass, or remove expensive processing (such as spectral processors or lookahead dynamics) so I can keep live play and tracking tight.
- **US-4.5 — Keyboard-first & MIDI-learnable UI navigation:**
  - I can navigate and operate Trigger without reaching for the mouse—using predictable, discoverable keyboard shortcuts (with an on-demand `?` shortcut overlay and clean separation from QWERTY note playing so keys never collide).
  - I can MIDI-learn not only sound parameters and Macros, but **UI navigation and workflow actions**: switching UX takes, stepping prev/next through pads, Sounds, slices, or presets, opening/scrolling/confirming the browser or hot-swap, toggling mute/solo/bypass, and mapping focus-following encoder banks to the currently selected Sound.
  - Controller-level UI navigation mappings persist as user controller profiles across Patches so I do not have to re-learn my hardware surface per song.

### 5. Save, Package & Reuse

- **US-5.1 — Portable, self-contained units at every granularity:** Everything needed to play back a unit is packaged inside its container so I can save, share, and drop:
  - a full **Patch** (complete kit or instrument definition),
  - a **Preset** (saved parameter variation applied to a compatible Patch),
  - a single **Sound / Kit Piece** (all its owned samples/IRs, synth modules, layers, prep history, control-signal routes, and per-sound FX), and
  - a reusable **FX / Voice Chain** or **FX Patch** (defined module or audio-in → FX → audio-out patch, preserving any IRs and internal sidechain/modulation wiring).
- **US-5.2 — Graceful origin-link degradation:** If I open a saved Sound or Patch on another machine where the original `originPath` does not exist, playback works identically with zero warnings; only the optional "browse siblings in original folder" action quietly notes the origin folder is unavailable here and lets me pick a new browsing folder if desired.
- **US-5.3 — Personal library growth:** I can favourite, tag, rename, and organize saved Sounds, Patches, Presets, and samples so my personal palette becomes faster to reach over time.
- **US-5.4 — Immediate automatic UI for new modules:** Whenever a new DanDrum primitive or defined module is added to a Patch (authored by hand or via AI), Trigger automatically renders a clean, playable control panel directly from its declared parameter and port metadata so it can be tweaked, modulated, automated, and MIDI-learned immediately with zero UI code.
- **US-5.5 — Minimal-code tailored UIs at the right level of abstraction:** When building a dedicated UI for a new component, an author can compose it in minimal code from high-level reusable domain widgets (such as envelope cards, filter strips, waveforms, meters, and tap pickers) or pre-bound familiar controls (`Knob`, `Slider`, `Toggle`, `Segmented`, `Numeric`) bound purely by canonical parameter/port ID—dropping down to custom interactive or visual code only where prudent, without ever hand-wiring engine transports or undo stacks.

### 6. Diagnose, Troubleshoot & Stay Reliable

- **US-6.1 — "Why didn't that note play?" note-path diagnostics:** I can follow or inspect the last played note to see which Sound, layer, and take fired—or the exact evidence-based reason it remained silent (mute/solo, choke group, key/velocity range, voice stealing, missing bus route, or zeroed envelope)—without guessing.
- **US-6.2 — Detailed technical engine activity log:** I can open an opt-in, filterable technical log drawer displaying what the engine is doing in real time (preparation phases, MIDI/note routing, parameter and host automation events, latency/compensation updates, and session transitions) without disturbing realtime audio playback.
- **US-6.3 — Comprehensive fault logging for troubleshooting:** Every fault—preparation failures, audio decode/load errors, invalid graph or YAML diagnostics, protocol/host rejections, and plugin lifecycle issues—is recorded with structured context, correlation/generation IDs, and clear human-readable causes, with one-click copy/export so troubleshooting is straightforward.
- **US-6.4 — DAW project recall, multi-instance isolation & stable automation:** Saving and reopening a DAW project containing multiple independent Trigger and Trigger FX instances restores each instance's self-contained Patch, owned assets, per-item view layout (`D1`), and stable host automation parameter slots so adding or removing Sounds or FX never scrambles existing DAW automation lanes.
- **US-6.5 — Non-disruptive failure recovery, Panic & clean DPI scaling:** Failed preparations, invalid YAML edits, or unsupported file drops never interrupt live playback or corrupt the accepted Patch; a one-click/shortcut **Panic** action silences stuck notes and runaway feedback/reverb tails; and the interface scales cleanly across compact laptop viewports and high-DPI displays with readable typography.

---

## Self-Contained Sound Container & Origin Link Model

### Inside the Sound Container (Required for Playback)
- **Owned assets (optional):** Copied audio files (samples, sliced loops, IRs), captured/resampled audio (`US-2.8`), and optional frozen/cached renders alongside their retained originating synth/patch recipe (`US-2.9`) stored under the container's resource boundary—including any IRs referenced by insert or send FX presets inside that Sound or Patch. Purely synthesized Sounds and fully synthesized Drum Kits hold zero audio files and remain compact, self-contained, and instantly portable.
- **Source & synthesis definition:** Sample playback regions/slices and/or DanDrum defined modules (drum-synth voices, synth layers, filters, amplifiers).
- **Non-destructive audio prep stack:** Trim, fade, loop, reverse, normalize operations referencing the owned copy (when audio assets are present).
- **Variation & selection rules:** Layers, velocity crossfades, round-robin/random/weighted candidate policies.
- **Modulation & voice state:** Envelopes, LFOs, audio-to-control modulators (`envelope_follower` with smoothing/shaping settings), control-signal cables/amounts, voice policy (poly/mono/legato/glide/choke), and local insert modules.
- **Metadata & audition info:** Display name, musical role/category (`Kick`, `Snare`, `Bass`, etc.), character tags, source kind (`synth` / `sample` / `hybrid`), root note / key / pad defaults, and instant-audition preview data (default preview note/pattern or optional cached audition clip so scrolling through hundreds of synth sounds is as fast as scrolling through WAVs).
- **Custom code (optional, eventual):** Any Patch- or Sound-specific custom Rust DSP primitive (stored as Rust source plus a portable sandboxed artifact such as WASM, with optional trusted local native compilation for maximum performance) and any custom Altitude 4 component UI module—never silently executed from untrusted containers until explicitly trusted.

### Origin Link (`originPath`, Non-Critical Metadata)
- Records the directory and original filename from which an imported external asset was copied (or optional library provenance for browsing related synth voices).
- **Never read during audio preparation or playback.** Missing or moved origin folders never cause "missing sample" errors on playback.
- Powers **prev/next sibling hot-swap** and **"Open origin folder in Browser"** when the path is reachable; degrades quietly if offline or on another machine.

---

## Modular UI/UX Architecture

Trigger achieves UX flexibility without turning into an overwhelming dockable IDE or a set of disconnected apps by separating **invariant principles**, **composable surface modules**, and **curated workflow takes**.

### Invariant Core Design Principles
1. **Selection ≠ Navigation:** Selecting a pad, key zone, Sound, macro, or modulator targets that entity without hijacking the active UX take or workspace.
2. **One interaction grammar & honest engine telemetry:** Consistent control physics (drag, Shift-fine, unit/rational entry, reset), explicit editing scope/inheritance and update-timing cues (`Live` / `Next note` / `On prepare`), live reported latency visibility, honest capability gating, comprehensive fault logging, and reversible undo across all takes.
3. **Always playable:** Auditioning works at any window size via MIDI, visible QWERTY keyboard shortcuts, or a collapsible Playbar.
4. **Progressive disclosure & unrestricted altitude:** Primary musical controls stay immediate while deeper history stacks, modulation matrices, module graphs, YAML/script modules, custom Rust primitives (`D5`), and custom component UI code (`D8`) remain cleanly reachable—letting musicians and plugin developers choose whatever altitude they need without feeling locked into an artificial depth.
5. **Self-contained musical units:** Every Sound and Patch owns everything required for playback.
6. **Keyboard-first & MIDI-learnable navigation:** Every primary view switch, browser/hot-swap flow, and Sound/pad action is reachable via consistent keyboard shortcuts and learnable MIDI controls (including focus-following parameter banks) across every take.
7. **Text-first & hookable at every level:** Authored Patches, Presets, manifests, prep stacks, view layouts, defined/script modules, UI components, and Rust source stay clean, diffable structured text (`D10`), with explicit, typed, phase-honest hooks exposed wherever useful across musical, DSP, authoring, UI, and MCP layers (`D11`).

### Composable Surface Modules
- **Target / Play Selector:** Pad Grid (drums/hits) · KeyMap (pitched/multisample) · Instrument Tree (hierarchical overview)
- **Source Module:** Adapts to the selected Sound or input's source(s)—`Waveform / Loop / Slice Editor` for audio, `Synth / Drum-Voice Controls` for DanDrum defined modules, `Live Audio / Sidechain Input` for incoming host buses, or stacked/tabbed source strips for hybrids.
- **Variation Module:** Layers, Velocity Crossfade & Alternates
- **Tone & Motion Module:** Voice Strip (pitch, filter, amp, envelopes, voice policy) · Control-Signal Modulation Rack (including `Audio-to-Control` via `envelope_follower` + smoothing from any internal signal or external bus)
- **Mix Module:** Routing, Sends, Inserts & Bidirectional Named Buses (inputs, internal/external sidechain taps, and outputs—each accepting dropped FX presets/chains alongside individual voices/Sounds)
- **Header Telemetry Strip:** Voices active/limit, stereo output meter, live DSP CPU load & per-module attribution (`D15`), and live Patch latency readout (`ms` / samples) with per-module attribution breakdown on hover or click
- **Performance Module:** Auto-collapsing Macro Strip
- **Two-Tier Browsing Modules:** Inline Browser Drawer (light; drag sounds, samples, or FX presets onto voices, buses, or sends) · Modal Library Browser (deep)
- **Contextual Inspector:** Tracks the single currently focused entity (Sound, zone, control, macro, modulator, or module)
- **Diagnostics & Logging Modules:** Note-Path Diagnostic Inspector ("Why didn't that note play?") · Engine Activity & Fault Log Drawer (opt-in, filterable live engine activity and comprehensive structured fault logs with copy/export)
- **✨ Agent Launcher & MCP Bridge:** Unobtrusive contextual ✨ trigger available at any scope/altitude with a lightweight inline prompt popover launching the user's configured agent (`Codex`, `Claude`, `Antigravity / agy`, custom) bound to the live instance's local DanDrum MCP server

### Curated Workflow Takes (Same Live Patch Underneath)

| Take | Primary Focus | Composed Surface Modules |
|---|---|---|
| **Perform** | Play, automate, tweak presets | Macro Strip + Play Surface (Pads/Keys) + quick Preset/Sound switcher |
| **Beatmaking** | Fast kit assembly (synthesized, sampled, or hybrid), slicing, groove | Pad Grid (inline level/pan/mute/solo/choke) + adaptive Source strip (Waveform/Slice or Drum-Synth controls) + Tone strip + Inline Browser (samples, drum-synth voices & Sounds, with origin prev/next hot-swap) |
| **Instrument** | Expressive melodic & multisample building | KeyMap + Layers/Velocity Crossfade + Sample/Loop prep + Voice tone |
| **Sound Design** | Deep hybrid synthesis, FX processing, modulation & mixing | Full Source (including live audio/sidechain inputs) + Voice/FX Chain + Envelopes + Modulation Matrix + Inserts/Sends/Routing + Inspector (graduating toward the DanDrum module graph) |

Switching takes changes the lens over the **same live Patch**—no conversion, export, or lost edits.

---

## Resolved Design Decisions

- **D1 — Modularity boundaries & per-item layout memory:** Trigger uses **Curated Takes + Toggleable Drawers** (a fixed, predictable center layout per take with consistent toggleable left/right/bottom/detail drawers and bounded divider resizing, never free-form pane reparenting). Editor/view layout state (active take plus drawer visibility and sizes) is remembered **per item** (Patch or Sound) as non-audio view metadata so returning to an item restores the exact layout last used on it—while within an active session, selecting sibling pads or Sounds still obeys Principle 1 (Selection ≠ Navigation) without hijacking the current view.
- **D2 — Hybrid instruments across takes:** Each Group in a Patch declares a natural playing style (`Pad Bank` for Drums/Slices, `KeyMap` for Pitched instruments). `Beatmaking` focuses the Pad Grid on pad/slice groups with a compact group pill switcher; `Instrument` focuses the KeyMap on pitched groups with an optional **"Show all groups"** overlay so musicians can inspect and avoid MIDI key collisions across the entire Patch.
- **D3 — Container packaging & deduplication:** Every saved unit (**Patch** or standalone **Sound**) is a self-contained container with an internal `assets/` store indexed by content hash. Inside a Patch, shared audio (e.g., slices of one break or a shared IR) is stored once; saving or dragging out a standalone Sound packages its own copies of every asset it needs so it is 100% portable; dropping that Sound into another Patch deduplicates automatically by hash. Containers also package any custom Rust DSP (Rust source + portable sandboxed build) and custom component UI modules under content-addressed storage, enforcing an explicit trust gate before executing untrusted code on preview or load.
- **D4 — Browser split, composable filtering & instant synth preview:**
  - *Two-tier split + composable filtering:* The Inline Browser handles quick search, compact kind pills (`All | Synth | Sample | FX | Kits`), favourites/recents, origin-folder sibling stepping, and direct drag-and-drop; the Bitwig-style Modal / Hot-Swap Browser adds richer metadata, library curation, and context-scoped Hot-Swap (`Enter` commits, `Esc` reverts). Filtering supports combining musical role, character tags, source kind, and technical constraints (e.g., *low-latency + dark + pads*).
  - *Hybrid preview with latest-wins cancellation:* Saved Sound/Preset containers include an optional short auto-rendered preview clip for zero-latency scrolling; Hot-Swap mode and live MIDI/QWERTY play prepare and audition the real synth through the engine. Rapidly scrolling through items immediately cancels any in-flight preparation or rendering of the previous item so Trigger never builds up a preparation backlog.
- **D5 — Graduating to the DanDrum graph (4-altitude progressive Audio/DSP ladder):** Authors and plugin developers can select whatever altitude a Patch needs without artificial depth limits:
  - *Level 1 (Curated Musical Controls — Default Sound Design):* Curated signal chain (`Source → Filter → Amp → Inserts`) + Modulation Matrix + Mix/Routing.
  - *Level 2 (Opt-in Signal Flow / Module Graph):* Toggleable module/cable view showing real DanDrum modules, `poly` regions, named buses, and `feedback_delay` boundaries for custom module insertion or rewiring, with clean controls projected back to Level 1.
  - *Level 3 (YAML, Defined Modules & Script Modules):* Explicit "View / Edit YAML" escape hatch with live validation, reusable **defined modules**, and block-scheduled **script modules** for event/control policy logic; hand-authored wiring beyond curated projections is badged as **Custom Graph** so Trigger never silently overwrites it.
  - *Level 4 (Custom Rust DSP Primitives — eventual):* Write custom realtime-safe Rust primitives implementing DanDrum's port, latency, and `ParameterMetadata` contracts—packaged inside the Patch/Sound container as Rust source plus a portable sandboxed build (e.g., WASM/sandboxed DSP for instant cross-platform portability, with optional trusted local native compile for maximum performance) behind an explicit trust gate so untrusted containers open in safe inspect-only mode until trusted—validated off-audio, zero-allocation on the audio callback, automatically discovered by the engine, and immediately editable via `D8` Altitude 1 (or customized at Altitudes 2–4).
- **D6 — Instrument vs. Audio FX plugin modes & host sidechain UX:** Ship two thin plugin entrypoints over the same engine, UI, and Patch format—**Trigger** (Instrument) and **Trigger FX** (Audio Effect)—so DAWs allow inserting Trigger naturally on both MIDI/instrument tracks and audio/bus tracks. In Instrument mode, `main_in` stays out of the way unless a `Live Audio Input` source is added, while `Host Sidechain` sits alongside `Self` and `Internal Sound/Group/Send` in one unified tap picker for dynamics and smoothed `Audio-to-Control` (`envelope_follower`). In FX mode, Trigger opens directly in an `Audio In → FX / Mix → Out` view with input/output meters and wet/dry mix while retaining full hybrid/Sound Design capability and mutual Patch compatibility.
- **D7 — MIDI-learn scope & QWERTY collision policy:**
  - *Layered MIDI-learn scope:* A **Global Controller Profile** (persisting across all Patches) owns UI navigation (switch takes, prev/next pad/Sound/preset, browser/hot-swap scroll & confirm, mute/solo/bypass) and focus-following encoder banks (tracking Macros or the selected Sound's primary controls). **Patch-Owned Bindings** (saved inside the Patch) support optional song/patch-specific performance CC mappings, with clear conflict visibility if a Patch CC overlaps a Global mapping.
  - *Explicit QWERTY play toggle + modifier-protected navigation:* Primary keyboard navigation uses modifiers (`Ctrl/Cmd+1..4`, `Ctrl/Cmd+F`, `Ctrl/Cmd+Z`, arrows in lists, `Esc`, `Space` audition) so it never collides with playing notes; single-letter QWERTY note playing (`A W S E D F…`, `Z/X` octave) has a visible toggle that auto-suspends in text fields/modal browser and can be turned off easily in DAWs that already provide QWERTY-to-MIDI.
- **D8 — Progressive-altitude, code-first component UI framework (avoiding the no-code trap):** Rather than inventing a rigid JSON/YAML layout DSL that breaks down on real musical components, Trigger exposes a four-altitude, code-first modular UI framework mirroring DanDrum's audio ladder (`D5`):
  - *Altitude 1 (Zero UI code — metadata fallback):* Any primitive or defined module without a registered panel renders automatically from `ParameterMetadata` so nothing is ever uneditable.
  - *Altitude 2 (High-level domain widgets):* Compose familiar musical sub-panels (`EnvelopeCard`, `FilterStrip`, `WaveformCanvas`, `VoicePolicyStrip`, `MeterBar`, `BypassHeader`) that adapt automatically across compact (Beatmaking / Graph card) and full (Sound Design) densities.
  - *Altitude 3 (Mid-level pre-bound controls):* Place individual pre-bound controls (`Knob`, `Slider`, `Toggle`, `Segmented`, `Numeric`, `TapPicker`) by canonical parameter/port ID, inheriting consistent physics, unit entry, modulation rings, drag-to-modulate targets, timing/scope cues, undo/redo, Macros, MIDI learn, and capability gating for free.
  - *Altitude 4 (Low-level custom code when prudent):* Drop seamlessly into full type-checked UI code (custom SVG/canvas visualizers, bespoke editors, custom interaction) using the same design tokens and strict presentation-only boundary—never importing engine internals.
- **D9 — Bring-Your-Own-Agent (✨) launcher & full-parity DanDrum MCP server:** Rather than embedding a proprietary chat UI or locking Trigger to one LLM vendor, Trigger exposes an unobtrusive **✨** trigger at any entity or altitude with an optional quick inline prompt popover that launches the user's configured external agent (`Codex`, `Claude`, `Antigravity / agy`, or custom) attached to a local, session-authenticated **DanDrum MCP server**:
  - *Full human parity over one authority:* Anything a human can do to a Patch, the MCP server can do through the exact same validated, off-audio preparation, atomic Undo/Redo, A/B compare, and fault-logging boundary—so live audio is never broken and every edit is visible and reversible inside the running DAW instance.
  - *Closed-loop verification & instance scoping:* Alongside editing tools, the MCP exposes offline render/audition, audio analysis (spectral/loudness/onset), latency attribution, note-path diagnostics (`US-6.1`), and structured engine/fault logs (`US-6.2`–`US-6.3`), bound strictly to the triggering DAW instance and entity scope so multi-instance sessions never collide.
  - *AI bridges altitude without creating a black box:* AI can build at altitudes deeper than a musician is comfortable authoring directly (YAML graphs, defined/script modules, `D8` modular UIs, or eventual `D5` Level 4 Rust primitives inside the container, subject to the `D3` trust gate), while every artifact remains clean, standard, and directly editable by anyone who chooses to build or refine it themselves.
- **D10 — Text-first, diffable containers (binary only where data is binary):** Even at the highest authoring altitude, every authored definition inside a Patch or Sound container is stored as clean, human-readable, Git-friendly structured text (YAML for Patches, Presets, container manifests, prep history, modulation/routing, and view layout metadata; readable source for script modules, `D8` UI modules, and `D5` Level 4 Rust primitives). Only genuinely binary data—owned audio files (samples, loops, IRs, captured/frozen renders), optional cached preview audio clips (`D4`), and optional compiled sandboxed DSP artifacts (such as `.wasm` paired with canonical Rust source)—is stored as binary. Dropping between altitudes or collaborating with AI (`D9`) never requires format conversion.
- **D11 — Typed, phase-honest hooks at every level:** Trigger and DanDrum expose explicit, typed extension hooks wherever useful without forcing forks of core code, while strictly enforcing realtime safety:
  - *Musical / event hooks (block-scheduled, deterministic):* `on_note_on`, `on_note_off`, `on_cc` / expression, `on_variation_pick` (custom round-robin, articulations, keyswitches, choke, legato), `on_release_trigger`, and `on_transport` / bar cues via DanDrum's script-module boundary.
  - *Audio / DSP hooks (realtime-safe, zero-allocation):* Named signal tap and insert points (`pre/post filter`, `pre/post fader`, `voice/group/send` taps for FX or `envelope_follower`) plus Level 4 primitive lifecycle hooks (`prepare`, `reset`, `process_block`, `handle_event`).
  - *Authoring & session hooks (off-audio):* `on_import` / drop-mapping rules, `on_prepare` / custom validation, `on_save` / packaging (such as preview-clip generation), and `on_fault` / diagnostic listeners (`US-6.2`–`US-6.3`).
  - *UI, controller & MCP hooks (off-audio):* Selection/scope/Take changes, browser filter/metadata providers, custom value formatters/parsers, context-menu actions, controller-profile triggers (`D7`/`D8`), and local MCP event notifications (`D9`) so external agents react without polling. Failing hooks are isolated, logged with structured fault context, and never break audio or corrupt the Patch.
- **D12 — Container & schema versioning (forward/backward compatibility):** Every text-first container declares an explicit schema version; older containers migrate deterministically without silent sonic drift, and newer containers referencing unknown primitives or fields surface clear, structured diagnostics (`US-6.3`) without corrupting data.
- **D13 — Large-library memory, disk streaming & deduplicated pack storage:** Small and medium Sounds embed owned assets directly inside their container (`D3`). For multi-gigabyte sampled instruments, Trigger supports bounded RAM budgets and off-audio disk streaming, plus optional local content-addressed pack/cache deduplication across DAW projects with a one-click **"Consolidate all assets"** action when exporting a standalone portable container.
- **D14 — Deterministic offline & realtime rendering parity:** Reproducible seeded round-robin/random selection and sample-rate-independent preparation ensure live playback, Freeze/Auto-sample (`US-2.9`), DAW offline bounce, and MCP/AI verification renders (`D9`) remain sonically consistent.
- **D15 — DSP CPU attribution & graceful overload protection:** Alongside live latency attribution (`US-4.4`), Trigger surfaces per-Sound, per-FX, and per-custom-module (script / sandboxed WASM / Rust) CPU load visibility, backed by bounded voice stealing and overload/watchdog protection so a heavy or runaway module degrades safely, logs a structured fault (`US-6.3`), and never freezes the DAW.
- **D16 — Cross-platform & plugin-format parity:** Containers, Presets, and Global Controller Profiles (`D7`) use OS-independent normalized metadata and relative paths so they travel cleanly across Linux, macOS, and Windows and across CLAP, VST3, AU, and Standalone builds—with consistent middle-C convention, fractional sample-rate precision, and DPI scaling (`US-6.5`).
- **D17 — Optional GPU / heterogeneous compute acceleration (eventual):** Support optional GPU acceleration where it genuinely pays off—such as long partitioned convolution IR tails (hybrid low-latency CPU head + GPU tail), heavy spectral processing, offline auto-sampling/rendering (`US-2.9`), batch audio analysis, and sound matching—while keeping CPU execution canonical:
  - *Zero Patch lock-in:* Every Patch prepares and renders cleanly on CPU-only machines; GPU acceleration is a host execution preference, never a Patch requirement.
  - *Realtime safety & latency honesty:* GPU dispatch never blocks or allocates on the audio callback (using pre-allocated bounded queues), reports any added buffering latency truthfully through `US-4.4`, and falls back cleanly to CPU with a logged fault (`US-6.3`) if the GPU stalls or resets.

---

## Open Design Questions to Deepen Next

All initial architectural & UX design questions (D1–D17) are resolved above. Add new open questions here as implementation and prototyping surface them.
