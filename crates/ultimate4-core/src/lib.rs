//! Platform-independent game state, input, and software rendering.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

/// Logical size used by the initial DOS desktop presentation.
pub const LOGICAL_WIDTH: u32 = 320;
pub const LOGICAL_HEIGHT: u32 = 200;

const BYTES_PER_PIXEL: usize = 4;
const WORLD_VIEW_TILES: u32 = 11;
const WORLD_VIEW_X: u32 = 8;
const WORLD_VIEW_Y: u32 = 8;
const FONT_GLYPH_WIDTH: u32 = 8;
const FONT_GLYPH_HEIGHT: u32 = 8;
const FONT_GLYPH_COUNT: usize = 256;
const STATS_X: u32 = 192;
const STATS_WIDTH: usize = 15;
const MESSAGE_Y: u32 = 96;
const MESSAGE_WIDTH: usize = 16;
const MESSAGE_LINES: usize = 12;

/// A semantic action understood by the game engine.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Action {
    MoveNorth,
    MoveSouth,
    MoveEast,
    MoveWest,
    Confirm,
    Attack,
    Talk,
    Cancel,
    Backspace,
    Text(char),
}

/// The currently visible high-level interface.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum UiMode {
    StartupMenu,
    NewGameName,
    NewGameSex,
    NewGameQuestions,
    #[default]
    Gameplay,
}

/// Cardinal movement directions used by terrain rules.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    West,
    North,
    East,
    South,
}

impl Direction {
    const fn index(self) -> usize {
        match self {
            Self::West => 0,
            Self::North => 1,
            Self::East => 2,
            Self::South => 3,
        }
    }
}

/// The party's current means of surface travel.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TransportMode {
    Foot,
    Horse,
    Ship,
    Balloon,
}

/// A party member's current health condition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PartyStatus {
    Good,
    Poisoned,
    Sleeping,
    Dead,
}

impl PartyStatus {
    const fn display_byte(self) -> u8 {
        match self {
            Self::Good => b'G',
            Self::Poisoned => b'P',
            Self::Sleeping => b'S',
            Self::Dead => b'D',
        }
    }
}

/// The information shown for one active party member.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PartyMemberSummary {
    pub name: String,
    pub hit_points: u16,
    pub status: PartyStatus,
    pub combat_tile: TileId,
    pub weapon_name: String,
    pub attack_damage: u16,
    pub attack_range: u32,
    pub attacks_through_party: bool,
}

/// Release-neutral data used by the always-visible gameplay status area.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PartyOverview {
    pub members: Vec<PartyMemberSummary>,
    pub food_hundredths: u32,
    pub gold: u16,
}

/// Starting values selected by the result of a release-specific new-game questionnaire.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewGameProfession {
    pub position: Position,
    pub hit_points: u16,
    pub combat_tile: TileId,
    pub weapon_name: String,
    pub attack_damage: u16,
    pub attack_range: u32,
    pub attacks_through_party: bool,
}

/// Imported text and starting values needed for a complete new-game flow.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NewGameContent {
    pub questions: Vec<String>,
    pub professions: [NewGameProfession; 8],
    pub food_hundredths: u32,
    pub gold: u16,
}

/// Imported full-screen DOS artwork used by startup and questionnaire screens.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UiGraphics {
    pub gameplay_frame: TileSet,
    pub menu: TileSet,
    pub abacus: TileSet,
    pub cards: [TileSet; 4],
}

/// Pixel layouts accepted by the software renderer.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PixelFormat {
    Rgba8,
}

/// A release-neutral identifier into the active presentation's tile set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TileId(pub u16);

/// Movement properties for one presentation tile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TileRule {
    walk_on: [bool; 4],
    walk_off: [bool; 4],
    sailable: bool,
    creature_walkable: bool,
}

impl TileRule {
    #[must_use]
    pub const fn walkable() -> Self {
        Self {
            walk_on: [true; 4],
            walk_off: [true; 4],
            sailable: false,
            creature_walkable: true,
        }
    }

    #[must_use]
    pub const fn blocked() -> Self {
        Self {
            walk_on: [false; 4],
            walk_off: [true; 4],
            sailable: false,
            creature_walkable: false,
        }
    }

    #[must_use]
    pub const fn with_sailable(mut self, sailable: bool) -> Self {
        self.sailable = sailable;
        self
    }

    #[must_use]
    pub const fn with_creature_walkable(mut self, creature_walkable: bool) -> Self {
        self.creature_walkable = creature_walkable;
        self
    }

    #[must_use]
    pub const fn block_walk_on(mut self, direction: Direction) -> Self {
        self.walk_on[direction.index()] = false;
        self
    }

    #[must_use]
    pub const fn block_walk_off(mut self, direction: Direction) -> Self {
        self.walk_off[direction.index()] = false;
        self
    }

    fn allows(self, destination: Self, direction: Direction, transport: TransportMode) -> bool {
        match transport {
            TransportMode::Foot => {
                self.walk_off[direction.index()] && destination.walk_on[direction.index()]
            }
            TransportMode::Horse => {
                self.walk_off[direction.index()]
                    && destination.walk_on[direction.index()]
                    && destination.creature_walkable
            }
            TransportMode::Ship => destination.sailable,
            TransportMode::Balloon => false,
        }
    }

    fn allows_person(self, destination: Self, direction: Direction) -> bool {
        self.walk_off[direction.index()]
            && destination.walk_on[direction.index()]
            && destination.creature_walkable
    }
}

/// Movement rules indexed by release-neutral tile identifier.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MovementRules {
    tiles: Vec<TileRule>,
}

impl MovementRules {
    /// Creates a non-empty movement rule table.
    ///
    /// # Errors
    ///
    /// Returns [`MovementRulesError`] if no tile rules are supplied.
    pub fn new(tiles: Vec<TileRule>) -> Result<Self, MovementRulesError> {
        if tiles.is_empty() {
            return Err(MovementRulesError::Empty);
        }
        Ok(Self { tiles })
    }

    fn get(&self, tile: TileId) -> Option<TileRule> {
        self.tiles.get(usize::from(tile.0)).copied()
    }

    fn len(&self) -> usize {
        self.tiles.len()
    }
}

/// Invalid movement-rule descriptions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MovementRulesError {
    Empty,
}

impl Display for MovementRulesError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => formatter.write_str("movement rules must describe at least one tile"),
        }
    }
}

impl Error for MovementRulesError {}

/// A location in a tile map.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    pub x: u32,
    pub y: u32,
}

/// Release-neutral identity of one bounded location or floor.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct LocationId(pub u16);

/// A connection from one tile in a bounded location to another location and tile.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocationPortal {
    pub position: Position,
    pub destination: LocationId,
    pub destination_position: Position,
}

/// Release-neutral tactical map and starting positions for one combat layout.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CombatMap {
    pub map: WorldMap,
    pub creature_starts: Vec<Position>,
    pub party_starts: Vec<Position>,
}

/// Adapter-provided creature and battlefield data for one surface encounter.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct EncounterDefinition {
    pub name: String,
    pub tile: TileId,
    pub surface_tiles: Vec<TileId>,
    pub minimum_moves: u32,
    pub creature_count: usize,
    pub hit_points: u16,
    pub combat_map: CombatMap,
}

/// A bounded location entered from the overworld or another location.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocationMap {
    pub id: LocationId,
    pub name: String,
    pub overworld_entrance: Option<Position>,
    pub start: Position,
    pub border_tile: TileId,
    pub map: WorldMap,
    pub people: Vec<LocationPerson>,
    pub portals: Vec<LocationPortal>,
}

/// A person placed on a bounded location map.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LocationPerson {
    pub tile: TileId,
    pub position: Position,
    pub movement: PersonMovement,
    pub dialogue: Option<PersonDialogue>,
}

/// How a person moves while the party takes turns in a bounded location.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PersonMovement {
    Fixed,
    Wander,
    FollowAvatar,
    AttackAvatar,
    Unknown(u8),
}

/// Imported, release-neutral conversation content for one person.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PersonDialogue {
    pub name: String,
    pub pronoun: String,
    pub description: String,
    pub job: String,
    pub health: String,
    pub topics: Vec<DialogueTopic>,
    pub follow_up: Option<DialogueTrigger>,
    pub question: String,
    pub yes: String,
    pub no: String,
}

/// One custom keyword and response in a person's conversation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DialogueTopic {
    pub keyword: String,
    pub response: String,
}

/// The response after which a person asks their yes/no question.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DialogueTrigger {
    Job,
    Health,
    Topic(usize),
}

/// A tile-major collection of tightly packed RGBA8 images.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TileSet {
    tile_width: u32,
    tile_height: u32,
    pixels: Vec<u8>,
    bytes_per_tile: usize,
}

impl TileSet {
    /// Creates a tile set from tile-major RGBA8 pixels.
    ///
    /// # Errors
    ///
    /// Returns [`TileSetError`] if either dimension is zero, dimensions overflow,
    /// or the data does not contain a whole, non-empty number of tiles.
    pub fn from_rgba8(
        tile_width: u32,
        tile_height: u32,
        pixels: Vec<u8>,
    ) -> Result<Self, TileSetError> {
        if tile_width == 0 || tile_height == 0 {
            return Err(TileSetError::ZeroDimension);
        }

        let bytes_per_tile = usize::try_from(tile_width)
            .ok()
            .and_then(|width| {
                usize::try_from(tile_height)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .and_then(|pixel_count| pixel_count.checked_mul(BYTES_PER_PIXEL))
            .ok_or(TileSetError::DimensionsTooLarge)?;

        if pixels.is_empty() || !pixels.len().is_multiple_of(bytes_per_tile) {
            return Err(TileSetError::InvalidDataLength {
                bytes_per_tile,
                actual: pixels.len(),
            });
        }

        Ok(Self {
            tile_width,
            tile_height,
            pixels,
            bytes_per_tile,
        })
    }

    #[must_use]
    pub fn tile_width(&self) -> u32 {
        self.tile_width
    }

    #[must_use]
    pub fn tile_height(&self) -> u32 {
        self.tile_height
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.pixels.len() / self.bytes_per_tile
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.pixels.is_empty()
    }

    /// Returns one RGBA pixel, or `None` for an invalid tile or coordinate.
    #[must_use]
    pub fn pixel(&self, tile: usize, x: u32, y: u32) -> Option<[u8; BYTES_PER_PIXEL]> {
        if tile >= self.len() || x >= self.tile_width || y >= self.tile_height {
            return None;
        }

        let tile_offset = tile.checked_mul(self.bytes_per_tile)?;
        let pixel_index = usize::try_from(y)
            .ok()?
            .checked_mul(usize::try_from(self.tile_width).ok()?)?
            .checked_add(usize::try_from(x).ok()?)?;
        let offset = tile_offset.checked_add(pixel_index.checked_mul(BYTES_PER_PIXEL)?)?;
        let end = offset.checked_add(BYTES_PER_PIXEL)?;
        self.pixels.get(offset..end)?.try_into().ok()
    }
}

/// Invalid tile-sheet descriptions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TileSetError {
    ZeroDimension,
    DimensionsTooLarge,
    InvalidDataLength {
        bytes_per_tile: usize,
        actual: usize,
    },
}

impl Display for TileSetError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDimension => formatter.write_str("tile dimensions must be non-zero"),
            Self::DimensionsTooLarge => formatter.write_str("tile dimensions are too large"),
            Self::InvalidDataLength {
                bytes_per_tile,
                actual,
            } => write!(
                formatter,
                "tile data contains {actual} bytes, which is not a positive multiple of {bytes_per_tile}"
            ),
        }
    }
}

impl Error for TileSetError {}

/// A 256-glyph, 8×8 RGBA bitmap font indexed by source character byte.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BitmapFont {
    glyphs: TileSet,
}

impl BitmapFont {
    /// Creates a font from glyph-major RGBA8 pixels.
    ///
    /// # Errors
    ///
    /// Returns [`BitmapFontError`] unless the data describes exactly 256 8×8 glyphs.
    pub fn from_rgba8(pixels: Vec<u8>) -> Result<Self, BitmapFontError> {
        let glyphs = TileSet::from_rgba8(FONT_GLYPH_WIDTH, FONT_GLYPH_HEIGHT, pixels)
            .map_err(BitmapFontError::InvalidTileSet)?;
        if glyphs.len() != FONT_GLYPH_COUNT {
            return Err(BitmapFontError::InvalidGlyphCount {
                expected: FONT_GLYPH_COUNT,
                actual: glyphs.len(),
            });
        }
        Ok(Self { glyphs })
    }

    #[must_use]
    pub const fn glyph_width(&self) -> u32 {
        FONT_GLYPH_WIDTH
    }

    #[must_use]
    pub const fn glyph_height(&self) -> u32 {
        FONT_GLYPH_HEIGHT
    }

    #[must_use]
    pub const fn len(&self) -> usize {
        FONT_GLYPH_COUNT
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        false
    }
}

/// Invalid bitmap-font descriptions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BitmapFontError {
    InvalidTileSet(TileSetError),
    InvalidGlyphCount { expected: usize, actual: usize },
}

impl Display for BitmapFontError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTileSet(source) => write!(formatter, "invalid font pixels: {source}"),
            Self::InvalidGlyphCount { expected, actual } => write!(
                formatter,
                "font contains {actual} glyphs; expected exactly {expected}"
            ),
        }
    }
}

impl Error for BitmapFontError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidTileSet(source) => Some(source),
            Self::InvalidGlyphCount { .. } => None,
        }
    }
}

/// A canonical, row-major, wrapping tile map.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WorldMap {
    width: u32,
    height: u32,
    tiles: Vec<TileId>,
}

impl WorldMap {
    /// Creates a row-major map.
    ///
    /// # Errors
    ///
    /// Returns [`WorldMapError`] for zero or overflowing dimensions, or if the tile
    /// count does not exactly match `width * height`.
    pub fn new(width: u32, height: u32, tiles: Vec<TileId>) -> Result<Self, WorldMapError> {
        if width == 0 || height == 0 {
            return Err(WorldMapError::ZeroDimension);
        }
        let expected = usize::try_from(width)
            .ok()
            .and_then(|width| {
                usize::try_from(height)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .ok_or(WorldMapError::DimensionsTooLarge)?;
        if tiles.len() != expected {
            return Err(WorldMapError::InvalidTileCount {
                expected,
                actual: tiles.len(),
            });
        }
        Ok(Self {
            width,
            height,
            tiles,
        })
    }

    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Looks up a tile with both axes wrapped around the map edges.
    #[must_use]
    pub fn tile_wrapped(&self, x: i64, y: i64) -> TileId {
        let wrapped_x = x.rem_euclid(i64::from(self.width));
        let wrapped_y = y.rem_euclid(i64::from(self.height));
        let wrapped_x = usize::try_from(wrapped_x).unwrap_or_default();
        let wrapped_y = usize::try_from(wrapped_y).unwrap_or_default();
        let width = usize::try_from(self.width).unwrap_or_default();
        let index = wrapped_y * width + wrapped_x;
        self.tiles[index]
    }

    /// Looks up a tile without wrapping at the map edges.
    #[must_use]
    pub fn tile(&self, x: u32, y: u32) -> Option<TileId> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let width = usize::try_from(self.width).ok()?;
        let index = usize::try_from(y).ok()?.checked_mul(width)? + usize::try_from(x).ok()?;
        self.tiles.get(index).copied()
    }

    fn maximum_tile_id(&self) -> TileId {
        self.tiles
            .iter()
            .copied()
            .max_by_key(|tile| tile.0)
            .unwrap_or(TileId(0))
    }
}

/// Invalid world-map descriptions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WorldMapError {
    ZeroDimension,
    DimensionsTooLarge,
    InvalidTileCount { expected: usize, actual: usize },
}

impl Display for WorldMapError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroDimension => formatter.write_str("world-map dimensions must be non-zero"),
            Self::DimensionsTooLarge => formatter.write_str("world-map dimensions are too large"),
            Self::InvalidTileCount { expected, actual } => write!(
                formatter,
                "world map contains {actual} tiles; expected exactly {expected}"
            ),
        }
    }
}

impl Error for WorldMapError {}

/// A caller-owned target for software rendering.
#[derive(Debug)]
pub struct Framebuffer<'a> {
    pixels: &'a mut [u8],
    width: u32,
    height: u32,
    stride: usize,
    format: PixelFormat,
}

