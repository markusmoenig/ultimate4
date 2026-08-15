# Ultimate4

Ultimate4 is a modern, portable client for *Ultima IV: Quest of the Avatar*. It initially targets the DOS release distributed by GOG and the Sega Master System (SMS) release, while keeping the architecture open to additional versions and platforms in the future.

Users provide data from a legally obtained copy of a supported release. Ultimate4 detects and validates the version, copies the required data into its internal storage, and uses it through a version-specific adapter. The project does not distribute copyrighted game assets.

## Goals

- Provide a convenient way to play supported versions of Ultima IV on modern systems.
- Preserve the recognizable rules, content, and presentation of each supported release.
- Do not fill gaps with invented UI, data, or mechanics. Incomplete behavior should remain
  visibly incomplete until it can be verified against the original release.
- Use one portable engine and a canonical internal game-state model.
- Allow users to switch between available presentations of the game where their game state can be represented faithfully.
- Make saved games interoperable between supported versions wherever practical.
- Keep platform integration, rendering, input, and game data sufficiently separated to support additional native frontends and game releases later.
- Document data formats and observed game behavior as part of the reverse-engineering work.

## Non-goals

- Ultimate4 is not a general-purpose DOS or console emulator.
- The project will not initially reproduce every hardware quirk or bug unless it affects recognizable game behavior or save compatibility.
- The first milestone will not support every Ultima IV release.
- The project will not ship original game binaries, artwork, music, maps, or other copyrighted assets.
- Enhanced graphics, rewritten content, and major gameplay changes are outside the initial scope. Optional enhancements may be considered later, but should remain distinct from faithful play modes.

## Compatibility Philosophy

Ultimate4 is a faithful reimplementation rather than a binary-level emulator. The engine should reproduce the important behavior of each release while allowing modern display, input, storage, and accessibility features.

The canonical game state is the center of the design. Version-specific adapters translate imported data, presentation details, rules, and saved games to and from that model. The engine must not assume that DOS, SMS, or any other particular release is the definitive representation of the game.

Some releases may contain mechanics, map data, story content, or state that cannot be represented by another release. Save interoperability therefore has levels:

1. Ultimate4 can always save and restore its own canonical state for a supported release.
2. Where formats are understood, Ultimate4 should import original saved games.
3. Ultimate4 should export original-format saved games only when the target format can represent the state safely and accurately.
4. Switching a running game to another release's presentation is offered only when conversion is well-defined. The user must be warned about any unavoidable loss before conversion.

The initial save-compatibility target should be clearly documented once the DOS and SMS formats and behavioral differences have been investigated.

## Architecture

The project is based on Rust, `pixels`, and `winit`. It is divided into four conceptual layers:

```text
Platform frontends
(winit/pixels, Swift/Metal, future targets)
                    |
              Stable engine API
                    |
       Canonical rules and game state
                    |
       Version adapters and imported data
(DOS, SMS, and additional releases in the future)
```

### Core engine

The core contains the canonical world state, gameplay rules, timing, input actions, and save system. It should not depend on a particular window system, graphics API, or source release.

The engine renders into a caller-provided pixel buffer. The rendering contract must specify at least:

- Width and height
- Row stride
- Pixel format and color space
- Buffer length
- Ownership and lifetime

The engine uses a fixed logical resolution appropriate to the active presentation. Scaling, aspect-ratio correction, fullscreen behavior, filtering, and final display are frontend responsibilities. Integer scaling should be available for crisp output.

### Platform frontends

The initial desktop frontend uses `winit` for windows and input and `pixels` for display. The public engine API should also be suitable for a C-compatible FFI so that an Xcode project can host the engine and provide a buffer backed by a Metal texture.

Frontends translate keyboard, controller, touch, or other platform events into semantic engine actions. They also provide file selection, preferences, storage locations, audio output, and other operating-system services.

### Version adapters

Each supported release has an adapter responsible for:

- Detecting compatible files and known revisions
- Validating imported data and reporting useful errors
- Reading maps, graphics, text, audio, rules, and other release-specific resources
- Translating release-specific behavior into the canonical model
- Importing and, where safe, exporting original saved games
- Describing capabilities and incompatibilities to the engine and user interface

Adapters should be registered through a common interface so that adding another Ultima IV release does not require redesigning the engine or user experience.

## User Experience

On first launch, the user is asked to select the files or installation directory for a supported Ultima IV release. Ultimate4 identifies the release and revision, explains any unsupported or missing files, and copies only the required data into application-managed storage.

Users can import more than one release and choose which installed version to play. A configuration screen may offer display, audio, input, scaling, and compatibility options before entering the game. Settings should make clear which options are global, frontend-specific, or tied to a particular release.

If the user switches versions or converts a saved game, Ultimate4 should preview compatibility limitations and retain the source save so the operation is recoverable.

## Reverse Engineering

Development requires investigation of the original releases, initially DOS and SMS. Existing public documentation and prior reverse-engineering work should be used where its licensing permits, particularly for the extensively studied DOS release. Remaining gaps can be filled by documenting data files, observing game behavior, comparing saves, and disassembling binaries when necessary.

Findings should be recorded as testable specifications rather than embedded only in implementation code. Behavioral tests and small reference fixtures should protect compatibility as new adapters are added.

## Initial Milestone

The first playable vertical slice focuses on one known DOS data revision:

1. Detect, validate, and import the user's game data.
2. Start a new game and load one world or town map.
3. Render the scene through the platform-independent pixel-buffer API.
4. Accept semantic movement and basic interaction input.
5. Save and reload the canonical game state.
6. Run through the desktop `winit`/`pixels` frontend.

After this slice is stable, development can expand DOS gameplay coverage, add the first SMS adapter, map differences between their game states, and implement safe conversion. Further releases and platform frontends can then be added through the same interfaces.

## Open Questions

- Which exact DOS revisions should be recognized initially?
- What behavioral differences should be preserved as release-specific rules rather than normalized?
- Which portions of DOS and SMS state can be converted without loss?
- Should original-format save export be an early feature or a later compatibility goal?
- How should presentation-specific resolutions, palettes, animation timing, audio, and input conventions be described by adapters?
- Which modern conveniences belong in faithful mode, and which should be optional enhancements?
