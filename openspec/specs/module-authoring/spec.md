## Purpose

Specify how defined modules are named and distinguished from built-in primitives.

## Requirements


### Requirement: Defined modules use module terminology, not composite terminology

The engine SHALL refer to a YAML-assembled graph building block (one declared via `module_definitions` and expanded into constituent primitives) as a **defined module**, distinguished from a **primitive/built-in module** by category, not by the term "composite." Internal identifiers, source files, comments, tests, documentation, and new spec prose SHALL use module terminology rather than composite terminology.

#### Scenario: Defined vs primitive modules are distinguished by category

- **WHEN** the module catalogue is inspected
- **THEN** each module SHALL be identifiable as either a built-in/primitive module or a defined module
- **AND** the distinction SHALL NOT rely on the term "composite"

#### Scenario: Public YAML terminology is unchanged

- **WHEN** a patch declares a defined module via `module_definitions` and references it by `type`
- **THEN** the existing `module_definitions` and `type` fields SHALL continue to work unchanged

### Requirement: The composite-to-module rename preserves behaviour

Renaming the internal composite concept to module terminology SHALL NOT change engine behaviour: rendered output, public YAML semantics, and FFI/ABI symbol contracts SHALL be identical before and after the rename.

#### Scenario: Rendered output is unchanged

- **WHEN** a patch containing a defined module is rendered before and after the rename
- **THEN** the rendered audio SHALL be byte-identical

#### Scenario: FFI symbols are unchanged

- **WHEN** the C functions the engine exports now are compared with the recorded inventory of them
- **THEN** every name, parameter and return type SHALL match, so a change has to be recorded on purpose
- **AND** the C++ header SHALL declare only exported functions, each with the exported number of parameters

### Requirement: An empty definition cannot replace a built-in module

A `module_definitions` entry without modules whose name is that of a built-in module SHALL be rejected with a structured diagnostic naming it. A definition with modules, or backed by a script, MAY use a built-in's name.

#### Scenario: Every built-in name is refused for an empty definition

- **WHEN** a patch defines a module without modules under the name of any built-in module, and uses it
- **THEN** loading SHALL fail with a diagnostic that names the definition, and SHALL NOT panic