impl<'a> Framebuffer<'a> {
    /// Validates and wraps a caller-owned pixel buffer.
    ///
    /// `stride` is measured in bytes and may be larger than one tightly packed row.
    ///
    /// # Errors
    ///
    /// Returns [`RenderError`] when the dimensions overflow the host's address space,
    /// the stride is too small, or the provided slice cannot contain the described image.
    pub fn new(
        pixels: &'a mut [u8],
        width: u32,
        height: u32,
        stride: usize,
        format: PixelFormat,
    ) -> Result<Self, RenderError> {
        let minimum_stride = usize::try_from(width)
            .ok()
            .and_then(|width| width.checked_mul(BYTES_PER_PIXEL))
            .ok_or(RenderError::DimensionsTooLarge)?;

        if stride < minimum_stride {
            return Err(RenderError::StrideTooSmall {
                minimum: minimum_stride,
                actual: stride,
            });
        }

        let required_len = usize::try_from(height)
            .ok()
            .and_then(|height| stride.checked_mul(height))
            .ok_or(RenderError::DimensionsTooLarge)?;

        if pixels.len() < required_len {
            return Err(RenderError::BufferTooSmall {
                required: required_len,
                actual: pixels.len(),
            });
        }

        Ok(Self {
            pixels,
            width,
            height,
            stride,
            format,
        })
    }

    fn clear(&mut self, color: [u8; BYTES_PER_PIXEL]) {
        for y in 0..self.height {
            for x in 0..self.width {
                self.set_pixel(x, y, color);
            }
        }
    }

    fn set_pixel(&mut self, x: u32, y: u32, color: [u8; BYTES_PER_PIXEL]) {
        if x >= self.width || y >= self.height {
            return;
        }

        let offset = usize::try_from(y).expect("u32 fits in usize") * self.stride
            + usize::try_from(x).expect("u32 fits in usize") * BYTES_PER_PIXEL;
        self.pixels[offset..offset + BYTES_PER_PIXEL].copy_from_slice(&color);
    }

    fn invert_rectangle(&mut self, x: u32, y: u32, width: u32, height: u32) {
        for pixel_y in y..y.saturating_add(height).min(self.height) {
            for pixel_x in x..x.saturating_add(width).min(self.width) {
                let offset = usize::try_from(pixel_y).expect("u32 fits in usize") * self.stride
                    + usize::try_from(pixel_x).expect("u32 fits in usize") * BYTES_PER_PIXEL;
                for component in &mut self.pixels[offset..offset + 3] {
                    *component = 255 - *component;
                }
            }
        }
    }

    fn draw_tile(&mut self, tiles: &TileSet, tile: TileId, destination_x: u32, destination_y: u32) {
        for y in 0..tiles.tile_height() {
            for x in 0..tiles.tile_width() {
                if let Some(color) = tiles.pixel(usize::from(tile.0), x, y) {
                    self.set_pixel(destination_x + x, destination_y + y, color);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_tile_subrect(
        &mut self,
        tiles: &TileSet,
        tile: TileId,
        source_x: u32,
        source_y: u32,
        width: u32,
        height: u32,
        destination_x: u32,
        destination_y: u32,
    ) {
        for y in 0..height {
            for x in 0..width {
                if let Some(color) = tiles.pixel(
                    usize::from(tile.0),
                    source_x.saturating_add(x),
                    source_y.saturating_add(y),
                ) {
                    self.set_pixel(destination_x + x, destination_y + y, color);
                }
            }
        }
    }

    fn draw_glyph(&mut self, font: &BitmapFont, glyph: u8, x: u32, y: u32) {
        self.draw_tile(&font.glyphs, TileId(u16::from(glyph)), x, y);
    }

    fn draw_text(&mut self, font: &BitmapFont, text: &[u8], x: u32, y: u32, width: usize) {
        for (column, glyph) in text.iter().copied().take(width).enumerate() {
            let destination_x =
                x + u32::try_from(column).expect("text column fits in u32") * font.glyph_width();
            self.draw_glyph(font, glyph, destination_x, y);
        }
    }
}

/// Errors caused by an invalid framebuffer description.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RenderError {
    DimensionsTooLarge,
    StrideTooSmall { minimum: usize, actual: usize },
    BufferTooSmall { required: usize, actual: usize },
}

impl Display for RenderError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::DimensionsTooLarge => write!(formatter, "framebuffer dimensions are too large"),
            Self::StrideTooSmall { minimum, actual } => write!(
                formatter,
                "framebuffer stride is {actual} bytes; at least {minimum} bytes are required"
            ),
            Self::BufferTooSmall { required, actual } => write!(
                formatter,
                "framebuffer contains {actual} bytes; at least {required} bytes are required"
            ),
        }
    }
}

impl Error for RenderError {}

/// Failures while installing imported world data into the engine.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadWorldError {
    WorldUnavailable,
    DuplicateLocationId(LocationId),
    PositionOutsideMap { position: Position },
    MissingTile { tile: TileId, tile_count: usize },
    MissingMovementRule { tile: TileId, rule_count: usize },
}

impl Display for LoadWorldError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WorldUnavailable => formatter.write_str("the overworld must be loaded first"),
            Self::DuplicateLocationId(id) => {
                write!(formatter, "location ID {} is already installed", id.0)
            }
            Self::PositionOutsideMap { position } => write!(
                formatter,
                "initial position ({}, {}) lies outside the world map",
                position.x, position.y
            ),
            Self::MissingTile { tile, tile_count } => write!(
                formatter,
                "world references tile {}, but the presentation contains {tile_count} tiles",
                tile.0
            ),
            Self::MissingMovementRule { tile, rule_count } => write!(
                formatter,
                "world references tile {}, but only {rule_count} movement rules are defined",
                tile.0
            ),
        }
    }
}

impl Error for LoadWorldError {}

