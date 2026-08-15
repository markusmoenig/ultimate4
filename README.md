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
- Terrain-aware overworld movement, all 16 directly enterable towns and castles, and
  generic internal-map portals connecting Castle Britannia's two floors
- City NPC placement, movement, collision, and keyword-based conversations
- An early tactical-combat foundation using the original DOS `.CON` battlefields,
  move-count creature eras, party-limited encounter rolls, randomized monster HP,
  four-frame creature animation, and original combat focus presentation. Attack and
  creature-specific rules are still being verified against the original game
- Aspect-ratio-preserving, pixel-perfect desktop resizing

Creature-specific ranged attacks, poison, splitting/slime behavior, spellcasting and other
special abilities are not implemented yet. Flaming-oil fields, equipment switching,
treasure chests, virtue effects, ship/dungeon combat, and the original defeat-recovery
sequence also remain. Dungeons, audio, and universal save-file writing are not implemented.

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
- Enter or Space: confirm a menu choice; wait for the active party member during combat
- E or Enter: enter a town or castle, or use stairs while standing on a portal tile
- F, followed by a direction: attack during combat; equipped missile weapons fire along
  that row or column and halberds reach across one party member
- T, followed by a direction: talk to an adjacent NPC
- Keyboard and Backspace: enter a name or conversation topic
- Escape: cancel an attack, flee combat, cancel the current interaction, or return to the
  startup menu

During combat, each living member acts before the enemies take their round. Moving a
member beyond a battlefield edge retreats that member; retreating everyone disengages
the encounter.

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
