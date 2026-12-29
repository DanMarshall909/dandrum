## MODIFIED Requirements

### Requirement: Voice completion detection

A voice definition MAY expose a designated `done` output; when present, the poly node SHALL retire the voice when `done` signals completion. A control `done` output SHALL signal completion when any sample in the processing block is positive. When absent, the poly node SHALL retire a voice after gate release once its audio outputs remain below a documented silence threshold for a documented duration, counted in frames. Retired voices SHALL NOT contribute stale output to later blocks.

#### Scenario: Explicit done retires voice

- **WHEN** a voice definition signals its `done` output
- **THEN** the poly node SHALL retire that voice and make it available for reuse

#### Scenario: Control done pulse within a block retires voice

- **WHEN** a voice's control `done` output becomes positive after the first frame of a processing block
- **THEN** the poly node SHALL retire that voice after the block and make its slot available for the next note

#### Scenario: Silence tracking retires voice

- **WHEN** a voice without a `done` output receives gate release and its output stays below the silence threshold for the documented duration
- **THEN** the poly node SHALL retire that voice

#### Scenario: Blocks do not move the end of a voice

- **WHEN** a voice without a `done` output falls silent after its release, and blocks are split at any frame before the next note
- **THEN** the voice SHALL be free for that note from the same frame, whatever the split

#### Scenario: Retired voice output is clean

- **WHEN** a retired voice's instance is inspected in subsequent blocks
- **THEN** its buffers SHALL NOT contribute to the poly node's summed outputs