#[derive(Clone, Debug, Eq, PartialEq)]
struct LoadedWorld {
    tiles: TileSet,
    map: WorldMap,
    position: Position,
    avatar_tile: TileId,
    transport: TransportMode,
    movement_rules: MovementRules,
    locations: Vec<LocationMap>,
    active_location: Option<ActiveLocation>,
    encounters: Vec<EncounterDefinition>,
    surface_creatures: Vec<SurfaceCreature>,
    combat: Option<CombatState>,
    moves: u32,
    npc_random_state: u64,
    animation_random_state: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct SurfaceCreature {
    encounter_index: usize,
    position: Position,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CombatEnemy {
    position: Position,
    hit_points: u16,
    frame: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct CombatPartyMember {
    member_index: usize,
    position: Position,
    retreated: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct CombatState {
    encounter_index: usize,
    surface_position: Position,
    party_members: Vec<CombatPartyMember>,
    active_party_slot: usize,
    enemies: Vec<CombatEnemy>,
    awaiting_attack_direction: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ActiveLocation {
    index: usize,
    position: Position,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum InteractionState {
    TalkDirection,
    Conversation(ConversationState),
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct ConversationState {
    location_index: usize,
    person_index: usize,
    stage: ConversationStage,
    input: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ConversationStage {
    Interest,
    YesNo,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct GameplayUi {
    font: BitmapFont,
    graphics: Option<UiGraphics>,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
struct UiState {
    mode: UiMode,
    menu_selection: usize,
    name: String,
    sex_selection: usize,
    question_tree: [usize; 15],
    question_round: usize,
    answer_selection: usize,
    selected_virtues: [usize; 7],
    rejected_virtues: [usize; 7],
    new_game: Option<NewGameContent>,
    notice: String,
}

/// The observable result of applying an engine action.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ActionOutcome {
    Ignored,
    UiChanged,
    QuitRequested,
    Moved { from: Position, to: Position },
    Blocked { destination: Position, tile: TileId },
    EnteredLocation,
    TraversedPortal,
    ExitedLocation,
    Talked,
    CombatStarted,
    Attacked,
    CombatWon,
    Retreated,
    FledCombat,
    PartyDefeated,
}

/// Minimal canonical world state and renderer.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Engine {
    world: Option<LoadedWorld>,
    party: PartyOverview,
    ui: Option<GameplayUi>,
    ui_state: UiState,
    messages: Vec<String>,
    interaction: Option<InteractionState>,
}

impl Engine {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Installs an imported world and its presentation assets.
    ///
    /// # Errors
    ///
    /// Returns [`LoadWorldError`] if the position is outside the map, the map/avatar
    /// references a tile absent from the supplied presentation, or the map references
    /// a tile without a movement rule.
    pub fn load_world(
        &mut self,
        tiles: TileSet,
        map: WorldMap,
        position: Position,
        avatar_tile: TileId,
        transport: TransportMode,
        movement_rules: MovementRules,
    ) -> Result<(), LoadWorldError> {
        if position.x >= map.width() || position.y >= map.height() {
            return Err(LoadWorldError::PositionOutsideMap { position });
        }
        let maximum_tile = map.maximum_tile_id().0.max(avatar_tile.0);
        if usize::from(maximum_tile) >= tiles.len() {
            return Err(LoadWorldError::MissingTile {
                tile: TileId(maximum_tile),
                tile_count: tiles.len(),
            });
        }
        if usize::from(map.maximum_tile_id().0) >= movement_rules.len() {
            return Err(LoadWorldError::MissingMovementRule {
                tile: map.maximum_tile_id(),
                rule_count: movement_rules.len(),
            });
        }
        self.world = Some(LoadedWorld {
            tiles,
            map,
            position,
            avatar_tile,
            transport,
            movement_rules,
            locations: Vec::new(),
            active_location: None,
            encounters: Vec::new(),
            surface_creatures: Vec::new(),
            combat: None,
            moves: 0,
            npc_random_state: 0x4d59_5df4_d0f3_3173,
            animation_random_state: 0x91e1_0da5_c79e_7b1d,
        });
        Ok(())
    }

    #[must_use]
    pub fn position(&self) -> Option<Position> {
        self.world.as_ref().map(|world| {
            world
                .active_location
                .map_or(world.position, |location| location.position)
        })
    }

    /// Installs a bounded location that can be entered from the overworld or a portal.
    ///
    /// # Errors
    ///
    /// Returns [`LoadWorldError`] if the overworld is unavailable, the ID is already in
    /// use, an endpoint is outside its map, or presentation data is unavailable.
    pub fn install_location(&mut self, location: LocationMap) -> Result<(), LoadWorldError> {
        let Some(world) = &mut self.world else {
            return Err(LoadWorldError::WorldUnavailable);
        };
        if world
            .locations
            .iter()
            .any(|installed| installed.id == location.id)
        {
            return Err(LoadWorldError::DuplicateLocationId(location.id));
        }
        if let Some(entrance) = location.overworld_entrance
            && (entrance.x >= world.map.width() || entrance.y >= world.map.height())
        {
            return Err(LoadWorldError::PositionOutsideMap { position: entrance });
        }
        if location.start.x >= location.map.width() || location.start.y >= location.map.height() {
            return Err(LoadWorldError::PositionOutsideMap {
                position: location.start,
            });
        }
        if let Some(person) = location.people.iter().find(|person| {
            location
                .map
                .tile(person.position.x, person.position.y)
                .is_none()
        }) {
            return Err(LoadWorldError::PositionOutsideMap {
                position: person.position,
            });
        }
        if let Some(portal) = location.portals.iter().find(|portal| {
            location
                .map
                .tile(portal.position.x, portal.position.y)
                .is_none()
        }) {
            return Err(LoadWorldError::PositionOutsideMap {
                position: portal.position,
            });
        }
        let maximum_person_tile = location
            .people
            .iter()
            .map(|person| person.tile.0)
            .max()
            .unwrap_or_default();
        let maximum_tile = location
            .map
            .maximum_tile_id()
            .0
            .max(location.border_tile.0)
            .max(maximum_person_tile);
        if usize::from(maximum_tile) >= world.tiles.len() {
            return Err(LoadWorldError::MissingTile {
                tile: TileId(maximum_tile),
                tile_count: world.tiles.len(),
            });
        }
        if usize::from(location.map.maximum_tile_id().0) >= world.movement_rules.len() {
            return Err(LoadWorldError::MissingMovementRule {
                tile: location.map.maximum_tile_id(),
                rule_count: world.movement_rules.len(),
            });
        }
        world.locations.push(location);
        Ok(())
    }

    /// Installs the imported canonical move counter used by release rules.
    ///
    /// # Errors
    ///
    /// Returns [`LoadWorldError::WorldUnavailable`] before a world is loaded.
    pub fn set_move_count(&mut self, moves: u32) -> Result<(), LoadWorldError> {
        let Some(world) = &mut self.world else {
            return Err(LoadWorldError::WorldUnavailable);
        };
        world.moves = moves;
        Ok(())
    }

    /// Installs adapter-provided creature and tactical-map data.
    ///
    /// # Errors
    ///
    /// Returns [`LoadWorldError`] if the overworld is unavailable or encounter data
    /// references a missing tile, movement rule, or out-of-bounds starting position.
    pub fn install_encounter(
        &mut self,
        encounter: EncounterDefinition,
    ) -> Result<(), LoadWorldError> {
        let Some(world) = &mut self.world else {
            return Err(LoadWorldError::WorldUnavailable);
        };
        let maximum_creature_frame = encounter.tile.0.saturating_add(3);
        let maximum_tile = encounter
            .combat_map
            .map
            .maximum_tile_id()
            .0
            .max(maximum_creature_frame)
            .max(
                encounter
                    .surface_tiles
                    .iter()
                    .map(|tile| tile.0)
                    .max()
                    .unwrap_or_default(),
            );
        if usize::from(maximum_tile) >= world.tiles.len() {
            return Err(LoadWorldError::MissingTile {
                tile: TileId(maximum_tile),
                tile_count: world.tiles.len(),
            });
        }
        let maximum_rule_tile = encounter
            .surface_tiles
            .iter()
            .map(|tile| tile.0)
            .max()
            .unwrap_or_default()
            .max(encounter.combat_map.map.maximum_tile_id().0);
        if usize::from(maximum_rule_tile) >= world.movement_rules.len() {
            return Err(LoadWorldError::MissingMovementRule {
                tile: TileId(maximum_rule_tile),
                rule_count: world.movement_rules.len(),
            });
        }
        if let Some(position) = encounter
            .combat_map
            .creature_starts
            .iter()
            .chain(&encounter.combat_map.party_starts)
            .find(|position| {
                encounter
                    .combat_map
                    .map
                    .tile(position.x, position.y)
                    .is_none()
            })
            .copied()
        {
            return Err(LoadWorldError::PositionOutsideMap { position });
        }
        world.encounters.push(encounter);
        Ok(())
    }

    /// Returns whether the party is currently on a tactical combat map.
    #[must_use]
    pub fn in_combat(&self) -> bool {
        self.world
            .as_ref()
            .is_some_and(|world| world.combat.is_some())
    }

    /// Installs the imported bitmap font and party overview used by the gameplay UI.
    pub fn install_gameplay_ui(&mut self, font: BitmapFont, party: PartyOverview) {
        self.ui_state.mode = UiMode::StartupMenu;
        self.ui_state.menu_selection = usize::from(party.members.is_empty());
        self.party = party;
        self.ui = Some(GameplayUi {
            font,
            graphics: None,
        });
    }

    /// Installs release-specific artwork for the startup and questionnaire screens.
    pub fn install_ui_graphics(&mut self, graphics: UiGraphics) {
        if let Some(ui) = &mut self.ui {
            ui.graphics = Some(graphics);
        }
    }

    /// Installs release-specific questions and profession starting values.
    pub fn install_new_game_content(&mut self, content: NewGameContent) {
        self.ui_state.new_game = Some(content);
    }

    #[must_use]
    pub const fn ui_mode(&self) -> UiMode {
        self.ui_state.mode
    }

    /// Returns whether normal character keys currently feed a text-entry field.
    #[must_use]
    pub fn accepts_text_input(&self) -> bool {
        self.ui_state.mode == UiMode::NewGameName
            || matches!(self.interaction, Some(InteractionState::Conversation(_)))
    }

    /// Returns the current command and outcome lines, oldest first.
    #[must_use]
    pub fn messages(&self) -> &[String] {
        &self.messages
    }

    /// Returns the canonical party resources and visible member state.
    #[must_use]
    pub const fn party(&self) -> &PartyOverview {
        &self.party
    }

    /// Advances presentation animation without advancing gameplay state.
    ///
    /// Frontends can call this at four ticks per second. The return value reports
    /// whether a visible frame changed and therefore needs repainting.
    pub fn advance_animation(&mut self) -> bool {
        let Some(world) = &mut self.world else {
            return false;
        };
        let Some(combat) = &mut world.combat else {
            return false;
        };
        let mut changed = false;
        for enemy in &mut combat.enemies {
            if next_npc_random(&mut world.animation_random_state, 100) < 50 {
                enemy.frame = (enemy.frame + 1) % 4;
                changed = true;
            }
        }
        changed
    }

    /// Advances the canonical state in response to a semantic input action.
    pub fn update(&mut self, action: Action) -> ActionOutcome {
        if self.ui.is_some() && self.ui_state.mode != UiMode::Gameplay {
            return self.update_interface(action);
        }
        if self
            .world
            .as_ref()
            .is_some_and(|world| world.combat.is_some())
        {
            return self.update_combat(action);
        }
        if self.interaction.is_some() {
            return self.update_interaction(action);
        }

        let (command, direction) = match action {
            Action::MoveNorth => ("North", Direction::North),
            Action::MoveSouth => ("South", Direction::South),
            Action::MoveEast => ("East", Direction::East),
            Action::MoveWest => ("West", Direction::West),
            Action::Confirm => {
                self.push_message("Enter");
                let outcome = self
                    .world
                    .as_mut()
                    .map_or(ActionOutcome::Ignored, enter_or_traverse_location);
                if matches!(
                    outcome,
                    ActionOutcome::EnteredLocation | ActionOutcome::TraversedPortal
                ) {
                    let name = self
                        .world
                        .as_ref()
                        .and_then(active_location_name)
                        .map(str::to_owned);
                    if let Some(name) = name {
                        self.push_message(&name);
                    }
                } else {
                    self.push_message("Nothing here!");
                }
                return outcome;
            }
            Action::Talk => {
                self.push_message("Talk");
                if self
                    .world
                    .as_ref()
                    .is_some_and(|world| world.active_location.is_some())
                {
                    self.push_message("Direction?");
                    self.interaction = Some(InteractionState::TalkDirection);
                    return ActionOutcome::Talked;
                }
                self.push_message("No one here!");
                return ActionOutcome::Ignored;
            }
            Action::Attack => {
                self.push_message("Attack");
                self.push_message("No enemy here!");
                return ActionOutcome::Ignored;
            }
            Action::Cancel => {
                if self.ui.is_some() {
                    self.ui_state.mode = UiMode::StartupMenu;
                    return ActionOutcome::UiChanged;
                }
                return ActionOutcome::Ignored;
            }
            Action::Backspace | Action::Text(_) => return ActionOutcome::Ignored,
        };

        let (outcome, combat_started) =
            self.world
                .as_mut()
                .map_or((ActionOutcome::Ignored, false), |world| {
                    let outcome = move_party(world, direction);
                    if world.active_location.is_some() {
                        advance_location_people(world);
                    }
                    let combat_started =
                        world.active_location.is_none() && advance_surface(world, &self.party);
                    (outcome, combat_started)
                });
        self.push_message(command);
        if combat_started {
            self.announce_combat();
            return ActionOutcome::CombatStarted;
        }
        match outcome {
            ActionOutcome::Blocked { .. } => self.push_message("Blocked!"),
            ActionOutcome::ExitedLocation => self.push_message("Leaving..."),
            _ => {}
        }
        outcome
    }

    fn announce_combat(&mut self) {
        self.push_message("**** COMBAT ****");
        if let Some((name, weapon)) = self
            .world
            .as_ref()
            .and_then(|world| active_combat_member(world, &self.party))
            .map(|member| (member.name.clone(), member.weapon_name.clone()))
        {
            self.push_message(&format!("{name} with {weapon}"));
        }
    }

    fn update_combat(&mut self, action: Action) -> ActionOutcome {
        let mut messages = Vec::new();
        let outcome = self.world.as_mut().map_or(ActionOutcome::Ignored, |world| {
            update_combat_world(world, &mut self.party, action, &mut messages)
        });
        if outcome == ActionOutcome::PartyDefeated && self.ui.is_some() {
            self.ui_state.mode = UiMode::StartupMenu;
            self.ui_state.menu_selection = 1;
            "Party defeated. Initiate a new game.".clone_into(&mut self.ui_state.notice);
        }
        for message in messages {
            self.push_message(&message);
        }
        outcome
    }

    /// Draws imported game data into a validated caller-owned framebuffer.
    ///
    /// Areas for game UI that have not yet been implemented remain black. If no game
    /// data is loaded, the entire target remains black.
    ///
    /// # Errors
    ///
    /// Rendering is currently infallible after [`Framebuffer::new`] validates the target.
    pub fn render(&self, target: &mut Framebuffer<'_>) -> Result<(), RenderError> {
        debug_assert_eq!(target.format, PixelFormat::Rgba8);
        target.clear([0, 0, 0, 255]);

        if let Some(ui) = &self.ui {
            if self.ui_state.mode == UiMode::Gameplay {
                let viewport_origin = if let Some(graphics) = &ui.graphics {
                    target.draw_tile(&graphics.gameplay_frame, TileId(0), 0, 0);
                    (WORLD_VIEW_X, WORLD_VIEW_Y)
                } else {
                    (0, 0)
                };
                if let Some(world) = &self.world {
                    render_active_map(
                        target,
                        world,
                        &self.party,
                        viewport_origin.0,
                        viewport_origin.1,
                    );
                }
                let input = match &self.interaction {
                    Some(InteractionState::Conversation(conversation)) => {
                        Some(conversation.input.as_str())
                    }
                    Some(InteractionState::TalkDirection) | None => None,
                };
                let active_member = self.world.as_ref().and_then(|world| {
                    let combat = world.combat.as_ref()?;
                    Some(
                        combat
                            .party_members
                            .get(combat.active_party_slot)?
                            .member_index,
                    )
                });
                render_gameplay_ui(
                    target,
                    ui,
                    &self.party,
                    active_member,
                    &self.messages,
                    input,
                );
            } else {
                render_interface(target, ui, &self.party, &self.ui_state);
            }
        } else if let Some(world) = &self.world {
            render_active_map(target, world, &self.party, 0, 0);
        }
        Ok(())
    }

    fn push_message(&mut self, message: &str) {
        self.messages.extend(wrap_message(message, MESSAGE_WIDTH));
        let excess = self.messages.len().saturating_sub(MESSAGE_LINES);
        if excess > 0 {
            self.messages.drain(..excess);
        }
    }

    fn update_interaction(&mut self, action: Action) -> ActionOutcome {
        if matches!(self.interaction, Some(InteractionState::TalkDirection)) {
            if let Some(direction) = action_direction(action) {
                return self.begin_conversation(direction);
            }
            if action == Action::Cancel {
                self.interaction = None;
                return ActionOutcome::UiChanged;
            }
            return ActionOutcome::Ignored;
        }

        match action {
            Action::Text(character) if character.is_ascii_graphic() || character == ' ' => {
                if let Some(InteractionState::Conversation(conversation)) = &mut self.interaction
                    && conversation.input.len() < MESSAGE_WIDTH
                {
                    conversation.input.push(character);
                    return ActionOutcome::UiChanged;
                }
                ActionOutcome::Ignored
            }
            Action::Backspace => {
                if let Some(InteractionState::Conversation(conversation)) = &mut self.interaction {
                    conversation.input.pop();
                }
                ActionOutcome::UiChanged
            }
            Action::Confirm => self.submit_conversation_input(),
            Action::Cancel => {
                self.interaction = None;
                self.push_message("Bye.");
                ActionOutcome::UiChanged
            }
            Action::MoveNorth
            | Action::MoveSouth
            | Action::MoveEast
            | Action::MoveWest
            | Action::Attack
            | Action::Talk
            | Action::Text(_) => ActionOutcome::Ignored,
        }
    }

    fn begin_conversation(&mut self, direction: Direction) -> ActionOutcome {
        let target = self.world.as_ref().and_then(|world| {
            person_in_direction(world, direction).map(|(location_index, person_index, person)| {
                (location_index, person_index, person.dialogue.clone())
            })
        });
        let Some((location_index, person_index, dialogue)) = target else {
            self.interaction = None;
            self.push_message("Nobody!");
            return ActionOutcome::Ignored;
        };
        let Some(dialogue) = dialogue else {
            self.interaction = None;
            self.push_message("No response.");
            return ActionOutcome::Talked;
        };
        self.push_message("You meet");
        self.push_message(&dialogue.description);
        self.push_message("Your Interest:");
        self.interaction = Some(InteractionState::Conversation(ConversationState {
            location_index,
            person_index,
            stage: ConversationStage::Interest,
            input: String::new(),
        }));
        ActionOutcome::Talked
    }

    #[allow(clippy::too_many_lines)]
    fn submit_conversation_input(&mut self) -> ActionOutcome {
        let Some(InteractionState::Conversation(conversation)) = &self.interaction else {
            return ActionOutcome::Ignored;
        };
        let location_index = conversation.location_index;
        let person_index = conversation.person_index;
        let stage = conversation.stage;
        let input = conversation.input.trim().to_owned();
        let Some(dialogue) = self
            .world
            .as_ref()
            .and_then(|world| world.locations.get(location_index))
            .and_then(|location| location.people.get(person_index))
            .and_then(|person| person.dialogue.clone())
        else {
            self.interaction = None;
            return ActionOutcome::Ignored;
        };

        if stage == ConversationStage::YesNo {
            let response = match input.bytes().next().map(|byte| byte.to_ascii_lowercase()) {
                Some(b'y') => &dialogue.yes,
                Some(b'n') => &dialogue.no,
                _ => {
                    self.push_message("Yes or no!");
                    if let Some(InteractionState::Conversation(conversation)) =
                        &mut self.interaction
                    {
                        conversation.input.clear();
                    }
                    return ActionOutcome::UiChanged;
                }
            };
            self.push_message(response);
            self.push_message("Your Interest:");
            if let Some(InteractionState::Conversation(conversation)) = &mut self.interaction {
                conversation.stage = ConversationStage::Interest;
                conversation.input.clear();
            }
            return ActionOutcome::Talked;
        }

        let input_lower = input.to_ascii_lowercase();
        if input_lower.is_empty() || input_lower.starts_with("bye") {
            self.interaction = None;
            self.push_message("Bye.");
            return ActionOutcome::Talked;
        }

        let (response, trigger) = if input_lower.starts_with("name") {
            (
                format!("{} says: I am {}", dialogue.pronoun, dialogue.name),
                None,
            )
        } else if input_lower.starts_with("look") {
            (format!("You see {}", dialogue.description), None)
        } else if input_lower.starts_with("job") {
            (dialogue.job.clone(), Some(DialogueTrigger::Job))
        } else if input_lower.starts_with("heal") {
            (dialogue.health.clone(), Some(DialogueTrigger::Health))
        } else if let Some((index, topic)) = dialogue
            .topics
            .iter()
            .enumerate()
            .find(|(_, topic)| input_lower.starts_with(&topic.keyword.to_ascii_lowercase()))
        {
            (topic.response.clone(), Some(DialogueTrigger::Topic(index)))
        } else {
            ("That I cannot help thee with.".to_owned(), None)
        };
        self.push_message(&response);
        let asks_question = trigger.is_some() && dialogue.follow_up == trigger;
        if asks_question {
            self.push_message(&dialogue.question);
        } else {
            self.push_message("Your Interest:");
        }
        if let Some(InteractionState::Conversation(conversation)) = &mut self.interaction {
            conversation.stage = if asks_question {
                ConversationStage::YesNo
            } else {
                ConversationStage::Interest
            };
            conversation.input.clear();
        }
        ActionOutcome::Talked
    }

    fn update_interface(&mut self, action: Action) -> ActionOutcome {
        match self.ui_state.mode {
            UiMode::StartupMenu => self.update_startup_menu(action),
            UiMode::NewGameName => self.update_name_entry(action),
            UiMode::NewGameSex => self.update_sex_selection(action),
            UiMode::NewGameQuestions => self.update_questionnaire(action),
            UiMode::Gameplay => ActionOutcome::Ignored,
        }
    }

    fn update_startup_menu(&mut self, action: Action) -> ActionOutcome {
        self.ui_state.notice.clear();
        match action {
            Action::MoveNorth => {
                self.ui_state.menu_selection = (self.ui_state.menu_selection + 2) % 3;
                ActionOutcome::UiChanged
            }
            Action::MoveSouth => {
                self.ui_state.menu_selection = (self.ui_state.menu_selection + 1) % 3;
                ActionOutcome::UiChanged
            }
            Action::Text(character) => match character.to_ascii_lowercase() {
                'j' => self.activate_startup_item(0),
                'i' => self.activate_startup_item(1),
                'q' => self.activate_startup_item(2),
                _ => ActionOutcome::Ignored,
            },
            Action::Confirm => self.activate_startup_item(self.ui_state.menu_selection),
            Action::MoveEast
            | Action::MoveWest
            | Action::Cancel
            | Action::Backspace
            | Action::Attack
            | Action::Talk => ActionOutcome::Ignored,
        }
    }

    fn activate_startup_item(&mut self, item: usize) -> ActionOutcome {
        match item {
            0 => {
                let has_party = self
                    .party
                    .members
                    .iter()
                    .any(|member| member.status != PartyStatus::Dead && member.hit_points > 0);
                if has_party {
                    self.ui_state.mode = UiMode::Gameplay;
                } else {
                    "Initiate a new game first!".clone_into(&mut self.ui_state.notice);
                }
                ActionOutcome::UiChanged
            }
            1 => {
                if self
                    .ui_state
                    .new_game
                    .as_ref()
                    .is_none_or(|content| content.questions.len() != 28)
                {
                    "New-game data is unavailable.".clone_into(&mut self.ui_state.notice);
                } else {
                    self.ui_state.mode = UiMode::NewGameName;
                    self.ui_state.name.clear();
                }
                ActionOutcome::UiChanged
            }
            2 => ActionOutcome::QuitRequested,
            _ => ActionOutcome::Ignored,
        }
    }

    fn update_name_entry(&mut self, action: Action) -> ActionOutcome {
        match action {
            Action::Text(character)
                if self.ui_state.name.len() < 12
                    && (character.is_ascii_alphanumeric()
                        || matches!(character, ' ' | '-' | '\'')) =>
            {
                self.ui_state.name.push(character);
                ActionOutcome::UiChanged
            }
            Action::Backspace => {
                self.ui_state.name.pop();
                ActionOutcome::UiChanged
            }
            Action::Confirm if !self.ui_state.name.trim().is_empty() => {
                self.ui_state.name = self.ui_state.name.trim().to_owned();
                self.ui_state.mode = UiMode::NewGameSex;
                self.ui_state.sex_selection = 0;
                ActionOutcome::UiChanged
            }
            Action::Cancel => {
                self.ui_state.mode = UiMode::StartupMenu;
                ActionOutcome::UiChanged
            }
            Action::MoveNorth
            | Action::MoveSouth
            | Action::MoveEast
            | Action::MoveWest
            | Action::Confirm
            | Action::Attack
            | Action::Talk
            | Action::Text(_) => ActionOutcome::Ignored,
        }
    }

    fn update_sex_selection(&mut self, action: Action) -> ActionOutcome {
        match action {
            Action::MoveNorth | Action::MoveWest => {
                self.ui_state.sex_selection = 0;
                ActionOutcome::UiChanged
            }
            Action::MoveSouth | Action::MoveEast => {
                self.ui_state.sex_selection = 1;
                ActionOutcome::UiChanged
            }
            Action::Text(character) if character.eq_ignore_ascii_case(&'m') => {
                self.ui_state.sex_selection = 0;
                self.begin_questions()
            }
            Action::Text(character) if character.eq_ignore_ascii_case(&'f') => {
                self.ui_state.sex_selection = 1;
                self.begin_questions()
            }
            Action::Confirm => self.begin_questions(),
            Action::Cancel => {
                self.ui_state.mode = UiMode::NewGameName;
                ActionOutcome::UiChanged
            }
            Action::Attack | Action::Backspace | Action::Talk | Action::Text(_) => {
                ActionOutcome::Ignored
            }
        }
    }

    fn begin_questions(&mut self) -> ActionOutcome {
        let mut values = [0, 1, 2, 3, 4, 5, 6, 7];
        let mut state = self
            .ui_state
            .name
            .bytes()
            .fold(0x811c_9dc5_u32, |hash, byte| {
                (hash ^ u32::from(byte)).wrapping_mul(0x0100_0193)
            });
        for index in (1..values.len()).rev() {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let swap_with = usize::try_from(state).unwrap_or_default() % (index + 1);
            values.swap(index, swap_with);
        }
        self.ui_state.question_tree[..8].copy_from_slice(&values);
        self.prepare_question_pair(0);
        self.ui_state.question_round = 0;
        self.ui_state.answer_selection = 0;
        self.ui_state.mode = UiMode::NewGameQuestions;
        ActionOutcome::UiChanged
    }

    fn update_questionnaire(&mut self, action: Action) -> ActionOutcome {
        match action {
            Action::MoveNorth | Action::MoveWest => {
                self.ui_state.answer_selection = 0;
                ActionOutcome::UiChanged
            }
            Action::MoveSouth | Action::MoveEast => {
                self.ui_state.answer_selection = 1;
                ActionOutcome::UiChanged
            }
            Action::Text(character) if character.eq_ignore_ascii_case(&'a') => {
                self.ui_state.answer_selection = 0;
                self.answer_question()
            }
            Action::Text(character) if character.eq_ignore_ascii_case(&'b') => {
                self.ui_state.answer_selection = 1;
                self.answer_question()
            }
            Action::Confirm => self.answer_question(),
            Action::Cancel => {
                self.ui_state.mode = UiMode::StartupMenu;
                ActionOutcome::UiChanged
            }
            Action::Attack | Action::Backspace | Action::Talk | Action::Text(_) => {
                ActionOutcome::Ignored
            }
        }
    }

    fn answer_question(&mut self) -> ActionOutcome {
        let pair = self.ui_state.question_round * 2;
        let winner = self.ui_state.question_tree[pair + self.ui_state.answer_selection];
        let rejected = self.ui_state.question_tree[pair + 1 - self.ui_state.answer_selection];
        self.ui_state.selected_virtues[self.ui_state.question_round] = winner;
        self.ui_state.rejected_virtues[self.ui_state.question_round] = rejected;
        self.ui_state.question_tree[8 + self.ui_state.question_round] = winner;
        self.ui_state.question_round += 1;
        if self.ui_state.question_round == 7 {
            self.finish_new_game(winner);
        } else {
            self.prepare_question_pair(self.ui_state.question_round);
            self.ui_state.answer_selection = 0;
        }
        ActionOutcome::UiChanged
    }

    fn prepare_question_pair(&mut self, round: usize) {
        let pair = round * 2;
        if self.ui_state.question_tree[pair] > self.ui_state.question_tree[pair + 1] {
            self.ui_state.question_tree.swap(pair, pair + 1);
        }
    }

    fn finish_new_game(&mut self, profession_index: usize) {
        let Some(content) = &self.ui_state.new_game else {
            self.ui_state.mode = UiMode::StartupMenu;
            return;
        };
        let profession = content.professions[profession_index].clone();
        if let Some(world) = &mut self.world {
            world.position = profession.position;
            world.transport = TransportMode::Foot;
            world.avatar_tile = TileId(0x1f);
            world.active_location = None;
            world.surface_creatures.clear();
            world.combat = None;
            world.moves = 0;
        }
        self.party = PartyOverview {
            members: vec![PartyMemberSummary {
                name: self.ui_state.name.clone(),
                hit_points: profession.hit_points,
                status: PartyStatus::Good,
                combat_tile: profession.combat_tile,
                weapon_name: profession.weapon_name.clone(),
                attack_damage: profession.attack_damage,
                attack_range: profession.attack_range,
                attacks_through_party: profession.attacks_through_party,
            }],
            food_hundredths: content.food_hundredths,
            gold: content.gold,
        };
        self.messages.clear();
        self.ui_state.mode = UiMode::Gameplay;
    }
}

fn enter_or_traverse_location(world: &mut LoadedWorld) -> ActionOutcome {
    if world.active_location.is_some() {
        traverse_location_portal(world)
    } else {
        enter_location(world)
    }
}

fn enter_location(world: &mut LoadedWorld) -> ActionOutcome {
    let Some(index) = world
        .locations
        .iter()
        .position(|location| location.overworld_entrance == Some(world.position))
    else {
        return ActionOutcome::Ignored;
    };
    world.active_location = Some(ActiveLocation {
        index,
        position: world.locations[index].start,
    });
    ActionOutcome::EnteredLocation
}

fn traverse_location_portal(world: &mut LoadedWorld) -> ActionOutcome {
    let Some(active) = world.active_location else {
        return ActionOutcome::Ignored;
    };
    let Some(portal) = world.locations[active.index]
        .portals
        .iter()
        .find(|portal| portal.position == active.position)
        .copied()
    else {
        return ActionOutcome::Ignored;
    };
    let Some(destination_index) = world
        .locations
        .iter()
        .position(|location| location.id == portal.destination)
    else {
        return ActionOutcome::Ignored;
    };
    let destination = &world.locations[destination_index];
    if destination
        .map
        .tile(portal.destination_position.x, portal.destination_position.y)
        .is_none()
        || destination
            .people
            .iter()
            .any(|person| person.position == portal.destination_position)
    {
        return ActionOutcome::Ignored;
    }
    world.active_location = Some(ActiveLocation {
        index: destination_index,
        position: portal.destination_position,
    });
    ActionOutcome::TraversedPortal
}

fn active_location_name(world: &LoadedWorld) -> Option<&str> {
    let active = world.active_location?;
    Some(world.locations.get(active.index)?.name.as_str())
}

const fn action_direction(action: Action) -> Option<Direction> {
    match action {
        Action::MoveNorth => Some(Direction::North),
        Action::MoveSouth => Some(Direction::South),
        Action::MoveEast => Some(Direction::East),
        Action::MoveWest => Some(Direction::West),
        Action::Confirm
        | Action::Attack
        | Action::Talk
        | Action::Cancel
        | Action::Backspace
        | Action::Text(_) => None,
    }
}

fn person_in_direction(
    world: &LoadedWorld,
    direction: Direction,
) -> Option<(usize, usize, &LocationPerson)> {
    let active = world.active_location?;
    let location = world.locations.get(active.index)?;
    let target = match direction {
        Direction::North if active.position.y > 0 => Position {
            x: active.position.x,
            y: active.position.y - 1,
        },
        Direction::South => Position {
            x: active.position.x,
            y: active.position.y + 1,
        },
        Direction::East => Position {
            x: active.position.x + 1,
            y: active.position.y,
        },
        Direction::West if active.position.x > 0 => Position {
            x: active.position.x - 1,
            y: active.position.y,
        },
        Direction::North | Direction::West => return None,
    };
    let (person_index, person) = location
        .people
        .iter()
        .enumerate()
        .find(|(_, person)| person.position == target)?;
    Some((active.index, person_index, person))
}

fn move_party(world: &mut LoadedWorld, direction: Direction) -> ActionOutcome {
    if let Some(active) = world.active_location {
        return move_in_location(world, active, direction);
    }
    move_on_overworld(world, direction)
}

fn move_on_overworld(world: &mut LoadedWorld, direction: Direction) -> ActionOutcome {
    let from = world.position;
    let destination = match direction {
        Direction::North => Position {
            x: from.x,
            y: if from.y == 0 {
                world.map.height() - 1
            } else {
                from.y - 1
            },
        },
        Direction::South => Position {
            x: from.x,
            y: (from.y + 1) % world.map.height(),
        },
        Direction::East => Position {
            x: (from.x + 1) % world.map.width(),
            y: from.y,
        },
        Direction::West => Position {
            x: if from.x == 0 {
                world.map.width() - 1
            } else {
                from.x - 1
            },
            y: from.y,
        },
    };

    let current_tile = world.map.tile_wrapped(i64::from(from.x), i64::from(from.y));
    let destination_tile = world
        .map
        .tile_wrapped(i64::from(destination.x), i64::from(destination.y));
    let Some(current_rule) = world.movement_rules.get(current_tile) else {
        return ActionOutcome::Blocked {
            destination,
            tile: destination_tile,
        };
    };
    let Some(destination_rule) = world.movement_rules.get(destination_tile) else {
        return ActionOutcome::Blocked {
            destination,
            tile: destination_tile,
        };
    };

    if !current_rule.allows(destination_rule, direction, world.transport) {
        return ActionOutcome::Blocked {
            destination,
            tile: destination_tile,
        };
    }

    world.position = destination;
    ActionOutcome::Moved {
        from,
        to: destination,
    }
}

fn move_in_location(
    world: &mut LoadedWorld,
    active: ActiveLocation,
    direction: Direction,
) -> ActionOutcome {
    let location = &world.locations[active.index];
    let from = active.position;
    let (destination_x, destination_y) = match direction {
        Direction::North => (i64::from(from.x), i64::from(from.y) - 1),
        Direction::South => (i64::from(from.x), i64::from(from.y) + 1),
        Direction::East => (i64::from(from.x) + 1, i64::from(from.y)),
        Direction::West => (i64::from(from.x) - 1, i64::from(from.y)),
    };
    let outside = destination_x < 0
        || destination_y < 0
        || destination_x >= i64::from(location.map.width())
        || destination_y >= i64::from(location.map.height());
    if outside {
        if location.overworld_entrance.is_some() {
            world.active_location = None;
            return ActionOutcome::ExitedLocation;
        }
        return ActionOutcome::Blocked {
            destination: from,
            tile: location.border_tile,
        };
    }
    let destination = Position {
        x: u32::try_from(destination_x).expect("bounded location x fits in u32"),
        y: u32::try_from(destination_y).expect("bounded location y fits in u32"),
    };
    if let Some(person) = location
        .people
        .iter()
        .find(|person| person.position == destination)
    {
        return ActionOutcome::Blocked {
            destination,
            tile: person.tile,
        };
    }
    let current_tile = location
        .map
        .tile(from.x, from.y)
        .expect("active location position is in bounds");
    let destination_tile = location
        .map
        .tile(destination.x, destination.y)
        .expect("checked destination is in bounds");
    let Some(current_rule) = world.movement_rules.get(current_tile) else {
        return ActionOutcome::Blocked {
            destination,
            tile: destination_tile,
        };
    };
    let Some(destination_rule) = world.movement_rules.get(destination_tile) else {
        return ActionOutcome::Blocked {
            destination,
            tile: destination_tile,
        };
    };
    if !current_rule.allows(destination_rule, direction, world.transport) {
        return ActionOutcome::Blocked {
            destination,
            tile: destination_tile,
        };
    }
    world.active_location = Some(ActiveLocation {
        index: active.index,
        position: destination,
    });
    ActionOutcome::Moved {
        from,
        to: destination,
    }
}

fn advance_location_people(world: &mut LoadedWorld) {
    let Some(active) = world.active_location else {
        return;
    };
    let person_count = world.locations[active.index].people.len();
    for person_index in 0..person_count {
        let person = &world.locations[active.index].people[person_index];
        let from = person.position;
        let movement = person.movement;
        let directions = match movement {
            PersonMovement::Fixed | PersonMovement::Unknown(_) => continue,
            PersonMovement::Wander => {
                if next_npc_random(&mut world.npc_random_state, 2) == 0 {
                    continue;
                }
                let first = next_npc_random(&mut world.npc_random_state, 4);
                let cardinal = [
                    Direction::North,
                    Direction::East,
                    Direction::South,
                    Direction::West,
                ];
                (0..4)
                    .map(|offset| cardinal[(first + offset) % cardinal.len()])
                    .collect::<Vec<_>>()
            }
            PersonMovement::FollowAvatar => {
                if next_npc_random(&mut world.npc_random_state, 2) == 0 {
                    continue;
                }
                directions_toward(from, active.position, &mut world.npc_random_state)
            }
            PersonMovement::AttackAvatar => {
                directions_toward(from, active.position, &mut world.npc_random_state)
            }
        };
        for direction in directions {
            if try_move_location_person(world, active, person_index, direction) {
                break;
            }
        }
    }
}

fn next_npc_random(state: &mut u64, upper_bound: usize) -> usize {
    debug_assert!(upper_bound > 0);
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    usize::try_from(*state % u64::try_from(upper_bound).expect("NPC choice count fits in u64"))
        .expect("bounded NPC choice fits in usize")
}

fn directions_toward(from: Position, target: Position, random_state: &mut u64) -> Vec<Direction> {
    let horizontal = match from.x.cmp(&target.x) {
        std::cmp::Ordering::Less => Some(Direction::East),
        std::cmp::Ordering::Greater => Some(Direction::West),
        std::cmp::Ordering::Equal => None,
    };
    let vertical = match from.y.cmp(&target.y) {
        std::cmp::Ordering::Less => Some(Direction::South),
        std::cmp::Ordering::Greater => Some(Direction::North),
        std::cmp::Ordering::Equal => None,
    };
    match (horizontal, vertical) {
        (Some(horizontal), Some(vertical)) if next_npc_random(random_state, 2) == 0 => {
            vec![horizontal, vertical]
        }
        (Some(horizontal), Some(vertical)) => vec![vertical, horizontal],
        (Some(direction), None) | (None, Some(direction)) => vec![direction],
        (None, None) => Vec::new(),
    }
}

fn try_move_location_person(
    world: &mut LoadedWorld,
    active: ActiveLocation,
    person_index: usize,
    direction: Direction,
) -> bool {
    let location = &world.locations[active.index];
    let from = location.people[person_index].position;
    let Some(destination) =
        bounded_step(from, direction, location.map.width(), location.map.height())
    else {
        return false;
    };
    if destination == active.position
        || location
            .people
            .iter()
            .enumerate()
            .any(|(index, person)| index != person_index && person.position == destination)
    {
        return false;
    }
    let current_tile = location
        .map
        .tile(from.x, from.y)
        .expect("installed person position is in bounds");
    let destination_tile = location
        .map
        .tile(destination.x, destination.y)
        .expect("bounded person destination is in bounds");
    let Some(current_rule) = world.movement_rules.get(current_tile) else {
        return false;
    };
    let Some(destination_rule) = world.movement_rules.get(destination_tile) else {
        return false;
    };
    if !current_rule.allows_person(destination_rule, direction) {
        return false;
    }
    world.locations[active.index].people[person_index].position = destination;
    true
}

fn bounded_step(from: Position, direction: Direction, width: u32, height: u32) -> Option<Position> {
    match direction {
        Direction::North => from.y.checked_sub(1).map(|y| Position { x: from.x, y }),
        Direction::South if from.y + 1 < height => Some(Position {
            x: from.x,
            y: from.y + 1,
        }),
        Direction::East if from.x + 1 < width => Some(Position {
            x: from.x + 1,
            y: from.y,
        }),
        Direction::West => from.x.checked_sub(1).map(|x| Position { x, y: from.y }),
        Direction::South | Direction::East => None,
    }
}

fn advance_surface(world: &mut LoadedWorld, party: &PartyOverview) -> bool {
    if world.encounters.is_empty() || world.combat.is_some() {
        return false;
    }
    world.moves = world.moves.saturating_add(1);
    if world.surface_creatures.is_empty()
        && (world.moves == 1 || next_npc_random(&mut world.npc_random_state, 8) == 0)
    {
        spawn_surface_creature(world);
    }
    if let Some(index) = world
        .surface_creatures
        .iter()
        .position(|creature| creature.position == world.position)
    {
        return begin_combat(world, party, index);
    }

    for index in 0..world.surface_creatures.len() {
        let from = world.surface_creatures[index].position;
        for direction in surface_directions_toward(
            from,
            world.position,
            world.map.width(),
            world.map.height(),
            &mut world.npc_random_state,
        ) {
            if try_move_surface_creature(world, index, direction) {
                break;
            }
        }
        if world.surface_creatures[index].position == world.position {
            return begin_combat(world, party, index);
        }
    }
    false
}

fn spawn_surface_creature(world: &mut LoadedWorld) {
    let distance = 5_i64;
    let offsets = [(distance, 0), (0, distance), (-distance, 0), (0, -distance)];
    let first = next_npc_random(&mut world.npc_random_state, offsets.len());
    for offset in 0..offsets.len() {
        let (dx, dy) = offsets[(first + offset) % offsets.len()];
        let position = Position {
            x: u32::try_from(
                (i64::from(world.position.x) + dx).rem_euclid(i64::from(world.map.width())),
            )
            .expect("wrapped surface x fits in u32"),
            y: u32::try_from(
                (i64::from(world.position.y) + dy).rem_euclid(i64::from(world.map.height())),
            )
            .expect("wrapped surface y fits in u32"),
        };
        let tile = world
            .map
            .tile_wrapped(i64::from(position.x), i64::from(position.y));
        if world
            .movement_rules
            .get(tile)
            .is_some_and(|rule| rule.creature_walkable)
        {
            let eligible = world
                .encounters
                .iter()
                .enumerate()
                .filter_map(|(index, encounter)| {
                    (encounter.minimum_moves <= world.moves
                        && encounter.surface_tiles.contains(&tile))
                    .then_some(index)
                })
                .collect::<Vec<_>>();
            if eligible.is_empty() {
                continue;
            }
            let era_mask = eligible.len() - 1;
            let selection = era_mask
                & next_npc_random(&mut world.npc_random_state, 16)
                & next_npc_random(&mut world.npc_random_state, 16);
            let encounter_index = eligible[selection.min(era_mask)];
            world.surface_creatures.push(SurfaceCreature {
                encounter_index,
                position,
            });
            return;
        }
    }
}

fn surface_directions_toward(
    from: Position,
    target: Position,
    width: u32,
    height: u32,
    random_state: &mut u64,
) -> Vec<Direction> {
    let horizontal =
        wrapped_axis_direction(from.x, target.x, width, Direction::West, Direction::East);
    let vertical =
        wrapped_axis_direction(from.y, target.y, height, Direction::North, Direction::South);
    match (horizontal, vertical) {
        (Some(horizontal), Some(vertical)) if next_npc_random(random_state, 2) == 0 => {
            vec![horizontal, vertical]
        }
        (Some(horizontal), Some(vertical)) => vec![vertical, horizontal],
        (Some(direction), None) | (None, Some(direction)) => vec![direction],
        (None, None) => Vec::new(),
    }
}

fn wrapped_axis_direction(
    from: u32,
    target: u32,
    extent: u32,
    negative: Direction,
    positive: Direction,
) -> Option<Direction> {
    if from == target {
        return None;
    }
    let positive_distance = (target + extent - from) % extent;
    let negative_distance = (from + extent - target) % extent;
    Some(if positive_distance <= negative_distance {
        positive
    } else {
        negative
    })
}

fn try_move_surface_creature(
    world: &mut LoadedWorld,
    creature_index: usize,
    direction: Direction,
) -> bool {
    let from = world.surface_creatures[creature_index].position;
    let destination = wrapped_step(from, direction, world.map.width(), world.map.height());
    if world
        .surface_creatures
        .iter()
        .enumerate()
        .any(|(index, creature)| index != creature_index && creature.position == destination)
    {
        return false;
    }
    let current_tile = world.map.tile_wrapped(i64::from(from.x), i64::from(from.y));
    let destination_tile = world
        .map
        .tile_wrapped(i64::from(destination.x), i64::from(destination.y));
    let Some(current_rule) = world.movement_rules.get(current_tile) else {
        return false;
    };
    let Some(destination_rule) = world.movement_rules.get(destination_tile) else {
        return false;
    };
    if !current_rule.allows_person(destination_rule, direction) {
        return false;
    }
    world.surface_creatures[creature_index].position = destination;
    true
}

const fn wrapped_step(from: Position, direction: Direction, width: u32, height: u32) -> Position {
    match direction {
        Direction::North => Position {
            x: from.x,
            y: if from.y == 0 { height - 1 } else { from.y - 1 },
        },
        Direction::South => Position {
            x: from.x,
            y: (from.y + 1) % height,
        },
        Direction::East => Position {
            x: (from.x + 1) % width,
            y: from.y,
        },
        Direction::West => Position {
            x: if from.x == 0 { width - 1 } else { from.x - 1 },
            y: from.y,
        },
    }
}

fn begin_combat(world: &mut LoadedWorld, party: &PartyOverview, surface_index: usize) -> bool {
    let creature = world.surface_creatures[surface_index];
    let encounter = &world.encounters[creature.encounter_index];
    let party_members = party
        .members
        .iter()
        .enumerate()
        .filter(|(_, member)| member_can_act(member))
        .zip(&encounter.combat_map.party_starts)
        .map(|((member_index, _), position)| CombatPartyMember {
            member_index,
            position: *position,
            retreated: false,
        })
        .collect::<Vec<_>>();
    if party_members.is_empty() {
        return false;
    }
    let enemy_count = initial_enemy_count(
        &mut world.npc_random_state,
        encounter.creature_count,
        party.members.len(),
    )
    .min(encounter.combat_map.creature_starts.len());
    let base_hit_points = encounter.hit_points;
    let enemies = encounter
        .combat_map
        .creature_starts
        .iter()
        .take(enemy_count)
        .map(|position| CombatEnemy {
            position: *position,
            hit_points: initial_enemy_hit_points(&mut world.npc_random_state, base_hit_points),
            frame: 0,
        })
        .collect::<Vec<_>>();
    if enemies.is_empty() {
        return false;
    }
    world.combat = Some(CombatState {
        encounter_index: creature.encounter_index,
        surface_position: creature.position,
        party_members,
        active_party_slot: 0,
        enemies,
        awaiting_attack_direction: false,
    });
    true
}

fn initial_enemy_count(random_state: &mut u64, group_size: usize, party_size: usize) -> usize {
    if party_size == 0 {
        return 0;
    }
    let mut count = next_npc_random(random_state, 8) + 1;
    if count == 1 {
        count = if group_size == 0 {
            8
        } else {
            next_npc_random(random_state, group_size) + group_size + 1
        };
    }
    while count > party_size * 2 {
        count = next_npc_random(random_state, 16) + 1;
    }
    count
}

fn initial_enemy_hit_points(random_state: &mut u64, base_hit_points: u16) -> u16 {
    let rolled = u16::try_from(next_npc_random(random_state, usize::from(base_hit_points)))
        .expect("enemy HP roll fits in u16");
    (rolled | (base_hit_points / 2)).max(24)
}

fn member_can_act(member: &PartyMemberSummary) -> bool {
    matches!(member.status, PartyStatus::Good | PartyStatus::Poisoned) && member.hit_points > 0
}

fn combatant_can_act(party: &PartyOverview, combatant: &CombatPartyMember) -> bool {
    !combatant.retreated
        && party
            .members
            .get(combatant.member_index)
            .is_some_and(member_can_act)
}

fn active_combat_member<'a>(
    world: &LoadedWorld,
    party: &'a PartyOverview,
) -> Option<&'a PartyMemberSummary> {
    let combat = world.combat.as_ref()?;
    let combatant = combat.party_members.get(combat.active_party_slot)?;
    party.members.get(combatant.member_index)
}

fn update_combat_world(
    world: &mut LoadedWorld,
    party: &mut PartyOverview,
    action: Action,
    messages: &mut Vec<String>,
) -> ActionOutcome {
    if action == Action::Cancel {
        if world
            .combat
            .as_ref()
            .is_some_and(|combat| combat.awaiting_attack_direction)
        {
            world
                .combat
                .as_mut()
                .expect("combat exists")
                .awaiting_attack_direction = false;
            messages.push("Attack cancelled.".to_owned());
            return ActionOutcome::UiChanged;
        }
        world.combat = None;
        messages.push("Fled!".to_owned());
        return ActionOutcome::FledCombat;
    }
    if action == Action::Attack {
        world
            .combat
            .as_mut()
            .expect("combat exists")
            .awaiting_attack_direction = true;
        messages.push("Attack".to_owned());
        messages.push("Direction?".to_owned());
        return ActionOutcome::UiChanged;
    }
    if action == Action::Confirm {
        messages.push("Wait".to_owned());
        return finish_party_action(world, party, messages, ActionOutcome::UiChanged);
    }
    let Some(direction) = action_direction(action) else {
        return ActionOutcome::Ignored;
    };
    if world
        .combat
        .as_ref()
        .is_some_and(|combat| combat.awaiting_attack_direction)
    {
        return combat_attack(world, party, direction, messages);
    }
    let outcome = move_in_combat(world, party, direction);
    if matches!(outcome, ActionOutcome::Moved { .. }) {
        finish_party_action(world, party, messages, outcome)
    } else if outcome == ActionOutcome::Retreated {
        messages.push("Retreated.".to_owned());
        finish_party_action(world, party, messages, outcome)
    } else if outcome == ActionOutcome::FledCombat {
        messages.push("Party fled!".to_owned());
        outcome
    } else {
        outcome
    }
}

fn combat_attack(
    world: &mut LoadedWorld,
    party: &mut PartyOverview,
    direction: Direction,
    messages: &mut Vec<String>,
) -> ActionOutcome {
    let combat = world.combat.as_ref().expect("combat exists");
    let attacker = combat.party_members[combat.active_party_slot];
    let Some(member) = party.members.get(attacker.member_index) else {
        return ActionOutcome::Ignored;
    };
    let enemy_index = combat_attack_target(
        world,
        party,
        attacker,
        direction,
        member.attack_range,
        member.attacks_through_party,
    );
    let attack_damage = member.attack_damage;
    let combat = world.combat.as_mut().expect("combat exists");
    combat.awaiting_attack_direction = false;
    if let Some(enemy_index) = enemy_index {
        combat.enemies[enemy_index].hit_points = combat.enemies[enemy_index]
            .hit_points
            .saturating_sub(attack_damage);
        messages.push("Hit!".to_owned());
        if combat.enemies[enemy_index].hit_points == 0 {
            let name = world.encounters[combat.encounter_index].name.clone();
            combat.enemies.remove(enemy_index);
            messages.push(format!("{name} defeated!"));
        }
    } else {
        messages.push("Missed!".to_owned());
    }
    if world
        .combat
        .as_ref()
        .is_some_and(|combat| combat.enemies.is_empty())
    {
        finish_combat(world);
        messages.push("Victory!".to_owned());
        return ActionOutcome::CombatWon;
    }
    finish_party_action(world, party, messages, ActionOutcome::Attacked)
}

fn combat_attack_target(
    world: &LoadedWorld,
    party: &PartyOverview,
    attacker: CombatPartyMember,
    direction: Direction,
    range: u32,
    attacks_through_party: bool,
) -> Option<usize> {
    let combat = world.combat.as_ref()?;
    let map = &world.encounters[combat.encounter_index].combat_map.map;
    let mut position = attacker.position;
    for _ in 0..range.max(1) {
        position = bounded_step(position, direction, map.width(), map.height())?;
        if let Some(index) = combat
            .enemies
            .iter()
            .position(|enemy| enemy.position == position)
        {
            return Some(index);
        }
        let occupied_by_party = combat.party_members.iter().any(|combatant| {
            combatant.member_index != attacker.member_index
                && combatant.position == position
                && combatant_can_act(party, combatant)
        });
        if occupied_by_party && !attacks_through_party {
            return None;
        }
        let tile = map.tile(position.x, position.y)?;
        if !world
            .movement_rules
            .get(tile)
            .is_some_and(|rule| rule.creature_walkable)
        {
            return None;
        }
    }
    None
}

fn finish_party_action(
    world: &mut LoadedWorld,
    party: &mut PartyOverview,
    messages: &mut Vec<String>,
    outcome: ActionOutcome,
) -> ActionOutcome {
    let combat = world.combat.as_ref().expect("combat exists");
    let next_slot = ((combat.active_party_slot + 1)..combat.party_members.len())
        .find(|slot| combatant_can_act(party, &combat.party_members[*slot]));
    if let Some(next_slot) = next_slot {
        world
            .combat
            .as_mut()
            .expect("combat exists")
            .active_party_slot = next_slot;
        push_active_member_turn(world, party, messages);
        return outcome;
    }
    if advance_combat_enemies(world, party, messages) {
        return ActionOutcome::PartyDefeated;
    }
    let Some(first_slot) = world.combat.as_ref().and_then(|combat| {
        combat
            .party_members
            .iter()
            .position(|combatant| combatant_can_act(party, combatant))
    }) else {
        world.combat = None;
        messages.push("Party defeated!".to_owned());
        return ActionOutcome::PartyDefeated;
    };
    world
        .combat
        .as_mut()
        .expect("combat exists")
        .active_party_slot = first_slot;
    push_active_member_turn(world, party, messages);
    outcome
}

fn push_active_member_turn(world: &LoadedWorld, party: &PartyOverview, messages: &mut Vec<String>) {
    if let Some(member) = active_combat_member(world, party) {
        messages.push(format!("{} with {}", member.name, member.weapon_name));
    }
}

fn finish_combat(world: &mut LoadedWorld) {
    let Some(combat) = world.combat.take() else {
        return;
    };
    if let Some(index) = world.surface_creatures.iter().position(|creature| {
        creature.encounter_index == combat.encounter_index
            && creature.position == combat.surface_position
    }) {
        world.surface_creatures.remove(index);
    }
}

fn move_in_combat(
    world: &mut LoadedWorld,
    party: &PartyOverview,
    direction: Direction,
) -> ActionOutcome {
    let combat = world.combat.as_ref().expect("combat exists");
    let encounter = &world.encounters[combat.encounter_index];
    let from = combat.party_members[combat.active_party_slot].position;
    let Some(destination) = bounded_step(
        from,
        direction,
        encounter.combat_map.map.width(),
        encounter.combat_map.map.height(),
    ) else {
        let active_slot = combat.active_party_slot;
        world.combat.as_mut().expect("combat exists").party_members[active_slot].retreated = true;
        let party_fled = world.combat.as_ref().is_some_and(|combat| {
            combat
                .party_members
                .iter()
                .all(|member| !combatant_can_act(party, member))
        });
        if party_fled {
            world.combat = None;
            return ActionOutcome::FledCombat;
        }
        return ActionOutcome::Retreated;
    };
    if combat
        .enemies
        .iter()
        .any(|enemy| enemy.position == destination)
        || combat.party_members.iter().any(|combatant| {
            combatant.position == destination && combatant_can_act(party, combatant)
        })
        || !combat_step_allowed(world, from, destination, direction)
    {
        return ActionOutcome::Blocked {
            destination,
            tile: encounter
                .combat_map
                .map
                .tile(destination.x, destination.y)
                .expect("bounded destination is in bounds"),
        };
    }
    let active_slot = combat.active_party_slot;
    world.combat.as_mut().expect("combat exists").party_members[active_slot].position = destination;
    ActionOutcome::Moved {
        from,
        to: destination,
    }
}

fn combat_step_allowed(
    world: &LoadedWorld,
    from: Position,
    destination: Position,
    direction: Direction,
) -> bool {
    let combat = world.combat.as_ref().expect("combat exists");
    let map = &world.encounters[combat.encounter_index].combat_map.map;
    let Some(current_tile) = map.tile(from.x, from.y) else {
        return false;
    };
    let Some(destination_tile) = map.tile(destination.x, destination.y) else {
        return false;
    };
    world
        .movement_rules
        .get(current_tile)
        .zip(world.movement_rules.get(destination_tile))
        .is_some_and(|(current, destination)| current.allows_person(destination, direction))
}

fn advance_combat_enemies(
    world: &mut LoadedWorld,
    party: &mut PartyOverview,
    messages: &mut Vec<String>,
) -> bool {
    let Some(combat) = &world.combat else {
        return false;
    };
    let enemy_count = combat.enemies.len();
    for enemy_index in 0..enemy_count {
        let from = world.combat.as_ref().expect("combat exists").enemies[enemy_index].position;
        let Some(target) = nearest_living_party_member(world, party, from) else {
            world.combat = None;
            messages.push("Party defeated!".to_owned());
            return true;
        };
        if positions_adjacent(from, target.position) {
            if combat_enemy_attack(world, party, target.member_index, messages) {
                return true;
            }
            continue;
        }
        for direction in directions_toward(from, target.position, &mut world.npc_random_state) {
            let combat = world.combat.as_ref().expect("combat exists");
            let map = &world.encounters[combat.encounter_index].combat_map.map;
            let Some(destination) = bounded_step(from, direction, map.width(), map.height()) else {
                continue;
            };
            if combat
                .enemies
                .iter()
                .enumerate()
                .any(|(index, enemy)| index != enemy_index && enemy.position == destination)
                || combat.party_members.iter().any(|combatant| {
                    combatant.position == destination && combatant_can_act(party, combatant)
                })
                || !combat_step_allowed(world, from, destination, direction)
            {
                continue;
            }
            world.combat.as_mut().expect("combat exists").enemies[enemy_index].position =
                destination;
            break;
        }
    }
    false
}

fn nearest_living_party_member(
    world: &LoadedWorld,
    party: &PartyOverview,
    from: Position,
) -> Option<CombatPartyMember> {
    world
        .combat
        .as_ref()?
        .party_members
        .iter()
        .filter(|combatant| combatant_can_act(party, combatant))
        .min_by_key(|combatant| {
            from.x.abs_diff(combatant.position.x) + from.y.abs_diff(combatant.position.y)
        })
        .copied()
}

fn combat_enemy_attack(
    world: &mut LoadedWorld,
    party: &mut PartyOverview,
    member_index: usize,
    messages: &mut Vec<String>,
) -> bool {
    let combat = world.combat.as_ref().expect("combat exists");
    let encounter = &world.encounters[combat.encounter_index];
    let random_damage = next_npc_random(
        &mut world.npc_random_state,
        usize::from(encounter.hit_points >> 2),
    );
    let damage = u16::try_from((random_damage >> 4) * 10 + random_damage % 10)
        .expect("bounded enemy damage fits in u16");
    let member = &mut party.members[member_index];
    if damage == 0 {
        messages.push(format!("{} misses {}.", encounter.name, member.name));
        return false;
    }
    member.hit_points = member.hit_points.saturating_sub(damage);
    messages.push(format!(
        "{} hits {} for {damage}!",
        encounter.name, member.name
    ));
    if member.hit_points == 0 {
        member.status = PartyStatus::Dead;
        messages.push(format!("{} is slain!", member.name));
    }
    if party
        .members
        .iter()
        .all(|member| member.status == PartyStatus::Dead || member.hit_points == 0)
    {
        world.combat = None;
        messages.push("Party defeated!".to_owned());
        return true;
    }
    false
}

fn positions_adjacent(first: Position, second: Position) -> bool {
    first.x.abs_diff(second.x) + first.y.abs_diff(second.y) == 1
}

fn render_active_map(
    target: &mut Framebuffer<'_>,
    world: &LoadedWorld,
    party: &PartyOverview,
    origin_x: u32,
    origin_y: u32,
) {
    if let Some(combat) = &world.combat {
        render_combat(target, world, party, combat, origin_x, origin_y);
        return;
    }
    let columns = WORLD_VIEW_TILES.min(
        target
            .width
            .saturating_sub(origin_x)
            .checked_div(world.tiles.tile_width())
            .unwrap_or_default(),
    );
    let rows = WORLD_VIEW_TILES.min(
        target
            .height
            .saturating_sub(origin_y)
            .checked_div(world.tiles.tile_height())
            .unwrap_or_default(),
    );
    if columns == 0 || rows == 0 {
        return;
    }

    let (map, position, border_tile, wraps) = if let Some(active) = world.active_location {
        let location = &world.locations[active.index];
        (&location.map, active.position, location.border_tile, false)
    } else {
        (&world.map, world.position, TileId(0), true)
    };
    let start_x = i64::from(position.x) - i64::from(columns / 2);
    let start_y = i64::from(position.y) - i64::from(rows / 2);
    for view_y in 0..rows {
        for view_x in 0..columns {
            let map_x = start_x + i64::from(view_x);
            let map_y = start_y + i64::from(view_y);
            let tile = if wraps {
                map.tile_wrapped(map_x, map_y)
            } else {
                u32::try_from(map_x)
                    .ok()
                    .zip(u32::try_from(map_y).ok())
                    .and_then(|(x, y)| map.tile(x, y))
                    .unwrap_or(border_tile)
            };
            target.draw_tile(
                &world.tiles,
                tile,
                origin_x + view_x * world.tiles.tile_width(),
                origin_y + view_y * world.tiles.tile_height(),
            );
        }
    }

    if let Some(active) = world.active_location {
        for person in &world.locations[active.index].people {
            let view_x = i64::from(person.position.x) - start_x;
            let view_y = i64::from(person.position.y) - start_y;
            if let (Ok(view_x), Ok(view_y)) = (u32::try_from(view_x), u32::try_from(view_y))
                && view_x < columns
                && view_y < rows
            {
                target.draw_tile(
                    &world.tiles,
                    person.tile,
                    origin_x + view_x * world.tiles.tile_width(),
                    origin_y + view_y * world.tiles.tile_height(),
                );
            }
        }
    } else {
        for creature in &world.surface_creatures {
            let view_x = wrapped_view_offset(creature.position.x, start_x, world.map.width());
            let view_y = wrapped_view_offset(creature.position.y, start_y, world.map.height());
            if let (Some(view_x), Some(view_y)) = (view_x, view_y)
                && view_x < columns
                && view_y < rows
            {
                let tile = world.encounters[creature.encounter_index].tile;
                target.draw_tile(
                    &world.tiles,
                    tile,
                    origin_x + view_x * world.tiles.tile_width(),
                    origin_y + view_y * world.tiles.tile_height(),
                );
            }
        }
    }

    target.draw_tile(
        &world.tiles,
        world.avatar_tile,
        origin_x + (columns / 2) * world.tiles.tile_width(),
        origin_y + (rows / 2) * world.tiles.tile_height(),
    );
}

fn wrapped_view_offset(position: u32, start: i64, extent: u32) -> Option<u32> {
    let extent = i64::from(extent);
    let normalized_start = start.rem_euclid(extent);
    let offset = (i64::from(position) - normalized_start).rem_euclid(extent);
    u32::try_from(offset).ok()
}

fn render_combat(
    target: &mut Framebuffer<'_>,
    world: &LoadedWorld,
    party: &PartyOverview,
    combat: &CombatState,
    origin_x: u32,
    origin_y: u32,
) {
    let encounter = &world.encounters[combat.encounter_index];
    let map = &encounter.combat_map.map;
    let columns = map.width().min(
        target
            .width
            .saturating_sub(origin_x)
            .checked_div(world.tiles.tile_width())
            .unwrap_or_default(),
    );
    let rows = map.height().min(
        target
            .height
            .saturating_sub(origin_y)
            .checked_div(world.tiles.tile_height())
            .unwrap_or_default(),
    );
    for y in 0..rows {
        for x in 0..columns {
            if let Some(tile) = map.tile(x, y) {
                target.draw_tile(
                    &world.tiles,
                    tile,
                    origin_x + x * world.tiles.tile_width(),
                    origin_y + y * world.tiles.tile_height(),
                );
            }
        }
    }
    for enemy in &combat.enemies {
        target.draw_tile(
            &world.tiles,
            TileId(encounter.tile.0 + enemy.frame),
            origin_x + enemy.position.x * world.tiles.tile_width(),
            origin_y + enemy.position.y * world.tiles.tile_height(),
        );
    }
    for combatant in &combat.party_members {
        let Some(member) = party.members.get(combatant.member_index) else {
            continue;
        };
        if combatant_can_act(party, combatant) {
            target.draw_tile(
                &world.tiles,
                member.combat_tile,
                origin_x + combatant.position.x * world.tiles.tile_width(),
                origin_y + combatant.position.y * world.tiles.tile_height(),
            );
        }
    }
}

fn render_gameplay_ui(
    target: &mut Framebuffer<'_>,
    ui: &GameplayUi,
    party: &PartyOverview,
    active_member: Option<usize>,
    messages: &[String],
    input: Option<&str>,
) {
    for column in 0..STATS_WIDTH {
        let x = STATS_X
            + u32::try_from(column).expect("status column fits in u32") * ui.font.glyph_width();
        target.draw_glyph(&ui.font, 0x0d, x, 0);
    }

    for (row, member) in party.members.iter().take(8).enumerate() {
        let active = active_member == Some(row);
        let line = party_overview_line(row, member, active);
        let y = u32::try_from(row + 1).expect("party row fits in u32") * ui.font.glyph_height();
        target.draw_text(&ui.font, &line, STATS_X, y, STATS_WIDTH);
        if active {
            target.invert_rectangle(
                STATS_X,
                y,
                u32::try_from(STATS_WIDTH).expect("status width fits in u32")
                    * ui.font.glyph_width(),
                ui.font.glyph_height(),
            );
        }
    }

    let food = party.food_hundredths / 100;
    let summary = format!("F:{food:04}   G:{:04}", party.gold);
    target.draw_text(&ui.font, summary.as_bytes(), STATS_X, 80, STATS_WIDTH);

    let message_capacity = MESSAGE_LINES.saturating_sub(usize::from(input.is_some()));
    let visible_messages = messages
        .iter()
        .rev()
        .take(message_capacity)
        .rev()
        .collect::<Vec<_>>();
    for (row, message) in visible_messages.iter().enumerate() {
        let y = MESSAGE_Y
            + u32::try_from(row).expect("message row fits in u32") * ui.font.glyph_height();
        target.draw_text(&ui.font, message.as_bytes(), STATS_X, y, MESSAGE_WIDTH);
    }
    if let Some(input) = input {
        let mut line = input.bytes().take(MESSAGE_WIDTH).collect::<Vec<_>>();
        if line.len() < MESSAGE_WIDTH {
            line.push(b'_');
        }
        let y = MESSAGE_Y
            + u32::try_from(visible_messages.len()).expect("message rows fit in u32")
                * ui.font.glyph_height();
        target.draw_text(&ui.font, &line, STATS_X, y, MESSAGE_WIDTH);
    }
}

#[allow(clippy::too_many_lines)]
fn render_interface(
    target: &mut Framebuffer<'_>,
    ui: &GameplayUi,
    party: &PartyOverview,
    state: &UiState,
) {
    match state.mode {
        UiMode::StartupMenu => {
            let graphical = draw_menu_background(target, ui);
            draw_centered(
                target,
                &ui.font,
                b"In another world, in a time to come.",
                if graphical { 112 } else { 24 },
            );
            draw_centered(
                target,
                &ui.font,
                b"Options:",
                if graphical { 128 } else { 56 },
            );
            for (index, label) in [
                b"Journey Onward".as_slice(),
                b"Initiate New Game".as_slice(),
                b"Quit".as_slice(),
            ]
            .iter()
            .enumerate()
            {
                let mut line = Vec::with_capacity(label.len() + 2);
                line.push(if state.menu_selection == index {
                    b'>'
                } else {
                    b' '
                });
                line.push(b' ');
                line.extend_from_slice(label);
                draw_centered(
                    target,
                    &ui.font,
                    &line,
                    (if graphical { 144 } else { 80 })
                        + u32::try_from(index).expect("menu index fits in u32")
                            * if graphical { 8 } else { 16 },
                );
            }
            if !state.notice.is_empty() {
                draw_centered(target, &ui.font, state.notice.as_bytes(), 184);
            } else if party.members.is_empty() {
                draw_centered(target, &ui.font, b"No initialized PARTY.SAV", 184);
            }
        }
        UiMode::NewGameName => {
            let graphical = draw_menu_background(target, ui);
            draw_centered(
                target,
                &ui.font,
                b"By what name shalt thou be known",
                if graphical { 128 } else { 48 },
            );
            draw_centered(
                target,
                &ui.font,
                b"in this world and time?",
                if graphical { 136 } else { 64 },
            );
            let mut entry = state.name.as_bytes().to_vec();
            entry.push(b'_');
            draw_centered(target, &ui.font, &entry, if graphical { 160 } else { 104 });
            draw_centered(target, &ui.font, b"Escape returns to options", 184);
        }
        UiMode::NewGameSex => {
            let graphical = draw_menu_background(target, ui);
            draw_centered(
                target,
                &ui.font,
                b"Art thou Male or Female?",
                if graphical { 128 } else { 56 },
            );
            for (index, label) in [b"Male".as_slice(), b"Female".as_slice()]
                .iter()
                .enumerate()
            {
                let mut line = vec![
                    if state.sex_selection == index {
                        b'>'
                    } else {
                        b' '
                    },
                    b' ',
                ];
                line.extend_from_slice(label);
                draw_centered(
                    target,
                    &ui.font,
                    &line,
                    (if graphical { 152 } else { 88 })
                        + u32::try_from(index).expect("sex index fits in u32")
                            * if graphical { 8 } else { 16 },
                );
            }
        }
        UiMode::NewGameQuestions => {
            if let Some(content) = &state.new_game {
                let pair = state.question_round * 2;
                let first = state.question_tree[pair];
                let second = state.question_tree[pair + 1];
                let graphical = draw_questionnaire_background(target, ui, state, first, second);
                let question = &content.questions[question_index(first, second)];
                draw_wrapped_text(
                    target,
                    &ui.font,
                    question,
                    0,
                    if graphical { 152 } else { 16 },
                    40,
                    if graphical { 6 } else { 18 },
                );
                let choice = if state.answer_selection == 0 {
                    b"> A        B".as_slice()
                } else {
                    b"  A      > B".as_slice()
                };
                draw_centered(target, &ui.font, choice, 192);
            }
        }
        UiMode::Gameplay => {}
    }
}

fn draw_menu_background(target: &mut Framebuffer<'_>, ui: &GameplayUi) -> bool {
    let Some(graphics) = &ui.graphics else {
        return false;
    };
    target.draw_tile(&graphics.menu, TileId(0), 0, 0);
    target.draw_tile_subrect(&graphics.menu, TileId(0), 0, 112, 320, 80, 0, 120);
    true
}

fn draw_questionnaire_background(
    target: &mut Framebuffer<'_>,
    ui: &GameplayUi,
    state: &UiState,
    first: usize,
    second: usize,
) -> bool {
    let Some(graphics) = &ui.graphics else {
        return false;
    };
    target.draw_tile(&graphics.abacus, TileId(0), 0, 0);
    draw_virtue_card(target, graphics, first, 12);
    draw_virtue_card(target, graphics, second, 218);
    for row in 0..state.question_round {
        let y = 24 + u32::try_from(row).expect("question row fits in u32") * 15;
        let selected_x =
            128 + u32::try_from(state.selected_virtues[row]).expect("virtue fits in u32") * 9;
        let rejected_x =
            128 + u32::try_from(state.rejected_virtues[row]).expect("virtue fits in u32") * 9;
        target.draw_tile_subrect(&graphics.abacus, TileId(0), 8, 187, 8, 12, selected_x, y);
        target.draw_tile_subrect(&graphics.abacus, TileId(0), 24, 187, 8, 12, rejected_x, y);
    }
    true
}

fn draw_virtue_card(
    target: &mut Framebuffer<'_>,
    graphics: &UiGraphics,
    virtue: usize,
    destination_x: u32,
) {
    let sheet = &graphics.cards[virtue / 2];
    let source_x = if virtue.is_multiple_of(2) { 12 } else { 218 };
    target.draw_tile_subrect(sheet, TileId(0), source_x, 12, 90, 124, destination_x, 12);
}

fn draw_centered(target: &mut Framebuffer<'_>, font: &BitmapFont, text: &[u8], y: u32) {
    let visible = text.len().min(40);
    let width =
        u32::try_from(visible).expect("centered text width fits in u32") * font.glyph_width();
    let x = (LOGICAL_WIDTH.saturating_sub(width)) / 2;
    target.draw_text(font, text, x, y, visible);
}

fn draw_wrapped_text(
    target: &mut Framebuffer<'_>,
    font: &BitmapFont,
    text: &str,
    x: u32,
    y: u32,
    width: usize,
    maximum_lines: usize,
) {
    let mut row = 0_usize;
    for source_line in text.lines() {
        let mut remaining = source_line.trim();
        while !remaining.is_empty() && row < maximum_lines {
            let split = if remaining.len() <= width {
                remaining.len()
            } else {
                remaining[..width]
                    .rfind(' ')
                    .filter(|split| *split > 0)
                    .unwrap_or(width)
            };
            let line = &remaining[..split];
            let line_y =
                y + u32::try_from(row).expect("wrapped row fits in u32") * font.glyph_height();
            target.draw_text(font, line.as_bytes(), x, line_y, width);
            remaining = remaining[split..].trim_start();
            row += 1;
        }
        if source_line.is_empty() {
            row += 1;
        }
    }
}

fn question_index(first: usize, second: usize) -> usize {
    debug_assert!(first < second && second < 8);
    let preceding = (0..first).map(|virtue| 7 - virtue).sum::<usize>();
    preceding + second - first - 1
}

fn wrap_message(message: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in message.split('\n') {
        let mut remaining = paragraph.trim();
        if remaining.is_empty() {
            lines.push(String::new());
            continue;
        }
        while remaining.chars().count() > width {
            let hard_split = remaining
                .char_indices()
                .nth(width)
                .map_or(remaining.len(), |(index, _)| index);
            let boundary_is_space = remaining[hard_split..]
                .chars()
                .next()
                .is_some_and(char::is_whitespace);
            let split = if boundary_is_space {
                hard_split
            } else {
                remaining[..hard_split]
                    .rfind(' ')
                    .filter(|index| *index > 0)
                    .unwrap_or(hard_split)
            };
            lines.push(remaining[..split].trim_end().to_owned());
            remaining = remaining[split..].trim_start();
        }
        if !remaining.is_empty() {
            lines.push(remaining.to_owned());
        }
    }
    lines
}

fn party_overview_line(index: usize, member: &PartyMemberSummary, active: bool) -> Vec<u8> {
    let mut line = Vec::with_capacity(STATS_WIDTH);
    line.push(b'1' + u8::try_from(index).expect("party index fits in u8"));
    line.push(if active { 0x08 } else { b'-' });
    line.extend(member.name.bytes().take(8));
    line.resize(11, b' ');
    line.extend(format!("{:>3}", member.hit_points).bytes());
    line.push(member.status.display_byte());
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(engine: &Engine) -> Vec<u8> {
        let stride = usize::try_from(LOGICAL_WIDTH).unwrap() * BYTES_PER_PIXEL;
        let mut pixels = vec![0; stride * usize::try_from(LOGICAL_HEIGHT).unwrap()];
        let mut framebuffer = Framebuffer::new(
            &mut pixels,
            LOGICAL_WIDTH,
            LOGICAL_HEIGHT,
            stride,
            PixelFormat::Rgba8,
        )
        .unwrap();
        engine.render(&mut framebuffer).unwrap();
        pixels
    }

    fn test_tiles() -> TileSet {
        TileSet::from_rgba8(
            1,
            1,
            vec![
                0, 0, 0, 255, 255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
                255, 0, 255, 255,
            ],
        )
        .unwrap()
    }

    fn test_rules() -> MovementRules {
        MovementRules::new(vec![TileRule::walkable(); 3]).unwrap()
    }

    fn test_encounter(hit_points: u16) -> EncounterDefinition {
        EncounterDefinition {
            name: "Rat".to_owned(),
            tile: TileId(1),
            surface_tiles: vec![TileId(0)],
            minimum_moves: 0,
            creature_count: 1,
            hit_points,
            combat_map: CombatMap {
                map: WorldMap::new(11, 11, vec![TileId(0); 121]).unwrap(),
                creature_starts: vec![Position { x: 5, y: 5 }, Position { x: 6, y: 5 }],
                party_starts: vec![Position { x: 5, y: 6 }, Position { x: 6, y: 6 }],
            },
        }
    }

    fn engine_in_test_combat(hit_points: u16) -> Engine {
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                WorldMap::new(16, 16, vec![TileId(0); 256]).unwrap(),
                Position { x: 8, y: 8 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();
        engine
            .install_encounter(test_encounter(hit_points))
            .unwrap();
        engine.party = PartyOverview {
            members: vec![PartyMemberSummary {
                name: "Avatar".to_owned(),
                hit_points: 100,
                status: PartyStatus::Good,
                combat_tile: TileId(2),
                weapon_name: "Staff".to_owned(),
                attack_damage: 16,
                attack_range: 1,
                attacks_through_party: false,
            }],
            food_hundredths: 0,
            gold: 0,
        };
        let party = engine.party.clone();
        let world = engine.world.as_mut().unwrap();
        world.surface_creatures.push(SurfaceCreature {
            encounter_index: 0,
            position: Position { x: 8, y: 8 },
        });
        assert!(begin_combat(world, &party, 0));
        world.combat.as_mut().unwrap().enemies.truncate(1);
        world.combat.as_mut().unwrap().enemies[0].hit_points = hit_points;
        engine
    }

    fn test_font() -> BitmapFont {
        let mut pixels = vec![0; FONT_GLYPH_COUNT * 8 * 8 * 4];
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.copy_from_slice(&[255, 255, 255, 255]);
        }
        BitmapFont::from_rgba8(pixels).unwrap()
    }

    fn solid_image(color: [u8; 4]) -> TileSet {
        TileSet::from_rgba8(320, 200, color.repeat(320 * 200)).unwrap()
    }

    #[test]
    fn rejects_a_short_buffer() {
        let mut pixels = vec![0; 15];
        let error = Framebuffer::new(&mut pixels, 2, 2, 8, PixelFormat::Rgba8).unwrap_err();

        assert_eq!(
            error,
            RenderError::BufferTooSmall {
                required: 16,
                actual: 15
            }
        );
    }

    #[test]
    fn tile_set_exposes_rgba_pixels() {
        let tiles = TileSet::from_rgba8(1, 1, vec![1, 2, 3, 255, 4, 5, 6, 255]).unwrap();

        assert_eq!(tiles.len(), 2);
        assert_eq!(tiles.pixel(0, 0, 0), Some([1, 2, 3, 255]));
        assert_eq!(tiles.pixel(1, 0, 0), Some([4, 5, 6, 255]));
        assert_eq!(tiles.pixel(2, 0, 0), None);
    }

    #[test]
    fn world_map_wraps_both_axes() {
        let map = WorldMap::new(2, 2, vec![TileId(0), TileId(1), TileId(2), TileId(3)]).unwrap();

        assert_eq!(map.tile_wrapped(0, 0), TileId(0));
        assert_eq!(map.tile_wrapped(-1, 0), TileId(1));
        assert_eq!(map.tile_wrapped(0, -1), TileId(2));
        assert_eq!(map.tile_wrapped(2, 2), TileId(0));
    }

    #[test]
    fn rendering_without_imported_data_is_black() {
        let frame = render(&Engine::new());

        assert!(frame.chunks_exact(4).all(|pixel| pixel == [0, 0, 0, 255]));
    }

    #[test]
    fn tactical_attacks_defeat_an_encounter_and_remove_its_surface_creature() {
        let mut engine = engine_in_test_combat(32);

        assert!(engine.in_combat());
        assert_eq!(engine.update(Action::Attack), ActionOutcome::UiChanged);
        assert_eq!(engine.update(Action::MoveNorth), ActionOutcome::Attacked);
        assert!(engine.in_combat());
        engine.update(Action::Attack);
        assert_eq!(engine.update(Action::MoveNorth), ActionOutcome::CombatWon);

        assert!(!engine.in_combat());
        assert!(engine.world.as_ref().unwrap().surface_creatures.is_empty());
        assert!(
            engine
                .messages()
                .iter()
                .any(|message| message == "Victory!")
        );
    }

    #[test]
    fn imported_move_count_drives_surface_era_state() {
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                WorldMap::new(1, 1, vec![TileId(0)]).unwrap(),
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();

        engine.set_move_count(30_001).unwrap();

        assert_eq!(engine.world.as_ref().unwrap().moves, 30_001);
    }

    #[test]
    fn original_encounter_rolls_respect_party_limit_and_hp_floor() {
        let mut saw_large_group_roll = false;
        for seed in 1..=256 {
            let mut state = seed;
            let count = initial_enemy_count(&mut state, 10, 8);
            assert!((1..=16).contains(&count));
            saw_large_group_roll |= count > 10;

            let hp = initial_enemy_hit_points(&mut state, 80);
            assert!((40..=127).contains(&hp));
        }
        assert!(saw_large_group_roll);

        for seed in 1..=256 {
            let mut state = seed;
            assert!(initial_enemy_count(&mut state, 12, 1) <= 2);
        }
    }

    #[test]
    fn combat_creatures_advance_through_four_shape_frames() {
        let mut engine = engine_in_test_combat(32);
        let initial_frame = engine
            .world
            .as_ref()
            .unwrap()
            .combat
            .as_ref()
            .unwrap()
            .enemies[0]
            .frame;
        let enemy_pixel = (5 + usize::try_from(LOGICAL_WIDTH).unwrap() * 5) * BYTES_PER_PIXEL;
        let initial_render = render(&engine);
        assert_eq!(
            &initial_render[enemy_pixel..enemy_pixel + BYTES_PER_PIXEL],
            &[255, 0, 0, 255]
        );

        let changed = (0..16).any(|_| engine.advance_animation());

        assert!(changed);
        let frame = engine
            .world
            .as_ref()
            .unwrap()
            .combat
            .as_ref()
            .unwrap()
            .enemies[0]
            .frame;
        assert_eq!(frame, (initial_frame + 1) % 4);
        let animated_render = render(&engine);
        assert_eq!(
            &animated_render[enemy_pixel..enemy_pixel + BYTES_PER_PIXEL],
            &[0, 255, 0, 255]
        );
    }

    #[test]
    fn combat_uses_original_focus_marker_and_weapon_announcement() {
        let mut engine = engine_in_test_combat(32);

        engine.announce_combat();

        assert_eq!(
            party_overview_line(0, &engine.party.members[0], true)[..2],
            [b'1', 0x08]
        );
        let messages = engine.messages().join(" ");
        assert!(messages.contains("**** COMBAT ****"));
        assert!(messages.contains("Avatar with Staff"));
    }

    #[test]
    fn fleeing_keeps_the_surface_encounter_available() {
        let mut engine = engine_in_test_combat(32);

        assert_eq!(engine.update(Action::Cancel), ActionOutcome::FledCombat);

        assert!(!engine.in_combat());
        assert_eq!(engine.world.as_ref().unwrap().surface_creatures.len(), 1);
    }

    #[test]
    fn party_members_take_turns_before_the_enemy_round() {
        let mut engine = engine_in_test_combat(48);
        engine.party.members.push(PartyMemberSummary {
            name: "Iolo".to_owned(),
            hit_points: 100,
            status: PartyStatus::Good,
            combat_tile: TileId(2),
            weapon_name: "Sling".to_owned(),
            attack_damage: 16,
            attack_range: 11,
            attacks_through_party: false,
        });
        engine.world.as_mut().unwrap().encounters[0].creature_count = 2;
        let party = engine.party.clone();
        let world = engine.world.as_mut().unwrap();
        world.combat = None;
        assert!(begin_combat(world, &party, 0));
        let enemy_positions = world
            .combat
            .as_ref()
            .unwrap()
            .enemies
            .iter()
            .map(|enemy| enemy.position)
            .collect::<Vec<_>>();

        engine.update(Action::Confirm);

        let combat = engine.world.as_ref().unwrap().combat.as_ref().unwrap();
        assert_eq!(combat.active_party_slot, 1);
        assert_eq!(
            combat
                .enemies
                .iter()
                .map(|enemy| enemy.position)
                .collect::<Vec<_>>(),
            enemy_positions
        );
        assert_eq!(engine.party().members[0].hit_points, 100);
        assert_eq!(engine.party().members[1].hit_points, 100);

        engine.update(Action::Confirm);

        let combat = engine.world.as_ref().unwrap().combat.as_ref().unwrap();
        assert_eq!(combat.active_party_slot, 0);
        assert!(
            engine
                .messages()
                .iter()
                .filter(|message| message.starts_with("Rat "))
                .count()
                >= 1
        );
    }

    #[test]
    fn missile_attacks_cross_the_battlefield() {
        let mut engine = engine_in_test_combat(32);
        engine.party.members[0].attack_range = 11;
        engine
            .world
            .as_mut()
            .unwrap()
            .combat
            .as_mut()
            .unwrap()
            .enemies[0]
            .position = Position { x: 5, y: 1 };

        engine.update(Action::Attack);
        assert_eq!(engine.update(Action::MoveNorth), ActionOutcome::Attacked);

        assert_eq!(
            engine
                .world
                .as_ref()
                .unwrap()
                .combat
                .as_ref()
                .unwrap()
                .enemies[0]
                .hit_points,
            16
        );
    }

    #[test]
    fn surface_spawning_selects_from_all_eligible_creatures() {
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                WorldMap::new(16, 16, vec![TileId(0); 256]).unwrap(),
                Position { x: 8, y: 8 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();
        engine.install_encounter(test_encounter(32)).unwrap();
        let mut bat = test_encounter(32);
        bat.name = "Bat".to_owned();
        bat.tile = TileId(2);
        engine.install_encounter(bat).unwrap();
        let world = engine.world.as_mut().unwrap();
        world.moves = 100;
        let mut selected = std::collections::HashSet::new();

        for _ in 0..32 {
            spawn_surface_creature(world);
            let creature = world.surface_creatures.pop().unwrap();
            selected.insert(world.encounters[creature.encounter_index].name.clone());
        }

        assert_eq!(
            selected,
            std::collections::HashSet::from(["Rat".to_owned(), "Bat".to_owned()])
        );
    }

    #[test]
    fn leaving_the_map_retreats_the_last_party_member() {
        let mut engine = engine_in_test_combat(32);
        engine
            .world
            .as_mut()
            .unwrap()
            .combat
            .as_mut()
            .unwrap()
            .party_members[0]
            .position = Position { x: 5, y: 10 };

        assert_eq!(engine.update(Action::MoveSouth), ActionOutcome::FledCombat);

        assert!(!engine.in_combat());
        assert_eq!(engine.world.as_ref().unwrap().surface_creatures.len(), 1);
        assert!(
            engine
                .messages()
                .iter()
                .any(|message| message == "Party fled!")
        );
    }

    #[test]
    fn adjacent_enemies_damage_canonical_party_state() {
        let mut engine = engine_in_test_combat(48);

        engine.update(Action::Attack);
        assert_eq!(engine.update(Action::MoveNorth), ActionOutcome::Attacked);

        assert!(engine.party().members[0].hit_points < 100);
        assert!(
            engine
                .messages()
                .iter()
                .any(|message| message.contains("hits Avatar"))
        );
    }

    #[test]
    fn a_lethal_enemy_attack_ends_combat_and_marks_the_member_dead() {
        let mut engine = engine_in_test_combat(1_000);
        engine.party.members[0].hit_points = 1;

        engine.update(Action::Attack);
        assert_eq!(
            engine.update(Action::MoveNorth),
            ActionOutcome::PartyDefeated
        );

        assert!(!engine.in_combat());
        assert_eq!(engine.party().members[0].hit_points, 0);
        assert_eq!(engine.party().members[0].status, PartyStatus::Dead);
        assert_eq!(engine.world.as_ref().unwrap().surface_creatures.len(), 1);
        assert!(
            engine
                .messages()
                .iter()
                .any(|message| message == "Party defeated!")
        );
    }

    #[test]
    fn movement_updates_the_real_world_position_and_frame() {
        let map = WorldMap::new(3, 1, vec![TileId(0), TileId(1), TileId(0)]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();
        let before = render(&engine);

        let outcome = engine.update(Action::MoveEast);

        assert_eq!(
            outcome,
            ActionOutcome::Moved {
                from: Position { x: 0, y: 0 },
                to: Position { x: 1, y: 0 }
            }
        );
        assert_eq!(engine.position(), Some(Position { x: 1, y: 0 }));
        assert_ne!(render(&engine), before);
    }

    #[test]
    fn movement_wraps_at_world_edges() {
        let map = WorldMap::new(3, 2, vec![TileId(0); 6]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();

        engine.update(Action::MoveWest);
        engine.update(Action::MoveNorth);

        assert_eq!(engine.position(), Some(Position { x: 2, y: 1 }));
    }

    #[test]
    fn enters_each_installed_location_at_its_own_overworld_entrance() {
        let map = WorldMap::new(3, 1, vec![TileId(0); 3]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();
        for (id, name, entrance, start) in [
            (
                LocationId(1),
                "Alpha",
                Position { x: 0, y: 0 },
                Position { x: 0, y: 0 },
            ),
            (
                LocationId(2),
                "Beta",
                Position { x: 1, y: 0 },
                Position { x: 1, y: 1 },
            ),
        ] {
            engine
                .install_location(LocationMap {
                    id,
                    name: name.to_owned(),
                    overworld_entrance: Some(entrance),
                    start,
                    border_tile: TileId(0),
                    map: WorldMap::new(2, 2, vec![TileId(0); 4]).unwrap(),
                    people: Vec::new(),
                    portals: Vec::new(),
                })
                .unwrap();
        }

        assert_eq!(
            engine.update(Action::Confirm),
            ActionOutcome::EnteredLocation
        );
        assert_eq!(engine.position(), Some(Position { x: 0, y: 0 }));
        assert_eq!(
            engine.update(Action::MoveWest),
            ActionOutcome::ExitedLocation
        );
        engine.update(Action::MoveEast);
        assert_eq!(
            engine.update(Action::Confirm),
            ActionOutcome::EnteredLocation
        );

        let world = engine.world.as_ref().unwrap();
        assert_eq!(active_location_name(world), Some("Beta"));
        assert_eq!(engine.position(), Some(Position { x: 1, y: 1 }));
    }

    #[test]
    fn traverses_bidirectional_portals_without_exiting_internal_maps() {
        let map = WorldMap::new(3, 3, vec![TileId(0); 9]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 1, y: 1 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();
        engine
            .install_location(LocationMap {
                id: LocationId(1),
                name: "First Floor".to_owned(),
                overworld_entrance: Some(Position { x: 1, y: 1 }),
                start: Position { x: 1, y: 1 },
                border_tile: TileId(0),
                map: WorldMap::new(3, 3, vec![TileId(0); 9]).unwrap(),
                people: Vec::new(),
                portals: vec![LocationPortal {
                    position: Position { x: 1, y: 1 },
                    destination: LocationId(2),
                    destination_position: Position { x: 0, y: 0 },
                }],
            })
            .unwrap();
        engine
            .install_location(LocationMap {
                id: LocationId(2),
                name: "Second Floor".to_owned(),
                overworld_entrance: None,
                start: Position { x: 0, y: 0 },
                border_tile: TileId(0),
                map: WorldMap::new(3, 3, vec![TileId(0); 9]).unwrap(),
                people: Vec::new(),
                portals: vec![LocationPortal {
                    position: Position { x: 0, y: 0 },
                    destination: LocationId(1),
                    destination_position: Position { x: 1, y: 1 },
                }],
            })
            .unwrap();

        assert_eq!(
            engine.update(Action::Confirm),
            ActionOutcome::EnteredLocation
        );
        assert_eq!(
            engine.update(Action::Confirm),
            ActionOutcome::TraversedPortal
        );
        assert_eq!(engine.position(), Some(Position { x: 0, y: 0 }));
        assert!(matches!(
            engine.update(Action::MoveWest),
            ActionOutcome::Blocked { .. }
        ));
        assert_eq!(
            engine.update(Action::Confirm),
            ActionOutcome::TraversedPortal
        );

        let world = engine.world.as_ref().unwrap();
        assert_eq!(active_location_name(world), Some("First Floor"));
        assert_eq!(engine.position(), Some(Position { x: 1, y: 1 }));
    }

    #[test]
    fn pursuing_people_advance_toward_the_avatar_after_a_turn() {
        let map = WorldMap::new(3, 3, vec![TileId(0); 9]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 1, y: 1 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();
        engine
            .install_location(LocationMap {
                id: LocationId(1),
                name: "Test".to_owned(),
                overworld_entrance: Some(Position { x: 1, y: 1 }),
                start: Position { x: 0, y: 2 },
                border_tile: TileId(0),
                map: WorldMap::new(5, 5, vec![TileId(0); 25]).unwrap(),
                people: vec![LocationPerson {
                    tile: TileId(2),
                    position: Position { x: 4, y: 2 },
                    movement: PersonMovement::AttackAvatar,
                    dialogue: None,
                }],
                portals: Vec::new(),
            })
            .unwrap();
        engine.update(Action::Confirm);

        engine.update(Action::MoveNorth);

        let world = engine.world.as_ref().unwrap();
        let active = world.active_location.unwrap();
        let person = &world.locations[active.index].people[0];
        let avatar_distance = person.position.x.abs_diff(active.position.x)
            + person.position.y.abs_diff(active.position.y);
        assert_eq!(avatar_distance, 4);
    }

    #[test]
    fn pursuing_people_do_not_step_onto_the_avatar() {
        let map = WorldMap::new(3, 3, vec![TileId(0); 9]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 1, y: 1 },
                TileId(2),
                TransportMode::Foot,
                MovementRules::new(vec![
                    TileRule::walkable(),
                    TileRule::blocked(),
                    TileRule::walkable(),
                ])
                .unwrap(),
            )
            .unwrap();
        engine
            .install_location(LocationMap {
                id: LocationId(1),
                name: "Test".to_owned(),
                overworld_entrance: Some(Position { x: 1, y: 1 }),
                start: Position { x: 2, y: 1 },
                border_tile: TileId(0),
                map: WorldMap::new(
                    4,
                    3,
                    vec![
                        TileId(0),
                        TileId(0),
                        TileId(1),
                        TileId(0),
                        TileId(0),
                        TileId(0),
                        TileId(0),
                        TileId(0),
                        TileId(0),
                        TileId(0),
                        TileId(0),
                        TileId(0),
                    ],
                )
                .unwrap(),
                people: vec![LocationPerson {
                    tile: TileId(2),
                    position: Position { x: 3, y: 1 },
                    movement: PersonMovement::AttackAvatar,
                    dialogue: None,
                }],
                portals: Vec::new(),
            })
            .unwrap();
        engine.update(Action::Confirm);

        assert!(matches!(
            engine.update(Action::MoveNorth),
            ActionOutcome::Blocked { .. }
        ));

        let world = engine.world.as_ref().unwrap();
        let active = world.active_location.unwrap();
        assert_eq!(active.position, Position { x: 2, y: 1 });
        assert_eq!(
            world.locations[active.index].people[0].position,
            Position { x: 3, y: 1 }
        );
    }

    #[test]
    fn enters_a_bounded_location_and_exits_to_the_overworld() {
        let map = WorldMap::new(3, 3, vec![TileId(0); 9]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 1, y: 1 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();
        engine
            .install_location(LocationMap {
                id: LocationId(1),
                name: "Britain".to_owned(),
                overworld_entrance: Some(Position { x: 1, y: 1 }),
                start: Position { x: 0, y: 1 },
                border_tile: TileId(0),
                map: WorldMap::new(2, 2, vec![TileId(0); 4]).unwrap(),
                people: vec![LocationPerson {
                    tile: TileId(2),
                    position: Position { x: 1, y: 1 },
                    movement: PersonMovement::Fixed,
                    dialogue: Some(PersonDialogue {
                        name: "Iolo".to_owned(),
                        pronoun: "He".to_owned(),
                        description: "a bard".to_owned(),
                        job: "I sing.".to_owned(),
                        health: "I am well.".to_owned(),
                        topics: Vec::new(),
                        follow_up: Some(DialogueTrigger::Job),
                        question: "Dost thou agree?".to_owned(),
                        yes: "Indeed.".to_owned(),
                        no: "Alas.".to_owned(),
                    }),
                }],
                portals: Vec::new(),
            })
            .unwrap();

        assert_eq!(
            engine.update(Action::Confirm),
            ActionOutcome::EnteredLocation
        );
        assert_eq!(engine.position(), Some(Position { x: 0, y: 1 }));
        assert_eq!(engine.update(Action::Talk), ActionOutcome::Talked);
        assert_eq!(engine.update(Action::MoveEast), ActionOutcome::Talked);
        for character in "name".chars() {
            engine.update(Action::Text(character));
        }
        engine.update(Action::Confirm);
        assert!(engine.messages().iter().any(|message| message == "Iolo"));
        for character in "job".chars() {
            engine.update(Action::Text(character));
        }
        engine.update(Action::Confirm);
        engine.update(Action::Text('y'));
        engine.update(Action::Confirm);
        assert!(engine.messages().iter().any(|message| message == "Indeed."));
        for character in "bye".chars() {
            engine.update(Action::Text(character));
        }
        engine.update(Action::Confirm);
        assert_eq!(
            engine.update(Action::MoveWest),
            ActionOutcome::ExitedLocation
        );
        assert_eq!(engine.position(), Some(Position { x: 1, y: 1 }));
    }

    #[test]
    fn command_messages_wrap_without_losing_the_last_character() {
        assert_eq!(
            wrap_message("1234567890123456Z", 16),
            ["1234567890123456", "Z"]
        );
        assert_eq!(wrap_message("exactly sixteen!", 16), ["exactly sixteen!"]);
        assert_eq!(
            wrap_message("A sentence wraps cleanly", 16),
            ["A sentence wraps", "cleanly"]
        );
    }

    #[test]
    fn blocked_terrain_does_not_change_position() {
        let map = WorldMap::new(2, 1, vec![TileId(0), TileId(1)]).unwrap();
        let rules = MovementRules::new(vec![TileRule::walkable(), TileRule::blocked()]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Foot,
                rules,
            )
            .unwrap();

        let outcome = engine.update(Action::MoveEast);

        assert_eq!(
            outcome,
            ActionOutcome::Blocked {
                destination: Position { x: 1, y: 0 },
                tile: TileId(1)
            }
        );
        assert_eq!(engine.position(), Some(Position { x: 0, y: 0 }));
        assert_eq!(engine.messages(), ["East", "Blocked!"]);
    }

    #[test]
    fn ships_use_sailable_instead_of_walkable() {
        let map = WorldMap::new(2, 1, vec![TileId(0), TileId(1)]).unwrap();
        let rules = MovementRules::new(vec![
            TileRule::blocked().with_sailable(true),
            TileRule::blocked().with_sailable(true),
        ])
        .unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Ship,
                rules,
            )
            .unwrap();

        let outcome = engine.update(Action::MoveEast);

        assert!(matches!(outcome, ActionOutcome::Moved { .. }));
    }

    #[test]
    fn directional_rules_apply_to_entering_and_leaving_tiles() {
        let map = WorldMap::new(1, 3, vec![TileId(0), TileId(1), TileId(0)]).unwrap();
        let rules = MovementRules::new(vec![
            TileRule::walkable(),
            TileRule::walkable()
                .block_walk_on(Direction::South)
                .block_walk_off(Direction::North),
        ])
        .unwrap();
        let mut entering = Engine::new();
        entering
            .load_world(
                test_tiles(),
                map.clone(),
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Foot,
                rules.clone(),
            )
            .unwrap();
        let mut leaving = Engine::new();
        leaving
            .load_world(
                test_tiles(),
                map,
                Position { x: 0, y: 1 },
                TileId(2),
                TransportMode::Foot,
                rules,
            )
            .unwrap();

        assert!(matches!(
            entering.update(Action::MoveSouth),
            ActionOutcome::Blocked { .. }
        ));
        assert!(matches!(
            leaving.update(Action::MoveNorth),
            ActionOutcome::Blocked { .. }
        ));
    }

    #[test]
    fn direct_balloon_input_does_not_move_the_party() {
        let map = WorldMap::new(2, 1, vec![TileId(0), TileId(0)]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Balloon,
                test_rules(),
            )
            .unwrap();

        let outcome = engine.update(Action::MoveEast);

        assert!(matches!(outcome, ActionOutcome::Blocked { .. }));
        assert_eq!(engine.position(), Some(Position { x: 0, y: 0 }));
    }

    #[test]
    fn gameplay_ui_renders_imported_party_data() {
        let mut engine = Engine::new();
        engine.install_gameplay_ui(
            test_font(),
            PartyOverview {
                members: vec![PartyMemberSummary {
                    name: "Iolo".to_owned(),
                    hit_points: 300,
                    status: PartyStatus::Good,
                    combat_tile: TileId(2),
                    weapon_name: "Staff".to_owned(),
                    attack_damage: 16,
                    attack_range: 1,
                    attacks_through_party: false,
                }],
                food_hundredths: 12_300,
                gold: 42,
            },
        );
        assert_eq!(engine.ui_mode(), UiMode::StartupMenu);
        assert_eq!(engine.update(Action::Confirm), ActionOutcome::UiChanged);

        let frame = render(&engine);
        let status_pixel = (usize::try_from(STATS_X).unwrap()
            + usize::try_from(LOGICAL_WIDTH).unwrap() * 8)
            * BYTES_PER_PIXEL;

        assert_eq!(&frame[status_pixel..status_pixel + 4], &[255; 4]);
    }

    #[test]
    fn gameplay_frame_surrounds_the_offset_world_viewport() {
        let map = WorldMap::new(1, 1, vec![TileId(0)]).unwrap();
        let tile_pixels = [[0, 0, 0, 255], [255, 0, 0, 255], [0, 255, 0, 255]]
            .into_iter()
            .flat_map(|color| color.repeat(16 * 16))
            .collect::<Vec<_>>();
        let mut engine = Engine::new();
        engine
            .load_world(
                TileSet::from_rgba8(16, 16, tile_pixels).unwrap(),
                map,
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();
        engine.install_gameplay_ui(
            test_font(),
            PartyOverview {
                members: vec![PartyMemberSummary {
                    name: "Iolo".to_owned(),
                    hit_points: 300,
                    status: PartyStatus::Good,
                    combat_tile: TileId(2),
                    weapon_name: "Staff".to_owned(),
                    attack_damage: 16,
                    attack_range: 1,
                    attacks_through_party: false,
                }],
                food_hundredths: 12_300,
                gold: 42,
            },
        );
        let blank = solid_image([0, 0, 0, 255]);
        engine.install_ui_graphics(UiGraphics {
            gameplay_frame: solid_image([0, 0, 255, 255]),
            menu: blank.clone(),
            abacus: blank.clone(),
            cards: [blank.clone(), blank.clone(), blank.clone(), blank],
        });
        engine.update(Action::Confirm);

        let frame = render(&engine);
        let pixel = |x: usize, y: usize| {
            let offset = (y * usize::try_from(LOGICAL_WIDTH).unwrap() + x) * BYTES_PER_PIXEL;
            <[u8; 4]>::try_from(&frame[offset..offset + BYTES_PER_PIXEL]).unwrap()
        };

        assert_eq!(pixel(0, 0), [0, 0, 255, 255]);
        assert_eq!(pixel(8, 8), [0, 0, 0, 255]);
        assert_eq!(pixel(88, 88), [0, 255, 0, 255]);
    }

    #[test]
    fn new_game_menu_reaches_gameplay_through_the_questionnaire() {
        let map = WorldMap::new(2, 1, vec![TileId(0), TileId(0)]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();
        engine.install_gameplay_ui(
            test_font(),
            PartyOverview {
                members: Vec::new(),
                food_hundredths: 0,
                gold: 0,
            },
        );
        engine.install_new_game_content(NewGameContent {
            questions: vec!["A) First\nB) Second".to_owned(); 28],
            professions: std::array::from_fn(|_| NewGameProfession {
                position: Position { x: 1, y: 0 },
                hit_points: 200,
                combat_tile: TileId(2),
                weapon_name: "Staff".to_owned(),
                attack_damage: 16,
                attack_range: 1,
                attacks_through_party: false,
            }),
            food_hundredths: 30_000,
            gold: 200,
        });

        engine.update(Action::Confirm);
        assert_eq!(engine.ui_mode(), UiMode::NewGameName);
        engine.update(Action::Text('A'));
        engine.update(Action::Confirm);
        assert_eq!(engine.ui_mode(), UiMode::NewGameSex);
        engine.update(Action::Confirm);
        assert_eq!(engine.ui_mode(), UiMode::NewGameQuestions);
        for _ in 0..7 {
            engine.update(Action::Confirm);
        }

        assert_eq!(engine.ui_mode(), UiMode::Gameplay);
        assert_eq!(engine.position(), Some(Position { x: 1, y: 0 }));
    }

    #[test]
    fn shelby_questionnaire_route_selects_compassion() {
        let map = WorldMap::new(8, 1, vec![TileId(0); 8]).unwrap();
        let mut engine = Engine::new();
        engine
            .load_world(
                test_tiles(),
                map,
                Position { x: 0, y: 0 },
                TileId(2),
                TransportMode::Foot,
                test_rules(),
            )
            .unwrap();
        engine.install_gameplay_ui(
            test_font(),
            PartyOverview {
                members: Vec::new(),
                food_hundredths: 0,
                gold: 0,
            },
        );
        engine.install_new_game_content(NewGameContent {
            questions: vec!["A) First\nB) Second".to_owned(); 28],
            professions: std::array::from_fn(|index| NewGameProfession {
                position: Position {
                    x: u32::try_from(index).unwrap(),
                    y: 0,
                },
                hit_points: 200,
                combat_tile: TileId(2),
                weapon_name: "Staff".to_owned(),
                attack_damage: 16,
                attack_range: 1,
                attacks_through_party: false,
            }),
            food_hundredths: 30_000,
            gold: 200,
        });

        engine.update(Action::Confirm);
        for character in "Shelby".chars() {
            engine.update(Action::Text(character));
        }
        engine.update(Action::Confirm);
        engine.update(Action::Confirm);
        for answer in ['A', 'A', 'A', 'A', 'A', 'B', 'A'] {
            engine.update(Action::Text(answer));
        }

        assert_eq!(engine.ui_mode(), UiMode::Gameplay);
        assert_eq!(engine.position(), Some(Position { x: 1, y: 0 }));
    }
}
