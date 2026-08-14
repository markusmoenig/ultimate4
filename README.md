# Ultimate4

Ultimate4 is an early-stage reimplementation of *Ultima IV: Quest of the Avatar* in Rust.
It uses data from a legally installed copy of the original game; proprietary game data is
not included in this repository.

## Vision

- **Cross-platform:** keep game state, rules, input, and software rendering independent of
  operating systems and graphics APIs. The current desktop frontend uses `winit` and
  `pixels`, but other frontends—including embedded targets—can be added.
- **Multiple releases:** support at least the **GOG DOS** and **Sega Master System** releases,
  while keeping the version set open-ended through separate data adapters instead of
  baking one release's formats into the game engine.
- **Universal saves:** provide a release-neutral save format that can move between
  platforms and supported game versions, with import and export for original save formats
  where possible.

## Implemented

- Platform-independent core engine and optional `pixels` desktop frontend
- Detection of the known English GOG DOS release as a game directory or macOS app bundle
- Authentic 320×200 EGA graphics, font, startup menu, and virtue questionnaire
- Import of `PARTY.NEW` and `PARTY.SAV` party state
- Terrain-aware overworld movement and all 16 directly enterable towns and castles
- City NPC placement, movement, collision, and keyword-based conversations
- Aspect-ratio-preserving, pixel-perfect desktop resizing

Combat, dungeons, internal location portals, audio, and universal save-file writing are not
implemented yet.

## Usage

Rust 1.96 or newer is required.

Launch the game with either a DOS game directory or a GOG macOS application bundle:

```sh
cargo run -p ultimate4-desktop -- --data <path>
```

For example:

```sh
cargo run -p ultimate4-desktop -- --data "/Applications/Ultima™ 4 Quest of the Avatar.app"
```

Inspect and validate an installation without opening a window:

```sh
cargo run -p ultimate4-desktop -- --inspect-data <path>
```

The complete command-line interface is:

| Arguments | Behavior |
| --- | --- |
| none | Opens the frontend without game data; the display remains black |
| `--data <path>` | Loads the installation and starts the game |
| `--inspect-data <path>` | Reports the detected layout, revision, files, and imported locations, then exits |

The desktop binary enables its optional `pixels` feature by default. The explicit equivalent
is:

```sh
cargo run -p ultimate4-desktop --features pixels -- --data <path>
```

### Controls

- Arrow keys: navigate menus, answer questions, choose a talk direction, or move
- WASD: move during gameplay
- Enter or Space: confirm a menu choice
- E or Enter: enter a town or castle while standing on its overworld tile
- T, followed by a direction: talk to an adjacent NPC
- Keyboard and Backspace: enter a name or conversation topic
- Escape: cancel the current interaction or return to the startup menu

Conversations recognize `name`, `look`, `job`, `health`, NPC-specific keywords, yes/no
answers, and `bye`.

## Development

The workspace contains:

- `ultimate4-core`: platform-independent game state, rules, input, and software rendering
- `ultimate4-dos`: DOS installation detection and data-format adapters
- `ultimate4-desktop`: optional `winit` + `pixels` frontend

Run the checks with:

```sh
cargo test --workspace --all-features
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --no-default-features
```

Reverse-engineered format documentation lives in `docs/formats`.
