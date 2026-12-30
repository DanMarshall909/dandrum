## ADDED Requirements

### Requirement: The playable TB-303 returns to a held key

The playable TB-303 SHALL slide back to the newest key still held when a newer one is released, and SHALL end with the last key.

#### Scenario: A tapped key returns to the held one

- **WHEN** a key is held while another is tapped, and is then released
- **THEN** the held note SHALL sound again after the tap, and the sound SHALL end 100 ms after its own release
