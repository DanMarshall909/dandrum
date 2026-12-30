## ADDED Requirements

### Requirement: Decay carries on when its time changes

When `time_ms` of a `decay` changes while it falls, the envelope SHALL carry on from its current level at the new speed. It SHALL NOT jump, and a finished decay SHALL NOT start again.

#### Scenario: A changed time keeps the level

- **WHEN** a decay that is half over changes from 100 to 400 frames
- **THEN** its level SHALL stay on that frame, and 100 frames later the decay SHALL be three quarters over
