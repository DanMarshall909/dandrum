## ADDED Requirements

### Requirement: Native projection supports general kernel graphs and discovered capabilities

The native adapter and document compiler SHALL project multi-module voice definitions (including parallel sources), multiple `poly` regions, arbitrary declared named output buses, canonical scoped identities, template provenance, and unified capability/parameter metadata between the native session and Trigger. When a graph configuration or operation exceeds what the connected native consumer can currently compile or render, the adapter SHALL reject it with an explicit capability error and preserve the accepted session.

#### Scenario: Native projection round-trips multi-module and multi-bus kernel documents
- **WHEN** a native session exposes a valid kernel patch with multiple voice modules or an additional named output bus and canonical parameter metadata
- **THEN** the native adapter SHALL project its modules, scoped parameter descriptors, and named buses into Trigger and preserve non-edited kernel structure across round-trip compilation

#### Scenario: Unsupported graph mutation fails without simulated publication
- **WHEN** Trigger requests a structural edit, module addition, or bus operation that the connected native consumer does not support
- **THEN** the native adapter SHALL reject the request with a capability diagnostic and SHALL leave the accepted session, runtime, and undo history unchanged
