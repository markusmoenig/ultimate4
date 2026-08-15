//! Detection and parsing support for DOS releases of Ultima IV.

use std::error::Error;
use std::fmt::{self, Display, Formatter, Write as _};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};
use ultimate4_core::{
    BitmapFont, BitmapFontError, CombatMap, DialogueTopic, DialogueTrigger, Direction,
    EncounterDefinition, LocationId, LocationMap, LocationPerson, LocationPortal, MovementRules,
    MovementRulesError, NewGameContent, NewGameProfession, PartyMemberSummary, PartyOverview,
    PartyStatus, PersonDialogue, PersonMovement, Position, TileId, TileRule, TileSet, TileSetError,
    TransportMode, UiGraphics, WorldMap, WorldMapError,
};

const GOG_GAME_ID: &str = "1207658962";
const GOG_BUILD_ID: &str = "52484136091631121";

pub const EGA_TILE_WIDTH: u32 = 16;
pub const EGA_TILE_HEIGHT: u32 = 16;
pub const EGA_TILE_COUNT: usize = 256;
const EGA_BYTES_PER_TILE: usize = 128;
const SHAPES_EGA_SIZE: usize = EGA_TILE_COUNT * EGA_BYTES_PER_TILE;
const CHARSET_EGA_SIZE: usize = 8_192;
const INTRO_QUESTIONS_OFFSET: usize = 17_444;
const INTRO_QUESTION_COUNT: usize = 28;
const INTRO_IMAGE_WIDTH: u32 = 320;
const INTRO_IMAGE_HEIGHT: u32 = 200;
const INTRO_IMAGE_PACKED_SIZE: usize = 32_000;
const WORLD_MAP_SIZE: usize = 65_536;
const WORLD_MAP_WIDTH: u32 = 256;
const WORLD_MAP_HEIGHT: u32 = 256;
const WORLD_CHUNK_SIZE: usize = 32;
const WORLD_CHUNKS_PER_ROW: usize = 8;
const COMBAT_MAP_WIDTH: u32 = 11;
const COMBAT_MAP_HEIGHT: u32 = 11;
const COMBAT_MAP_SIZE: usize = 192;
const COMBAT_TILE_COUNT: usize = 121;
const COMBAT_CREATURE_COUNT: usize = 16;
const COMBAT_PARTY_COUNT: usize = 8;
const COMBAT_CREATURE_X_OFFSET: usize = 0x00;
const COMBAT_CREATURE_Y_OFFSET: usize = 0x10;
const COMBAT_PARTY_X_OFFSET: usize = 0x20;
const COMBAT_PARTY_Y_OFFSET: usize = 0x28;
const COMBAT_TILES_OFFSET: usize = 0x40;

#[derive(Clone, Copy)]
struct DosBattlefieldSpec {
    surface_tile: TileId,
    file: &'static str,
}

const DOS_SURFACE_BATTLEFIELDS: &[DosBattlefieldSpec] = &[
    DosBattlefieldSpec {
        surface_tile: TileId(3),
        file: "MARSH.CON",
    },
    DosBattlefieldSpec {
        surface_tile: TileId(4),
        file: "GRASS.CON",
    },
    DosBattlefieldSpec {
        surface_tile: TileId(5),
        file: "BRUSH.CON",
    },
    DosBattlefieldSpec {
        surface_tile: TileId(6),
        file: "FOREST.CON",
    },
    DosBattlefieldSpec {
        surface_tile: TileId(7),
        file: "HILL.CON",
    },
];

#[derive(Clone, Copy)]
struct DosCreatureSpec {
    name: &'static str,
    tile: TileId,
    minimum_moves: u32,
    creature_count: usize,
    hit_points: u16,
}

const DOS_SURFACE_CREATURES: &[DosCreatureSpec] = &[
    DosCreatureSpec {
        name: "Orc",
        tile: TileId(192),
        minimum_moves: 0,
        creature_count: 10,
        hit_points: 80,
    },
    DosCreatureSpec {
        name: "Skeleton",
        tile: TileId(196),
        minimum_moves: 0,
        creature_count: 12,
        hit_points: 48,
    },
    DosCreatureSpec {
        name: "Rogue",
        tile: TileId(200),
        minimum_moves: 0,
        creature_count: 10,
        hit_points: 80,
    },
    DosCreatureSpec {
        name: "Python",
        tile: TileId(204),
        minimum_moves: 0,
        creature_count: 12,
        hit_points: 48,
    },
    DosCreatureSpec {
        name: "Ettin",
        tile: TileId(208),
        minimum_moves: 20_001,
        creature_count: 6,
        hit_points: 112,
    },
    DosCreatureSpec {
        name: "Headless",
        tile: TileId(212),
        minimum_moves: 20_001,
        creature_count: 8,
        hit_points: 64,
    },
    DosCreatureSpec {
        name: "Cyclops",
        tile: TileId(216),
        minimum_moves: 20_001,
        creature_count: 6,
        hit_points: 128,
    },
    DosCreatureSpec {
        name: "Wisp",
        tile: TileId(220),
        minimum_moves: 20_001,
        creature_count: 12,
        hit_points: 64,
    },
    DosCreatureSpec {
        name: "Mage",
        tile: TileId(224),
        minimum_moves: 30_001,
        creature_count: 6,
        hit_points: 176,
    },
    DosCreatureSpec {
        name: "Liche",
        tile: TileId(228),
        minimum_moves: 30_001,
        creature_count: 4,
        hit_points: 192,
    },
    DosCreatureSpec {
        name: "Lava Lizard",
        tile: TileId(232),
        minimum_moves: 30_001,
        creature_count: 8,
        hit_points: 96,
    },
    DosCreatureSpec {
        name: "Zorn",
        tile: TileId(236),
        minimum_moves: 30_001,
        creature_count: 4,
        hit_points: 240,
    },
    DosCreatureSpec {
        name: "Daemon",
        tile: TileId(240),
        minimum_moves: 30_001,
        creature_count: 6,
        hit_points: 112,
    },
    DosCreatureSpec {
        name: "Hydra",
        tile: TileId(244),
        minimum_moves: 30_001,
        creature_count: 4,
        hit_points: 208,
    },
    DosCreatureSpec {
        name: "Dragon",
        tile: TileId(248),
        minimum_moves: 30_001,
        creature_count: 4,
        hit_points: 224,
    },
    DosCreatureSpec {
        name: "Balron",
        tile: TileId(252),
        minimum_moves: 30_001,
        creature_count: 1,
        hit_points: 255,
    },
];
const CITY_MAP_WIDTH: u32 = 32;
const CITY_MAP_HEIGHT: u32 = 32;
const CITY_MAP_SIZE: usize = 1_024;
const CITY_PERSON_COUNT: usize = 32;
const CITY_PERSON_TILE_OFFSET: usize = 0x400;
const CITY_PERSON_X_OFFSET: usize = 0x420;
const CITY_PERSON_Y_OFFSET: usize = 0x440;
const CITY_PERSON_MOVEMENT_OFFSET: usize = 0x4c0;
const CITY_PERSON_CONVERSATION_OFFSET: usize = 0x4e0;
const CITY_FILE_SIZE: usize = 1_280;
const TALK_RECORD_SIZE: usize = 288;
const PARTY_STATE_SIZE: usize = 502;
const PARTY_MOVES_OFFSET: usize = 0x0004;
const PARTY_X_OFFSET: usize = 0x1d4;
const PARTY_Y_OFFSET: usize = 0x1d5;
const PARTY_MEMBERS_OFFSET: usize = 0x1d8;
const PARTY_TRANSPORT_OFFSET: usize = 0x1da;
const PARTY_LOCATION_OFFSET: usize = 0x1f4;
const PARTY_HEADER_SIZE: usize = 8;
const PARTY_MEMBER_RECORD_SIZE: usize = 39;
const PARTY_MEMBER_COUNT: usize = 8;
const PARTY_FOOD_OFFSET: usize = 0x140;
const PARTY_GOLD_OFFSET: usize = 0x144;

/// DOS files and placement for one town, castle, or internal floor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DosLocationSpec {
    pub id: LocationId,
    pub name: &'static str,
    pub map_file: &'static str,
    pub talk_file: &'static str,
    pub overworld_entrance: Option<Position>,
    pub start: Position,
    pub border_tile: TileId,
    pub portals: &'static [LocationPortal],
}

const BRITANNIA_FIRST_FLOOR_PORTALS: &[LocationPortal] = &[
    LocationPortal {
        position: Position { x: 3, y: 3 },
        destination: LocationId(56),
        destination_position: Position { x: 3, y: 3 },
    },
    LocationPortal {
        position: Position { x: 27, y: 3 },
        destination: LocationId(56),
        destination_position: Position { x: 27, y: 3 },
    },
];

const BRITANNIA_SECOND_FLOOR_PORTALS: &[LocationPortal] = &[
    LocationPortal {
        position: Position { x: 3, y: 3 },
        destination: LocationId(1),
        destination_position: Position { x: 3, y: 3 },
    },
    LocationPortal {
        position: Position { x: 27, y: 3 },
        destination: LocationId(1),
        destination_position: Position { x: 27, y: 3 },
    },
];

/// Every DOS town, castle, and currently connected internal floor.
pub const DOS_LOCATIONS: &[DosLocationSpec] = &[
    DosLocationSpec {
        id: LocationId(1),
        name: "Britannia",
        map_file: "LCB_1.ULT",
        talk_file: "LCB.TLK",
        overworld_entrance: Some(Position { x: 86, y: 107 }),
        start: Position { x: 15, y: 30 },
        border_tile: TileId(4),
        portals: BRITANNIA_FIRST_FLOOR_PORTALS,
    },
    DosLocationSpec {
        id: LocationId(2),
        name: "Lycaeum",
        map_file: "LYCAEUM.ULT",
        talk_file: "LYCAEUM.TLK",
        overworld_entrance: Some(Position { x: 218, y: 107 }),
        start: Position { x: 15, y: 30 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(3),
        name: "Empath Abbey",
        map_file: "EMPATH.ULT",
        talk_file: "EMPATH.TLK",
        overworld_entrance: Some(Position { x: 28, y: 50 }),
        start: Position { x: 15, y: 30 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(4),
        name: "Serpents Hold",
        map_file: "SERPENT.ULT",
        talk_file: "SERPENT.TLK",
        overworld_entrance: Some(Position { x: 146, y: 241 }),
        start: Position { x: 15, y: 30 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(5),
        name: "Moonglow",
        map_file: "MOONGLOW.ULT",
        talk_file: "MOONGLOW.TLK",
        overworld_entrance: Some(Position { x: 232, y: 135 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(6),
        name: "Britain",
        map_file: "BRITAIN.ULT",
        talk_file: "BRITAIN.TLK",
        overworld_entrance: Some(Position { x: 82, y: 106 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(7),
        name: "Jhelom",
        map_file: "JHELOM.ULT",
        talk_file: "JHELOM.TLK",
        overworld_entrance: Some(Position { x: 36, y: 222 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(8),
        name: "Yew",
        map_file: "YEW.ULT",
        talk_file: "YEW.TLK",
        overworld_entrance: Some(Position { x: 58, y: 43 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(9),
        name: "Minoc",
        map_file: "MINOC.ULT",
        talk_file: "MINOC.TLK",
        overworld_entrance: Some(Position { x: 159, y: 20 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(10),
        name: "Trinsic",
        map_file: "TRINSIC.ULT",
        talk_file: "TRINSIC.TLK",
        overworld_entrance: Some(Position { x: 106, y: 184 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(11),
        name: "Skara Brae",
        map_file: "SKARA.ULT",
        talk_file: "SKARA.TLK",
        overworld_entrance: Some(Position { x: 22, y: 128 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(12),
        name: "Magincia",
        map_file: "MAGINCIA.ULT",
        talk_file: "MAGINCIA.TLK",
        overworld_entrance: Some(Position { x: 187, y: 169 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(13),
        name: "Paws",
        map_file: "PAWS.ULT",
        talk_file: "PAWS.TLK",
        overworld_entrance: Some(Position { x: 98, y: 145 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(14),
        name: "Buccaneers Den",
        map_file: "DEN.ULT",
        talk_file: "DEN.TLK",
        overworld_entrance: Some(Position { x: 136, y: 158 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(15),
        name: "Vesper",
        map_file: "VESPER.ULT",
        talk_file: "VESPER.TLK",
        overworld_entrance: Some(Position { x: 201, y: 59 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(16),
        name: "Cove",
        map_file: "COVE.ULT",
        talk_file: "COVE.TLK",
        overworld_entrance: Some(Position { x: 136, y: 90 }),
        start: Position { x: 1, y: 15 },
        border_tile: TileId(4),
        portals: &[],
    },
    DosLocationSpec {
        id: LocationId(56),
        name: "Britannia, Second Floor",
        map_file: "LCB_2.ULT",
        talk_file: "LCB.TLK",
        overworld_entrance: None,
        start: Position { x: 3, y: 3 },
        border_tile: TileId(4),
        portals: BRITANNIA_SECOND_FLOOR_PORTALS,
    },
];

/// Standard 16-color EGA palette used by the DOS presentation.
pub const EGA_PALETTE: [[u8; 4]; 16] = [
    [0x00, 0x00, 0x00, 0xff],
    [0x00, 0x00, 0xaa, 0xff],
    [0x00, 0xaa, 0x00, 0xff],
    [0x00, 0xaa, 0xaa, 0xff],
    [0xaa, 0x00, 0x00, 0xff],
    [0xaa, 0x00, 0xaa, 0xff],
    [0xaa, 0x55, 0x00, 0xff],
    [0xaa, 0xaa, 0xaa, 0xff],
    [0x55, 0x55, 0x55, 0xff],
    [0x55, 0x55, 0xff, 0xff],
    [0x55, 0xff, 0x55, 0xff],
    [0x55, 0xff, 0xff, 0xff],
    [0xff, 0x55, 0x55, 0xff],
    [0xff, 0x55, 0xff, 0xff],
    [0xff, 0xff, 0x55, 0xff],
    [0xff, 0xff, 0xff, 0xff],
];

const KNOWN_GOG_FILES: &[KnownFile] = &[
    KnownFile {
        name: "ULTIMA.COM",
        size: 480,
        sha256: "e95ea2ad2f4865bbd507f6fadfe35104445876e48fad5b1303b37f48601f46f9",
    },
    KnownFile {
        name: "AVATAR.EXE",
        size: 98_208,
        sha256: "84ec144394cb561b047d6ef80b7bd8e8652f0159891ff273a3c051b3f9dfd368",
    },
    KnownFile {
        name: "TITLE.EXE",
        size: 44_672,
        sha256: "d372686cf4b2500cc9087462c5a565bd261ca8b2f61b8e7be0814852fc2a3218",
    },
    KnownFile {
        name: "TITLE.EGA",
        size: 3_204,
        sha256: "c97944a5a9d95c09e0c04b61fac8cfa42130277ba74de12a350338f40a9f9973",
    },
    KnownFile {
        name: "START.EGA",
        size: 2_736,
        sha256: "a0c1b6032a4e1a86c7e6a5483c0db023e516ba186e6d847faf112303a5057b82",
    },
    KnownFile {
        name: "ABACUS.EGA",
        size: 1_877,
        sha256: "554537d749083453fb0ade2a1cd5df465739afa8784ba4ea101e85e20695e0e6",
    },
    KnownFile {
        name: "HONCOM.EGA",
        size: 4_250,
        sha256: "c359872dd2191468fbda7a65f35c5c0eb15f9f9f8fb3c3e644182bb4d895d83a",
    },
    KnownFile {
        name: "VALJUS.EGA",
        size: 4_730,
        sha256: "35567a1d863e87e3dba1bf6623e9f1401158a5e98249d99561e8964c6d73c2ee",
    },
    KnownFile {
        name: "SACHONOR.EGA",
        size: 4_430,
        sha256: "e3ee1841b4f2de681603ff01d2c6df8628e88668cf3f28aeb215f2ae99906c41",
    },
    KnownFile {
        name: "SPIRHUM.EGA",
        size: 3_896,
        sha256: "1931c8bb8a19ec9255cfc348252e1000552a33c68eb3c5c154973033310e4668",
    },
    KnownFile {
        name: "SHAPES.EGA",
        size: 32_768,
        sha256: "c9cd15339d90661ab92067c783aac30c91035f2d48e5da18b4c0c7d09e565bf8",
    },
    KnownFile {
        name: "CHARSET.EGA",
        size: 8_192,
        sha256: "dd07a339132658a52fec94f716d1308fa597d5919682951bec81d1611efa6558",
    },
    KnownFile {
        name: "WORLD.MAP",
        size: 65_536,
        sha256: "255ed28a43fa25549bbc43a8ecf242e11264f9809d6ca5896f234ff0ebe6cb70",
    },
    KnownFile {
        name: "BRITAIN.ULT",
        size: 1_280,
        sha256: "95dcd37b65b85c6c073b6fad3d3e1abafeab40d2aa2a23aa6bd336152f5ac0eb",
    },
    KnownFile {
        name: "BRITAIN.TLK",
        size: 4_608,
        sha256: "61f30252a9fd7adcab316f634a38be55b79320b1adbdf32a0e7074b5996d81bb",
    },
    KnownFile {
        name: "PARTY.NEW",
        size: 502,
        sha256: "f647ceab6d0e9dd619335988e0dfd5dfdc5b1d7690f9eac1cf686d32f04a0acb",
    },
];

struct KnownFile {
    name: &'static str,
    size: u64,
    sha256: &'static str,
}

/// The physical layout used to locate the DOS files.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceLayout {
    /// A directory containing DOS game files directly.
    GameDirectory,
    /// A GOG macOS `.app` with files below `Contents/Resources/game`.
    GogMacAppBundle,
}

impl Display for SourceLayout {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::GameDirectory => formatter.write_str("DOS game directory"),
            Self::GogMacAppBundle => formatter.write_str("GOG macOS app bundle"),
        }
    }
}

/// A data revision recognized through immutable anchor files.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Revision {
    GogEnglish,
    Unknown,
}

impl Display for Revision {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::GogEnglish => formatter.write_str("GOG English DOS data"),
            Self::Unknown => formatter.write_str("unknown DOS revision"),
        }
    }
}

/// Metadata stored in a GOG macOS application bundle.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GogMetadata {
    pub game_id: String,
    pub build_id: String,
    pub name: String,
    pub language: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawGogMetadata {
    game_id: String,
    build_id: String,
    name: String,
    language: String,
}

impl From<RawGogMetadata> for GogMetadata {
    fn from(metadata: RawGogMetadata) -> Self {
        Self {
            game_id: metadata.game_id,
            build_id: metadata.build_id,
            name: metadata.name,
            language: metadata.language,
        }
    }
}

/// The observed identity of one immutable file.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileIdentity {
    pub name: &'static str,
    pub size: u64,
    pub sha256: String,
    pub matches_known_revision: bool,
}

/// A structured inspection of a possible Ultima IV installation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DetectionReport {
    pub selected_path: PathBuf,
    pub game_directory: PathBuf,
    pub layout: SourceLayout,
    pub revision: Revision,
    pub gog_metadata: Option<GogMetadata>,
    pub files: Vec<FileIdentity>,
    pub missing_anchor_files: Vec<&'static str>,
    pub warnings: Vec<String>,
}

impl DetectionReport {
    /// Whether all anchor files are present and match a known revision.
    #[must_use]
    pub fn is_known_and_complete(&self) -> bool {
        self.missing_anchor_files.is_empty() && self.revision != Revision::Unknown
    }
}

/// Failures that prevent an input path from being inspected.
#[derive(Debug)]
pub enum DetectionError {
    NotDirectory(PathBuf),
    UnrecognizedLayout(PathBuf),
    Io {
        path: PathBuf,
        source: io::Error,
    },
    InvalidGogMetadata {
        path: PathBuf,
        source: serde_json::Error,
    },
}

impl Display for DetectionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotDirectory(path) => {
                write!(formatter, "{} is not a directory", path.display())
            }
            Self::UnrecognizedLayout(path) => write!(
                formatter,
                "{} is neither an Ultima IV game directory nor a supported app bundle",
                path.display()
            ),
            Self::Io { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::InvalidGogMetadata { path, source } => write!(
                formatter,
                "could not parse GOG metadata at {}: {source}",
                path.display()
            ),
        }
    }
}

impl Error for DetectionError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidGogMetadata { source, .. } => Some(source),
            Self::NotDirectory(_) | Self::UnrecognizedLayout(_) => None,
        }
    }
}

/// Failures while reading or decoding `SHAPES.EGA`.
#[derive(Debug)]
pub enum ShapesError {
    Io { path: PathBuf, source: io::Error },
    InvalidLength { expected: usize, actual: usize },
    InvalidTileSet(TileSetError),
}

impl Display for ShapesError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::InvalidLength { expected, actual } => write!(
                formatter,
                "SHAPES.EGA contains {actual} bytes; expected exactly {expected}"
            ),
            Self::InvalidTileSet(source) => write!(formatter, "invalid decoded tile set: {source}"),
        }
    }
}

impl Error for ShapesError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidTileSet(source) => Some(source),
            Self::InvalidLength { .. } => None,
        }
    }
}

/// Failures while reading or decoding `CHARSET.EGA`.
#[derive(Debug)]
pub enum CharsetError {
    Io { path: PathBuf, source: io::Error },
    InvalidLength { expected: usize, actual: usize },
    InvalidFont(BitmapFontError),
}

impl Display for CharsetError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::InvalidLength { expected, actual } => write!(
                formatter,
                "CHARSET.EGA contains {actual} bytes; expected exactly {expected}"
            ),
            Self::InvalidFont(source) => write!(formatter, "invalid decoded font: {source}"),
        }
    }
}

impl Error for CharsetError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidFont(source) => Some(source),
            Self::InvalidLength { .. } => None,
        }
    }
}

/// Failures while importing DOS new-game content from `TITLE.EXE`.
#[derive(Debug)]
pub enum IntroError {
    Io { path: PathBuf, source: io::Error },
    TruncatedQuestions { decoded: usize },
}

impl Display for IntroError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::TruncatedQuestions { decoded } => write!(
                formatter,
                "TITLE.EXE contains only {decoded} complete virtue questions; expected 28"
            ),
        }
    }
}

impl Error for IntroError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::TruncatedQuestions { .. } => None,
        }
    }
}

/// Failures while importing compressed DOS intro artwork.
#[derive(Debug)]
pub enum IntroGraphicsError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    InvalidLzw {
        name: &'static str,
    },
    InvalidRle {
        name: &'static str,
    },
    InvalidDecodedLength {
        name: &'static str,
        expected: usize,
        actual: usize,
    },
    InvalidImage(TileSetError),
}

impl Display for IntroGraphicsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::InvalidLzw { name } => {
                write!(formatter, "{name} is not valid Ultima IV LZW data")
            }
            Self::InvalidRle { name } => {
                write!(formatter, "{name} is not valid Ultima IV RLE data")
            }
            Self::InvalidDecodedLength {
                name,
                expected,
                actual,
            } => write!(
                formatter,
                "{name} expands to {actual} bytes; expected exactly {expected}"
            ),
            Self::InvalidImage(source) => {
                write!(formatter, "invalid decoded intro image: {source}")
            }
        }
    }
}

impl Error for IntroGraphicsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidImage(source) => Some(source),
            Self::InvalidLzw { .. }
            | Self::InvalidRle { .. }
            | Self::InvalidDecodedLength { .. } => None,
        }
    }
}

/// Failures while reading or decoding `WORLD.MAP`.
#[derive(Debug)]
pub enum WorldError {
    Io { path: PathBuf, source: io::Error },
    InvalidLength { expected: usize, actual: usize },
    InvalidMap(WorldMapError),
}

/// Failures while reading or decoding a DOS `.CON` tactical map.
#[derive(Debug)]
pub enum CombatMapError {
    Io {
        path: PathBuf,
        source: io::Error,
    },
    InvalidLength {
        expected: usize,
        actual: usize,
    },
    InvalidStart {
        group: &'static str,
        index: usize,
        position: Position,
    },
    InvalidMap(WorldMapError),
}

impl Display for CombatMapError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::InvalidLength { expected, actual } => write!(
                formatter,
                "combat map contains {actual} bytes; expected exactly {expected}"
            ),
            Self::InvalidStart {
                group,
                index,
                position,
            } => write!(
                formatter,
                "combat {group} start {} at ({}, {}) lies outside the 11x11 map",
                index + 1,
                position.x,
                position.y
            ),
            Self::InvalidMap(source) => write!(formatter, "invalid decoded combat map: {source}"),
        }
    }
}

impl Error for CombatMapError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidMap(source) => Some(source),
            Self::InvalidLength { .. } | Self::InvalidStart { .. } => None,
        }
    }
}

impl Display for WorldError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::InvalidLength { expected, actual } => write!(
                formatter,
                "WORLD.MAP contains {actual} bytes; expected exactly {expected}"
            ),
            Self::InvalidMap(source) => write!(formatter, "invalid decoded world map: {source}"),
        }
    }
}

impl Error for WorldError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidMap(source) => Some(source),
            Self::InvalidLength { .. } => None,
        }
    }
}

/// Failures while reading or decoding a DOS `.ULT` city map.
#[derive(Debug)]
pub enum CityMapError {
    Io { path: PathBuf, source: io::Error },
    Truncated { expected: usize, actual: usize },
    InvalidMap(WorldMapError),
}

impl Display for CityMapError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::Truncated { expected, actual } => write!(
                formatter,
                "city map contains {actual} bytes; expected at least {expected}"
            ),
            Self::InvalidMap(source) => write!(formatter, "invalid decoded city map: {source}"),
        }
    }
}

impl Error for CityMapError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidMap(source) => Some(source),
            Self::Truncated { .. } => None,
        }
    }
}

/// Imported gameplay state shared by `PARTY.NEW` and `PARTY.SAV`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PartyState {
    pub moves: u32,
    pub position: Position,
    pub transport: TransportMode,
    pub transport_tile: TileId,
    pub location: u16,
    pub members: Vec<PartyMemberSummary>,
    pub food_hundredths: u32,
    pub gold: u16,
}

impl PartyState {
    /// Builds the release-neutral subset consumed by the gameplay status area.
    #[must_use]
    pub fn overview(&self) -> PartyOverview {
        PartyOverview {
            members: self.members.clone(),
            food_hundredths: self.food_hundredths,
            gold: self.gold,
        }
    }
}

/// Failures while reading or decoding an initial party state.
#[derive(Debug)]
pub enum PartyError {
    Io { path: PathBuf, source: io::Error },
    InvalidLength { expected: usize, actual: usize },
    InvalidMemberCount(u16),
    UnknownStatus { member: usize, value: u8 },
    UnknownWeapon { member: usize, value: u16 },
    UnknownProfession { member: usize, value: u8 },
    UnknownTransport(u16),
}

impl Display for PartyError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => {
                write!(formatter, "could not read {}: {source}", path.display())
            }
            Self::InvalidLength { expected, actual } => write!(
                formatter,
                "party state contains {actual} bytes; expected exactly {expected}"
            ),
            Self::InvalidMemberCount(count) => {
                write!(
                    formatter,
                    "party state declares {count} active members; at most 8 are valid"
                )
            }
            Self::UnknownStatus { member, value } => write!(
                formatter,
                "party member {} has unknown status byte {value:#04x}",
                member + 1
            ),
            Self::UnknownWeapon { member, value } => write!(
                formatter,
                "party member {} has unknown weapon value {value}",
                member + 1
            ),
            Self::UnknownProfession { member, value } => write!(
                formatter,
                "party member {} has unknown profession value {value}",
                member + 1
            ),
            Self::UnknownTransport(transport) => {
                write!(formatter, "unknown DOS transport value {transport:#06x}")
            }
        }
    }
}

impl Error for PartyError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::InvalidLength { .. }
            | Self::InvalidMemberCount(_)
            | Self::UnknownStatus { .. }
            | Self::UnknownWeapon { .. }
            | Self::UnknownProfession { .. }
            | Self::UnknownTransport(_) => None,
        }
    }
}

/// Inspects either a DOS game directory or a GOG macOS `.app` bundle.
///
/// The app-bundle layout is resolved to `Contents/Resources/game`. Only immutable
/// anchor files are hashed, so saved games do not affect revision detection.
///
/// # Errors
///
/// Returns [`DetectionError`] if the selected path cannot be read, does not resemble
/// a supported layout, or contains malformed GOG metadata.
pub fn inspect_installation(path: impl AsRef<Path>) -> Result<DetectionReport, DetectionError> {
    let selected_path = path.as_ref().to_path_buf();
    let metadata = fs::metadata(&selected_path).map_err(|source| DetectionError::Io {
        path: selected_path.clone(),
        source,
    })?;
    if !metadata.is_dir() {
        return Err(DetectionError::NotDirectory(selected_path));
    }

    let bundle_game_directory = selected_path.join("Contents/Resources/game");
    let (layout, game_directory, gog_metadata) = if bundle_game_directory.is_dir() {
        (
            SourceLayout::GogMacAppBundle,
            bundle_game_directory,
            read_gog_metadata(&selected_path)?,
        )
    } else if contains_any_anchor(&selected_path) {
        (SourceLayout::GameDirectory, selected_path.clone(), None)
    } else {
        return Err(DetectionError::UnrecognizedLayout(selected_path));
    };

    let mut files = Vec::with_capacity(KNOWN_GOG_FILES.len());
    let mut missing_anchor_files = Vec::new();
    for known in KNOWN_GOG_FILES {
        let file_path = game_directory.join(known.name);
        if !file_path.is_file() {
            missing_anchor_files.push(known.name);
            continue;
        }

        let file_metadata = fs::metadata(&file_path).map_err(|source| DetectionError::Io {
            path: file_path.clone(),
            source,
        })?;
        let sha256 = hash_file(&file_path)?;
        let matches_known_revision = file_metadata.len() == known.size && sha256 == known.sha256;
        files.push(FileIdentity {
            name: known.name,
            size: file_metadata.len(),
            sha256,
            matches_known_revision,
        });
    }

    let matches_known_revision =
        missing_anchor_files.is_empty() && files.iter().all(|file| file.matches_known_revision);
    let revision = if matches_known_revision {
        Revision::GogEnglish
    } else {
        Revision::Unknown
    };

    let mut warnings = Vec::new();
    if !missing_anchor_files.is_empty() {
        warnings.push(format!(
            "missing anchor files: {}",
            missing_anchor_files.join(", ")
        ));
    }
    if revision == Revision::Unknown && missing_anchor_files.is_empty() {
        warnings.push("anchor files do not match the known GOG revision".to_owned());
    }
    if let Some(metadata) = &gog_metadata {
        if metadata.game_id != GOG_GAME_ID {
            warnings.push(format!(
                "unexpected GOG game ID {}; expected {GOG_GAME_ID}",
                metadata.game_id
            ));
        }
        if metadata.build_id != GOG_BUILD_ID {
            warnings.push(format!(
                "unrecognized GOG build ID {}; known build is {GOG_BUILD_ID}",
                metadata.build_id
            ));
        }
    } else if layout == SourceLayout::GogMacAppBundle {
        warnings.push("the app bundle contains no readable goggame-*.info metadata".to_owned());
    }

    Ok(DetectionReport {
        selected_path,
        game_directory,
        layout,
        revision,
        gog_metadata,
        files,
        missing_anchor_files,
        warnings,
    })
}

/// Loads and decodes `SHAPES.EGA` from a detected DOS game directory.
///
/// # Errors
///
/// Returns [`ShapesError`] when the file cannot be read or is not an exact 256-tile
/// uncompressed EGA shape file.
pub fn load_shapes_ega(game_directory: impl AsRef<Path>) -> Result<TileSet, ShapesError> {
    let path = game_directory.as_ref().join("SHAPES.EGA");
    let bytes = fs::read(&path).map_err(|source| ShapesError::Io { path, source })?;
    decode_shapes_ega(&bytes)
}

/// Decodes the 256 uncompressed, 16×16, 4-bit tiles stored in `SHAPES.EGA`.
///
/// Each byte contains two horizontally adjacent pixels, with the left pixel in the
/// high nibble and the right pixel in the low nibble.
///
/// # Errors
///
/// Returns [`ShapesError`] unless `bytes` contains exactly 32,768 bytes and can be
/// represented as a valid RGBA tile set.
pub fn decode_shapes_ega(bytes: &[u8]) -> Result<TileSet, ShapesError> {
    if bytes.len() != SHAPES_EGA_SIZE {
        return Err(ShapesError::InvalidLength {
            expected: SHAPES_EGA_SIZE,
            actual: bytes.len(),
        });
    }

    let mut rgba = Vec::with_capacity(EGA_TILE_COUNT * 16 * 16 * 4);
    for byte in bytes {
        rgba.extend_from_slice(&EGA_PALETTE[usize::from(byte >> 4)]);
        rgba.extend_from_slice(&EGA_PALETTE[usize::from(byte & 0x0f)]);
    }

    TileSet::from_rgba8(EGA_TILE_WIDTH, EGA_TILE_HEIGHT, rgba).map_err(ShapesError::InvalidTileSet)
}

/// Loads and decodes the 8×8 glyphs in `CHARSET.EGA`.
///
/// # Errors
///
/// Returns [`CharsetError`] if the file cannot be read or is not the expected raw
/// 256-glyph EGA font.
pub fn load_charset_ega(game_directory: impl AsRef<Path>) -> Result<BitmapFont, CharsetError> {
    let path = game_directory.as_ref().join("CHARSET.EGA");
    let bytes = fs::read(&path).map_err(|source| CharsetError::Io { path, source })?;
    decode_charset_ega(&bytes)
}

/// Decodes the glyph-major, packed 4-bit pixels stored in `CHARSET.EGA`.
///
/// # Errors
///
/// Returns [`CharsetError`] unless `bytes` contains exactly 8,192 bytes and can be
/// represented as 256 RGBA glyphs.
pub fn decode_charset_ega(bytes: &[u8]) -> Result<BitmapFont, CharsetError> {
    if bytes.len() != CHARSET_EGA_SIZE {
        return Err(CharsetError::InvalidLength {
            expected: CHARSET_EGA_SIZE,
            actual: bytes.len(),
        });
    }

    let mut rgba = Vec::with_capacity(CHARSET_EGA_SIZE * 2 * 4);
    for byte in bytes {
        rgba.extend_from_slice(&EGA_PALETTE[usize::from(byte >> 4)]);
        rgba.extend_from_slice(&EGA_PALETTE[usize::from(byte & 0x0f)]);
    }

    BitmapFont::from_rgba8(rgba).map_err(CharsetError::InvalidFont)
}

/// Loads the virtue questions and profession starting values for the DOS new-game flow.
///
/// # Errors
///
/// Returns [`IntroError`] if `TITLE.EXE` cannot be read or does not contain all 28
/// null-terminated virtue questions at the known revision's table offset.
pub fn load_new_game_content(
    game_directory: impl AsRef<Path>,
) -> Result<NewGameContent, IntroError> {
    let path = game_directory.as_ref().join("TITLE.EXE");
    let bytes = fs::read(&path).map_err(|source| IntroError::Io { path, source })?;
    decode_new_game_content(&bytes)
}

/// Decodes the DOS virtue-question table and supplies its matching starting values.
///
/// # Errors
///
/// Returns [`IntroError`] if fewer than 28 complete question strings are present.
pub fn decode_new_game_content(bytes: &[u8]) -> Result<NewGameContent, IntroError> {
    let mut questions = Vec::with_capacity(INTRO_QUESTION_COUNT);
    let mut cursor = INTRO_QUESTIONS_OFFSET;
    while questions.len() < INTRO_QUESTION_COUNT {
        let Some(remaining) = bytes.get(cursor..) else {
            return Err(IntroError::TruncatedQuestions {
                decoded: questions.len(),
            });
        };
        let Some(length) = remaining.iter().position(|byte| *byte == 0) else {
            return Err(IntroError::TruncatedQuestions {
                decoded: questions.len(),
            });
        };
        let question = remaining[..length]
            .iter()
            .copied()
            .filter(|byte| *byte != b'\r')
            .map(|byte| {
                if byte == b'\n' || byte.is_ascii_graphic() || byte == b' ' {
                    char::from(byte)
                } else {
                    '?'
                }
            })
            .collect();
        questions.push(question);
        cursor += length + 1;
    }

    Ok(NewGameContent {
        questions,
        professions: dos_new_game_professions(),
        food_hundredths: 30_000,
        gold: 200,
    })
}

fn dos_new_game_professions() -> [NewGameProfession; 8] {
    [
        (231, 136, 200, 32, "Staff", 16, 1),
        (83, 105, 300, 33, "Sling", 32, 11),
        (35, 221, 300, 34, "Axe", 48, 1),
        (59, 44, 200, 35, "Dagger", 24, 1),
        (158, 21, 200, 36, "Mace", 40, 1),
        (105, 183, 300, 37, "Sword", 64, 1),
        (23, 129, 200, 38, "Sword", 64, 1),
        (186, 171, 100, 39, "Staff", 16, 1),
    ]
    .map(
        |(x, y, hit_points, tile, weapon, damage, range)| NewGameProfession {
            position: Position { x, y },
            hit_points,
            combat_tile: TileId(tile),
            weapon_name: weapon.to_owned(),
            attack_damage: damage,
            attack_range: range,
            attacks_through_party: false,
        },
    )
}

/// Loads the authentic DOS gameplay frame, menu, abacus, and virtue-card artwork.
///
/// # Errors
///
/// Returns [`IntroGraphicsError`] if a required file cannot be read, decompressed, or
/// represented as a 320×200 EGA image.
pub fn load_ui_graphics(
    game_directory: impl AsRef<Path>,
) -> Result<UiGraphics, IntroGraphicsError> {
    let game_directory = game_directory.as_ref();
    Ok(UiGraphics {
        gameplay_frame: load_rle_intro_image(game_directory, "START.EGA")?,
        menu: load_lzw_intro_image(game_directory, "TITLE.EGA")?,
        abacus: load_lzw_intro_image(game_directory, "ABACUS.EGA")?,
        cards: [
            load_lzw_intro_image(game_directory, "HONCOM.EGA")?,
            load_lzw_intro_image(game_directory, "VALJUS.EGA")?,
            load_lzw_intro_image(game_directory, "SACHONOR.EGA")?,
            load_lzw_intro_image(game_directory, "SPIRHUM.EGA")?,
        ],
    })
}

fn load_rle_intro_image(
    game_directory: &Path,
    name: &'static str,
) -> Result<TileSet, IntroGraphicsError> {
    let path = game_directory.join(name);
    let bytes = fs::read(&path).map_err(|source| IntroGraphicsError::Io { path, source })?;
    let packed = decompress_u4_rle(&bytes).ok_or(IntroGraphicsError::InvalidRle { name })?;
    decode_packed_intro_image(name, packed)
}

fn load_lzw_intro_image(
    game_directory: &Path,
    name: &'static str,
) -> Result<TileSet, IntroGraphicsError> {
    let path = game_directory.join(name);
    let bytes = fs::read(&path).map_err(|source| IntroGraphicsError::Io { path, source })?;
    decode_lzw_intro_image(name, &bytes)
}

fn decode_lzw_intro_image(name: &'static str, bytes: &[u8]) -> Result<TileSet, IntroGraphicsError> {
    let packed = decompress_u4_lzw(bytes).ok_or(IntroGraphicsError::InvalidLzw { name })?;
    decode_packed_intro_image(name, packed)
}

fn decode_packed_intro_image(
    name: &'static str,
    packed: Vec<u8>,
) -> Result<TileSet, IntroGraphicsError> {
    if packed.len() != INTRO_IMAGE_PACKED_SIZE {
        return Err(IntroGraphicsError::InvalidDecodedLength {
            name,
            expected: INTRO_IMAGE_PACKED_SIZE,
            actual: packed.len(),
        });
    }
    let mut rgba = Vec::with_capacity(INTRO_IMAGE_PACKED_SIZE * 2 * 4);
    for byte in packed {
        rgba.extend_from_slice(&EGA_PALETTE[usize::from(byte >> 4)]);
        rgba.extend_from_slice(&EGA_PALETTE[usize::from(byte & 0x0f)]);
    }
    TileSet::from_rgba8(INTRO_IMAGE_WIDTH, INTRO_IMAGE_HEIGHT, rgba)
        .map_err(IntroGraphicsError::InvalidImage)
}

fn decompress_u4_rle(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.is_empty() {
        return None;
    }
    let mut output = Vec::with_capacity(INTRO_IMAGE_PACKED_SIZE);
    let mut index = 0_usize;
    while index < bytes.len() {
        let value = bytes[index];
        index += 1;
        if value == 2 {
            let count = usize::from(*bytes.get(index)?);
            let repeated = *bytes.get(index + 1)?;
            index += 2;
            if output.len().checked_add(count)? > INTRO_IMAGE_PACKED_SIZE {
                return None;
            }
            output.resize(output.len() + count, repeated);
        } else {
            if output.len() == INTRO_IMAGE_PACKED_SIZE {
                return None;
            }
            output.push(value);
        }
    }
    Some(output)
}

#[derive(Clone, Copy, Default)]
struct LzwEntry {
    root: u8,
    prefix: u16,
    occupied: bool,
}

fn decompress_u4_lzw(bytes: &[u8]) -> Option<Vec<u8>> {
    if bytes.is_empty() || !matches!((bytes.len() * 8) % 12, 0 | 4) || bytes[0] >> 4 != 0 {
        return None;
    }

    let mut dictionary = [LzwEntry::default(); 0x1000];
    reset_lzw_dictionary(&mut dictionary);
    let mut bits_read = 0_usize;
    let old_code = next_lzw_code(bytes, &mut bits_read)?;
    if old_code > 0xff {
        return None;
    }
    let mut old_code = old_code;
    let mut character = u8::try_from(old_code).ok()?;
    let mut output = vec![character];
    let mut dictionary_entries = 0_usize;
    let mut stack = Vec::with_capacity(256);

    while let Some(mut new_code) = next_lzw_code(bytes, &mut bits_read) {
        stack.clear();
        let unknown = !dictionary[usize::from(new_code)].occupied;
        if unknown {
            stack.push(character);
            push_lzw_string(old_code, &dictionary, &mut stack)?;
        } else {
            push_lzw_string(new_code, &dictionary, &mut stack)?;
        }
        character = *stack.last()?;
        output.extend(stack.iter().rev());

        let new_position = find_lzw_slot(character, old_code, &dictionary)?;
        dictionary[new_position] = LzwEntry {
            root: character,
            prefix: old_code,
            occupied: true,
        };
        dictionary_entries += 1;
        if unknown && new_position != usize::from(new_code) {
            return None;
        }

        if dictionary_entries > 0xccc {
            dictionary_entries = 0;
            reset_lzw_dictionary(&mut dictionary);
            new_code = next_lzw_code(bytes, &mut bits_read)?;
            character = u8::try_from(new_code).ok()?;
            output.push(character);
        }
        old_code = new_code;
    }

    Some(output)
}

fn reset_lzw_dictionary(dictionary: &mut [LzwEntry; 0x1000]) {
    dictionary.fill(LzwEntry::default());
    for entry in &mut dictionary[..0x100] {
        entry.occupied = true;
    }
}

fn next_lzw_code(bytes: &[u8], bits_read: &mut usize) -> Option<u16> {
    if bits_read.checked_add(12)? > bytes.len().checked_mul(8)? {
        return None;
    }
    let byte = *bits_read / 8;
    let combined = (u16::from(bytes[byte]) << 8) | u16::from(*bytes.get(byte + 1)?);
    let shift = 4_usize.checked_sub(*bits_read % 8)?;
    *bits_read += 12;
    Some((combined >> shift) & 0x0fff)
}

fn push_lzw_string(code: u16, dictionary: &[LzwEntry; 0x1000], stack: &mut Vec<u8>) -> Option<()> {
    let mut current = code;
    while current > 0xff {
        if stack.len() >= 0x8000 {
            return None;
        }
        let entry = dictionary[usize::from(current)];
        if !entry.occupied {
            return None;
        }
        stack.push(entry.root);
        current = entry.prefix;
    }
    stack.push(u8::try_from(current).ok()?);
    Some(())
}

fn find_lzw_slot(root: u8, prefix: u16, dictionary: &[LzwEntry; 0x1000]) -> Option<usize> {
    let first = ((usize::from(root) << 4) ^ usize::from(prefix)) & 0x0fff;
    if lzw_slot_matches(first, root, prefix, dictionary) {
        return Some(first);
    }
    let second = lzw_probe_two(root, prefix);
    if lzw_slot_matches(second, root, prefix, dictionary) {
        return Some(second);
    }
    let mut candidate = second;
    for _ in 0..0x1000 {
        candidate = (candidate + 0x1fd) & 0x0fff;
        if lzw_slot_matches(candidate, root, prefix, dictionary) {
            return Some(candidate);
        }
    }
    None
}

fn lzw_slot_matches(slot: usize, root: u8, prefix: u16, dictionary: &[LzwEntry; 0x1000]) -> bool {
    slot > 0xff
        && (!dictionary[slot].occupied
            || (dictionary[slot].root == root && dictionary[slot].prefix == prefix))
}

fn lzw_probe_two(root: u8, prefix: u16) -> usize {
    let mut registers = [
        u32::from((u16::from(root) << 1).wrapping_add(prefix) | 0x0800),
        0,
    ];
    let low = registers[0] & 0xff;
    let high = registers[0] >> 8;
    let temporary = low * low + 2 * low * high * 0x100;
    registers[1] = (temporary >> 16) + high * high;
    registers[0] = temporary & 0xffff;
    let mut carry = u32::from(registers[1] != 0);
    for _ in 0..2 {
        for register in &mut registers {
            let old_carry = carry;
            carry = (*register >> 15) & 1;
            *register = ((*register << 1) | old_carry) & 0xffff;
        }
    }
    usize::try_from(((registers[0] >> 8) | (registers[1] << 8)) & 0x0fff)
        .expect("12-bit hash fits in usize")
}

/// Loads and decodes `WORLD.MAP` into a canonical row-major map.
///
/// # Errors
///
/// Returns [`WorldError`] if the file cannot be read or is not a complete DOS world map.
pub fn load_world_map(game_directory: impl AsRef<Path>) -> Result<WorldMap, WorldError> {
    let path = game_directory.as_ref().join("WORLD.MAP");
    let bytes = fs::read(&path).map_err(|source| WorldError::Io { path, source })?;
    decode_world_map(&bytes)
}

/// Converts the DOS 8×8 sequence of 32×32 chunks into canonical row-major tiles.
///
/// # Errors
///
/// Returns [`WorldError`] unless `bytes` contains exactly 65,536 bytes.
pub fn decode_world_map(bytes: &[u8]) -> Result<WorldMap, WorldError> {
    if bytes.len() != WORLD_MAP_SIZE {
        return Err(WorldError::InvalidLength {
            expected: WORLD_MAP_SIZE,
            actual: bytes.len(),
        });
    }

    let mut tiles = Vec::with_capacity(WORLD_MAP_SIZE);
    for y in 0..256_usize {
        for x in 0..256_usize {
            let chunk_x = x / WORLD_CHUNK_SIZE;
            let chunk_y = y / WORLD_CHUNK_SIZE;
            let local_x = x % WORLD_CHUNK_SIZE;
            let local_y = y % WORLD_CHUNK_SIZE;
            let chunk_index = chunk_y * WORLD_CHUNKS_PER_ROW + chunk_x;
            let offset = chunk_index * WORLD_CHUNK_SIZE * WORLD_CHUNK_SIZE
                + local_y * WORLD_CHUNK_SIZE
                + local_x;
            tiles.push(TileId(u16::from(bytes[offset])));
        }
    }

    WorldMap::new(WORLD_MAP_WIDTH, WORLD_MAP_HEIGHT, tiles).map_err(WorldError::InvalidMap)
}

/// Loads the supported DOS surface creatures and terrain-matched tactical maps.
///
/// # Errors
///
/// Returns [`CombatMapError`] if a required `.CON` file cannot be read or decoded.
pub fn load_surface_encounters(
    game_directory: impl AsRef<Path>,
) -> Result<Vec<EncounterDefinition>, CombatMapError> {
    let game_directory = game_directory.as_ref();
    let mut encounters =
        Vec::with_capacity(DOS_SURFACE_BATTLEFIELDS.len() * DOS_SURFACE_CREATURES.len());
    for battlefield in DOS_SURFACE_BATTLEFIELDS {
        let path = game_directory.join(battlefield.file);
        let bytes = fs::read(&path).map_err(|source| CombatMapError::Io { path, source })?;
        let combat_map = decode_combat_map(&bytes)?;
        for creature in DOS_SURFACE_CREATURES {
            encounters.push(EncounterDefinition {
                name: creature.name.to_owned(),
                tile: creature.tile,
                surface_tiles: vec![battlefield.surface_tile],
                minimum_moves: creature.minimum_moves,
                creature_count: creature.creature_count,
                hit_points: creature.hit_points,
                combat_map: combat_map.clone(),
            });
        }
    }
    Ok(encounters)
}

/// Decodes the placement tables and 11×11 tile grid in a DOS `.CON` file.
///
/// # Errors
///
/// Returns [`CombatMapError`] unless `bytes` has the exact 192-byte layout and all
/// creature and party starting coordinates lie inside the tactical map.
pub fn decode_combat_map(bytes: &[u8]) -> Result<CombatMap, CombatMapError> {
    if bytes.len() != COMBAT_MAP_SIZE {
        return Err(CombatMapError::InvalidLength {
            expected: COMBAT_MAP_SIZE,
            actual: bytes.len(),
        });
    }
    let creature_starts = decode_combat_starts(
        bytes,
        COMBAT_CREATURE_X_OFFSET,
        COMBAT_CREATURE_Y_OFFSET,
        COMBAT_CREATURE_COUNT,
        "creature",
    )?;
    let party_starts = decode_combat_starts(
        bytes,
        COMBAT_PARTY_X_OFFSET,
        COMBAT_PARTY_Y_OFFSET,
        COMBAT_PARTY_COUNT,
        "party",
    )?;
    let tiles = bytes[COMBAT_TILES_OFFSET..COMBAT_TILES_OFFSET + COMBAT_TILE_COUNT]
        .iter()
        .map(|byte| TileId(u16::from(*byte)))
        .collect();
    let map = WorldMap::new(COMBAT_MAP_WIDTH, COMBAT_MAP_HEIGHT, tiles)
        .map_err(CombatMapError::InvalidMap)?;
    Ok(CombatMap {
        map,
        creature_starts,
        party_starts,
    })
}

fn decode_combat_starts(
    bytes: &[u8],
    x_offset: usize,
    y_offset: usize,
    count: usize,
    group: &'static str,
) -> Result<Vec<Position>, CombatMapError> {
    (0..count)
        .map(|index| {
            let position = Position {
                x: u32::from(bytes[x_offset + index]),
                y: u32::from(bytes[y_offset + index]),
            };
            if position.x >= COMBAT_MAP_WIDTH || position.y >= COMBAT_MAP_HEIGHT {
                Err(CombatMapError::InvalidStart {
                    group,
                    index,
                    position,
                })
            } else {
                Ok(position)
            }
        })
        .collect()
}

/// Loads every supported DOS town, castle, and connected internal floor.
///
/// # Errors
///
/// Returns [`CityMapError`] when any required map or conversation file cannot be read,
/// or when a map does not contain a complete 32×32 tile grid.
pub fn load_locations(game_directory: impl AsRef<Path>) -> Result<Vec<LocationMap>, CityMapError> {
    let game_directory = game_directory.as_ref();
    DOS_LOCATIONS
        .iter()
        .map(|spec| load_location(game_directory, spec))
        .collect()
}

/// Loads one DOS town or castle described by a release-specific location entry.
///
/// # Errors
///
/// Returns [`CityMapError`] when either source file cannot be read, or when the map
/// does not contain a complete 32×32 tile grid and NPC record area.
pub fn load_location(
    game_directory: impl AsRef<Path>,
    spec: &DosLocationSpec,
) -> Result<LocationMap, CityMapError> {
    let game_directory = game_directory.as_ref();
    let path = game_directory.join(spec.map_file);
    let bytes = fs::read(&path).map_err(|source| CityMapError::Io { path, source })?;
    let map = decode_city_map(&bytes)?;
    if bytes.len() < CITY_FILE_SIZE {
        return Err(CityMapError::Truncated {
            expected: CITY_FILE_SIZE,
            actual: bytes.len(),
        });
    }
    let path = game_directory.join(spec.talk_file);
    let talk = fs::read(&path).map_err(|source| CityMapError::Io { path, source })?;
    let people = decode_city_people(&bytes, &talk);
    Ok(LocationMap {
        id: spec.id,
        name: spec.name.to_owned(),
        overworld_entrance: spec.overworld_entrance,
        start: spec.start,
        border_tile: spec.border_tile,
        map,
        people,
        portals: spec.portals.to_vec(),
    })
}

/// Decodes the row-major 32×32 tile grid at the beginning of a DOS `.ULT` file.
///
/// The remaining 256 bytes contain the city's NPC records and are decoded separately.
///
/// # Errors
///
/// Returns [`CityMapError`] when the tile grid is truncated or cannot be represented.
pub fn decode_city_map(bytes: &[u8]) -> Result<WorldMap, CityMapError> {
    let Some(tile_bytes) = bytes.get(..CITY_MAP_SIZE) else {
        return Err(CityMapError::Truncated {
            expected: CITY_MAP_SIZE,
            actual: bytes.len(),
        });
    };
    let tiles = tile_bytes
        .iter()
        .copied()
        .map(u16::from)
        .map(TileId)
        .collect();
    WorldMap::new(CITY_MAP_WIDTH, CITY_MAP_HEIGHT, tiles).map_err(CityMapError::InvalidMap)
}

fn decode_city_people(city: &[u8], talk: &[u8]) -> Vec<LocationPerson> {
    let dialogue_count = talk.len() / TALK_RECORD_SIZE;
    (0..CITY_PERSON_COUNT)
        .filter_map(|index| {
            let tile = *city.get(CITY_PERSON_TILE_OFFSET + index)?;
            if tile == 0 {
                return None;
            }
            let conversation = usize::from(*city.get(CITY_PERSON_CONVERSATION_OFFSET + index)?);
            let dialogue = conversation
                .checked_sub(1)
                .filter(|conversation| *conversation < dialogue_count)
                .and_then(|conversation| decode_talk_dialogue(talk, conversation));
            Some(LocationPerson {
                tile: TileId(u16::from(tile)),
                position: Position {
                    x: u32::from(*city.get(CITY_PERSON_X_OFFSET + index)?),
                    y: u32::from(*city.get(CITY_PERSON_Y_OFFSET + index)?),
                },
                movement: decode_person_movement(*city.get(CITY_PERSON_MOVEMENT_OFFSET + index)?),
                dialogue,
            })
        })
        .collect()
}

const fn decode_person_movement(value: u8) -> PersonMovement {
    match value {
        0 => PersonMovement::Fixed,
        1 => PersonMovement::Wander,
        0x80 => PersonMovement::FollowAvatar,
        0xff => PersonMovement::AttackAvatar,
        value => PersonMovement::Unknown(value),
    }
}

fn decode_talk_dialogue(talk: &[u8], conversation: usize) -> Option<PersonDialogue> {
    let start = conversation.checked_mul(TALK_RECORD_SIZE)?;
    let record = talk.get(start..start.checked_add(TALK_RECORD_SIZE)?)?;
    let mut cursor = 3_usize;
    let mut strings = Vec::with_capacity(12);
    for _ in 0..12 {
        let remaining = record.get(cursor..)?;
        let length = remaining.iter().position(|byte| *byte == 0)?;
        strings.push(decode_dos_text(&remaining[..length]));
        cursor += length + 1;
    }
    let topic_one = normalize_topic(&strings[10]);
    let topic_two = normalize_topic(&strings[11]);
    let mut topics = Vec::with_capacity(2);
    if let Some(keyword) = topic_one.as_ref() {
        topics.push(DialogueTopic {
            keyword: keyword.clone(),
            response: strings[5].clone(),
        });
    }
    let topic_two_index = topics.len();
    if let Some(keyword) = topic_two.as_ref() {
        topics.push(DialogueTopic {
            keyword: keyword.clone(),
            response: strings[6].clone(),
        });
    }
    let follow_up = match record[0] {
        3 => Some(DialogueTrigger::Job),
        4 => Some(DialogueTrigger::Health),
        5 if topic_one.is_some() => Some(DialogueTrigger::Topic(0)),
        6 if topic_two.is_some() => Some(DialogueTrigger::Topic(topic_two_index)),
        _ => None,
    };
    Some(PersonDialogue {
        name: strings[0].clone(),
        pronoun: strings[1].clone(),
        description: strings[2].clone(),
        job: strings[3].clone(),
        health: strings[4].clone(),
        topics,
        follow_up,
        question: strings[7].clone(),
        yes: strings[8].clone(),
        no: strings[9].clone(),
    })
}

fn normalize_topic(topic: &str) -> Option<String> {
    let topic = topic.trim_end();
    (!topic.is_empty() && topic != "A").then(|| topic.to_owned())
}

fn decode_dos_text(bytes: &[u8]) -> String {
    bytes
        .iter()
        .copied()
        .filter(|byte| *byte != b'\r')
        .map(|byte| {
            if byte == b'\n' {
                ' '
            } else if byte.is_ascii_graphic() || byte == b' ' {
                char::from(byte)
            } else {
                '?'
            }
        })
        .collect()
}

/// Loads the new-game template from `PARTY.NEW`.
///
/// # Errors
///
/// Returns [`PartyError`] if the file cannot be read or does not have the expected size.
pub fn load_initial_party(game_directory: impl AsRef<Path>) -> Result<PartyState, PartyError> {
    let path = game_directory.as_ref().join("PARTY.NEW");
    let bytes = fs::read(&path).map_err(|source| PartyError::Io { path, source })?;
    decode_party_state(&bytes)
}

/// Loads the current DOS party save, falling back to the new-game template when no
/// `PARTY.SAV` exists.
///
/// # Errors
///
/// Returns [`PartyError`] if the selected party file cannot be read or decoded.
pub fn load_party(game_directory: impl AsRef<Path>) -> Result<PartyState, PartyError> {
    let game_directory = game_directory.as_ref();
    let path = game_directory.join("PARTY.SAV");
    match fs::read(&path) {
        Ok(bytes) => decode_party_state(&bytes),
        Err(source) if source.kind() == io::ErrorKind::NotFound => {
            load_initial_party(game_directory)
        }
        Err(source) => Err(PartyError::Io { path, source }),
    }
}

/// Reads location fields shared by `PARTY.NEW` and `PARTY.SAV`.
///
/// # Errors
///
/// Returns [`PartyError`] unless `bytes` contains exactly 502 bytes.
pub fn decode_party_state(bytes: &[u8]) -> Result<PartyState, PartyError> {
    if bytes.len() != PARTY_STATE_SIZE {
        return Err(PartyError::InvalidLength {
            expected: PARTY_STATE_SIZE,
            actual: bytes.len(),
        });
    }

    let transport_value = u16::from_le_bytes([
        bytes[PARTY_TRANSPORT_OFFSET],
        bytes[PARTY_TRANSPORT_OFFSET + 1],
    ]);
    let transport = match transport_value {
        0x10..=0x13 => TransportMode::Ship,
        0x14..=0x15 => TransportMode::Horse,
        0x18 => TransportMode::Balloon,
        0x1f => TransportMode::Foot,
        other => return Err(PartyError::UnknownTransport(other)),
    };

    let declared_member_count =
        u16::from_le_bytes([bytes[PARTY_MEMBERS_OFFSET], bytes[PARTY_MEMBERS_OFFSET + 1]]);
    let active_member_count = usize::from(declared_member_count);
    if active_member_count > PARTY_MEMBER_COUNT {
        return Err(PartyError::InvalidMemberCount(declared_member_count));
    }

    let mut members = Vec::with_capacity(active_member_count);
    for member_index in 0..active_member_count {
        members.push(decode_party_member(bytes, member_index)?);
    }

    Ok(PartyState {
        moves: u32::from_le_bytes([
            bytes[PARTY_MOVES_OFFSET],
            bytes[PARTY_MOVES_OFFSET + 1],
            bytes[PARTY_MOVES_OFFSET + 2],
            bytes[PARTY_MOVES_OFFSET + 3],
        ]),
        position: Position {
            x: u32::from(bytes[PARTY_X_OFFSET]),
            y: u32::from(bytes[PARTY_Y_OFFSET]),
        },
        transport,
        transport_tile: TileId(transport_value),
        location: u16::from_le_bytes([
            bytes[PARTY_LOCATION_OFFSET],
            bytes[PARTY_LOCATION_OFFSET + 1],
        ]),
        members,
        food_hundredths: u32::from_le_bytes([
            bytes[PARTY_FOOD_OFFSET],
            bytes[PARTY_FOOD_OFFSET + 1],
            bytes[PARTY_FOOD_OFFSET + 2],
            bytes[PARTY_FOOD_OFFSET + 3],
        ]),
        gold: u16::from_le_bytes([bytes[PARTY_GOLD_OFFSET], bytes[PARTY_GOLD_OFFSET + 1]]),
    })
}

fn decode_party_member(
    bytes: &[u8],
    member_index: usize,
) -> Result<PartyMemberSummary, PartyError> {
    let offset = PARTY_HEADER_SIZE + member_index * PARTY_MEMBER_RECORD_SIZE;
    let name = bytes[offset + 20..offset + 36]
        .iter()
        .copied()
        .take_while(|byte| *byte != 0)
        .map(|byte| {
            if byte.is_ascii_graphic() || byte == b' ' {
                byte
            } else {
                b'?'
            }
        })
        .map(char::from)
        .collect();
    let status = match bytes[offset + 38] {
        b'G' => PartyStatus::Good,
        b'P' => PartyStatus::Poisoned,
        b'S' => PartyStatus::Sleeping,
        b'D' => PartyStatus::Dead,
        value => {
            return Err(PartyError::UnknownStatus {
                member: member_index,
                value,
            });
        }
    };
    let weapon = u16::from_le_bytes([bytes[offset + 16], bytes[offset + 17]]);
    if weapon > 15 {
        return Err(PartyError::UnknownWeapon {
            member: member_index,
            value: weapon,
        });
    }
    let profession = bytes[offset + 37];
    if profession > 7 {
        return Err(PartyError::UnknownProfession {
            member: member_index,
            value: profession,
        });
    }
    let (weapon_name, attack_damage, attack_range, attacks_through_party) = weapon_profile(weapon);
    Ok(PartyMemberSummary {
        name,
        hit_points: u16::from_le_bytes([bytes[offset], bytes[offset + 1]]),
        status,
        combat_tile: TileId(32 + u16::from(profession)),
        weapon_name: weapon_name.to_owned(),
        attack_damage,
        attack_range,
        attacks_through_party,
    })
}

const fn weapon_profile(weapon: u16) -> (&'static str, u16, u32, bool) {
    match weapon {
        1 => ("Staff", 16, 1, false),
        2 => ("Dagger", 24, COMBAT_MAP_WIDTH, false),
        3 => ("Sling", 32, COMBAT_MAP_WIDTH, false),
        4 => ("Mace", 40, 1, false),
        5 => ("Axe", 48, 1, false),
        6 => ("Sword", 64, 1, false),
        7 => ("Bow", 40, COMBAT_MAP_WIDTH, false),
        8 => ("Crossbow", 56, COMBAT_MAP_WIDTH, false),
        9 => ("Flaming Oil", 64, COMBAT_MAP_WIDTH - 2, false),
        10 => ("Halberd", 96, 2, true),
        11 => ("Magic Axe", 96, COMBAT_MAP_WIDTH, false),
        12 => ("Magic Sword", 128, 1, false),
        13 => ("Magic Bow", 80, COMBAT_MAP_WIDTH, false),
        14 => ("Magic Wand", 160, COMBAT_MAP_WIDTH, false),
        15 => ("Mystic Sword", 255, 1, false),
        _ => ("Hands", 8, 1, false),
    }
}

/// Builds the DOS surface movement table used by the original tile set.
///
/// The table captures directional walk-on/walk-off rules, creature restrictions,
/// and sailable water. Terrain speed, effects, ship steering, and balloon drift are
/// separate turn-processing concerns and are not represented here.
///
/// # Errors
///
/// Returns [`MovementRulesError`] only if construction of the fixed, non-empty rule
/// table fails.
pub fn surface_movement_rules() -> Result<MovementRules, MovementRulesError> {
    let mut rules = vec![TileRule::walkable(); EGA_TILE_COUNT];

    rules[0] = TileRule::blocked().with_sailable(true);
    rules[1] = TileRule::blocked().with_sailable(true);
    rules[2] = TileRule::blocked();
    rules[8] = TileRule::blocked();
    rules[13] = TileRule::blocked();
    rules[14] = TileRule::walkable()
        .with_creature_walkable(false)
        .block_walk_on(Direction::South)
        .block_walk_off(Direction::North);
    rules[15] = TileRule::blocked();

    for rule in &mut rules[31..60] {
        *rule = TileRule::blocked();
    }
    rules[61] = TileRule::blocked();
    for rule in &mut rules[64..67] {
        *rule = TileRule::blocked();
    }
    rules[69] = TileRule::blocked();
    rules[72] = TileRule::blocked();
    rules[75] = TileRule::blocked();
    for rule in &mut rules[80..127] {
        *rule = TileRule::blocked();
    }
    rules[127] = TileRule::blocked();
    for rule in &mut rules[128..] {
        *rule = TileRule::blocked();
    }

    MovementRules::new(rules)
}

fn contains_any_anchor(directory: &Path) -> bool {
    KNOWN_GOG_FILES
        .iter()
        .any(|known| directory.join(known.name).is_file())
}

fn read_gog_metadata(app_bundle: &Path) -> Result<Option<GogMetadata>, DetectionError> {
    let resources = app_bundle.join("Contents/Resources");
    let entries = fs::read_dir(&resources).map_err(|source| DetectionError::Io {
        path: resources.clone(),
        source,
    })?;

    let mut candidates = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| DetectionError::Io {
            path: resources.clone(),
            source,
        })?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("goggame-") && name.ends_with(".info") {
            candidates.push(entry.path());
        }
    }
    candidates.sort();

    let Some(path) = candidates.into_iter().next() else {
        return Ok(None);
    };
    let contents = fs::read_to_string(&path).map_err(|source| DetectionError::Io {
        path: path.clone(),
        source,
    })?;
    let metadata: RawGogMetadata = serde_json::from_str(&contents)
        .map_err(|source| DetectionError::InvalidGogMetadata { path, source })?;
    Ok(Some(metadata.into()))
}

fn hash_file(path: &Path) -> Result<String, DetectionError> {
    let mut file = File::open(path).map_err(|source| DetectionError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|source| DetectionError::Io {
                path: path.to_path_buf(),
                source,
            })?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }

    let digest = hasher.finalize();
    let mut encoded = String::with_capacity(digest.len() * 2);
    for byte in digest {
        write!(&mut encoded, "{byte:02x}").expect("writing to a String cannot fail");
    }
    Ok(encoded)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    static NEXT_TEMP_DIRECTORY: AtomicUsize = AtomicUsize::new(0);

    struct TempDirectory(PathBuf);

    impl TempDirectory {
        fn new() -> Self {
            let sequence = NEXT_TEMP_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "ultimate4-dos-test-{}-{sequence}",
                std::process::id()
            ));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }

    impl Drop for TempDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn recognizes_a_partial_game_directory() {
        let temporary = TempDirectory::new();
        fs::write(temporary.0.join("ULTIMA.COM"), b"not the original").unwrap();

        let report = inspect_installation(&temporary.0).unwrap();

        assert_eq!(report.layout, SourceLayout::GameDirectory);
        assert_eq!(report.revision, Revision::Unknown);
        assert_eq!(report.files.len(), 1);
        assert_eq!(report.missing_anchor_files.len(), 15);
    }

    #[test]
    fn parses_a_gog_mac_bundle() {
        let temporary = TempDirectory::new();
        let resources = temporary.0.join("Contents/Resources");
        let game = resources.join("game");
        fs::create_dir_all(&game).unwrap();
        fs::write(game.join("ULTIMA.COM"), b"placeholder").unwrap();
        fs::write(
            resources.join("goggame-test.info"),
            r#"{
                "gameId": "1207658962",
                "buildId": "test-build",
                "name": "Ultima IV",
                "language": "English"
            }"#,
        )
        .unwrap();

        let report = inspect_installation(&temporary.0).unwrap();

        assert_eq!(report.layout, SourceLayout::GogMacAppBundle);
        assert_eq!(report.game_directory, game);
        let metadata = report.gog_metadata.unwrap();
        assert_eq!(metadata.game_id, GOG_GAME_ID);
        assert_eq!(metadata.name, "Ultima IV");
    }

    #[test]
    fn rejects_an_unrelated_directory() {
        let temporary = TempDirectory::new();

        let error = inspect_installation(&temporary.0).unwrap_err();

        assert!(matches!(error, DetectionError::UnrecognizedLayout(_)));
    }

    #[test]
    fn rejects_an_invalid_shapes_length() {
        let error = decode_shapes_ega(&vec![0; SHAPES_EGA_SIZE - 1]).unwrap_err();

        assert!(matches!(
            error,
            ShapesError::InvalidLength {
                expected: SHAPES_EGA_SIZE,
                actual
            } if actual == SHAPES_EGA_SIZE - 1
        ));
    }

    #[test]
    fn decodes_high_nibble_before_low_nibble() {
        let mut shapes = vec![0; SHAPES_EGA_SIZE];
        shapes[0] = 0x1e;

        let tiles = decode_shapes_ega(&shapes).unwrap();

        assert_eq!(tiles.len(), EGA_TILE_COUNT);
        assert_eq!(tiles.tile_width(), EGA_TILE_WIDTH);
        assert_eq!(tiles.tile_height(), EGA_TILE_HEIGHT);
        assert_eq!(tiles.pixel(0, 0, 0), Some(EGA_PALETTE[1]));
        assert_eq!(tiles.pixel(0, 1, 0), Some(EGA_PALETTE[14]));
    }

    #[test]
    fn decodes_the_raw_ega_charset() {
        let mut charset = vec![0; CHARSET_EGA_SIZE];
        charset[0] = 0x1e;

        let font = decode_charset_ega(&charset).unwrap();

        assert_eq!(font.len(), 256);
        assert_eq!(font.glyph_width(), 8);
        assert_eq!(font.glyph_height(), 8);
    }

    #[test]
    fn decodes_all_virtue_questions_from_title_data() {
        let mut title = vec![0; INTRO_QUESTIONS_OFFSET];
        for index in 0..INTRO_QUESTION_COUNT {
            title.extend(format!("Question {index}").bytes());
            title.push(0);
        }

        let content = decode_new_game_content(&title).unwrap();

        assert_eq!(content.questions.len(), 28);
        assert_eq!(content.questions[27], "Question 27");
        assert_eq!(content.professions[0].position, Position { x: 231, y: 136 });
        assert_eq!(content.food_hundredths, 30_000);
        assert_eq!(content.gold, 200);
    }

    #[test]
    fn decodes_fixed_width_u4_lzw_root_codes() {
        let compressed = [0x00, 0x10, 0x02, 0x00, 0x30];

        let decoded = decompress_u4_lzw(&compressed).unwrap();

        assert_eq!(decoded, [1, 2, 3]);
    }

    #[test]
    fn decodes_u4_rle_literals_and_runs() {
        let compressed = [1, 2, 3, 4, 5];

        let decoded = decompress_u4_rle(&compressed).unwrap();

        assert_eq!(decoded, [1, 4, 4, 4, 5]);
        assert!(decompress_u4_rle(&[2, 3]).is_none());
    }

    #[test]
    fn decodes_chunked_world_map_into_rows() {
        let mut source = vec![0; WORLD_MAP_SIZE];
        let x = 33_usize;
        let y = 34_usize;
        let chunk_index = (y / 32) * 8 + (x / 32);
        let source_offset = chunk_index * 1024 + (y % 32) * 32 + (x % 32);
        source[source_offset] = 7;

        let map = decode_world_map(&source).unwrap();

        assert_eq!(map.width(), WORLD_MAP_WIDTH);
        assert_eq!(map.height(), WORLD_MAP_HEIGHT);
        assert_eq!(map.tile_wrapped(33, 34), TileId(7));
        assert_eq!(map.tile_wrapped(34, 33), TileId(0));
    }

    #[test]
    fn decodes_dos_combat_map_and_start_tables() {
        let mut source = vec![0; COMBAT_MAP_SIZE];
        for index in 0..COMBAT_CREATURE_COUNT {
            source[COMBAT_CREATURE_X_OFFSET + index] = u8::try_from(index % 11).unwrap();
            source[COMBAT_CREATURE_Y_OFFSET + index] = u8::try_from(index / 2 % 11).unwrap();
        }
        for index in 0..COMBAT_PARTY_COUNT {
            source[COMBAT_PARTY_X_OFFSET + index] = u8::try_from(index + 1).unwrap();
            source[COMBAT_PARTY_Y_OFFSET + index] = 9;
        }
        source[COMBAT_TILES_OFFSET + 3 * 11 + 5] = 55;

        let combat = decode_combat_map(&source).unwrap();

        assert_eq!(combat.map.width(), 11);
        assert_eq!(combat.map.height(), 11);
        assert_eq!(combat.map.tile(5, 3), Some(TileId(55)));
        assert_eq!(combat.creature_starts[0], Position { x: 0, y: 0 });
        assert_eq!(combat.party_starts[7], Position { x: 8, y: 9 });
    }

    #[test]
    fn rejects_out_of_bounds_combat_start() {
        let mut source = vec![0; COMBAT_MAP_SIZE];
        source[COMBAT_PARTY_X_OFFSET] = 11;

        let error = decode_combat_map(&source).unwrap_err();

        assert!(matches!(
            error,
            CombatMapError::InvalidStart {
                group: "party",
                index: 0,
                position: Position { x: 11, y: 0 }
            }
        ));
    }

    #[test]
    fn loads_each_surface_creature_for_every_supported_battlefield() {
        let temporary = TempDirectory::new();
        for battlefield in DOS_SURFACE_BATTLEFIELDS {
            fs::write(temporary.0.join(battlefield.file), vec![0; COMBAT_MAP_SIZE]).unwrap();
        }

        let encounters = load_surface_encounters(&temporary.0).unwrap();
        let names = encounters
            .iter()
            .map(|encounter| encounter.name.as_str())
            .collect::<std::collections::HashSet<_>>();
        let terrains = encounters
            .iter()
            .flat_map(|encounter| encounter.surface_tiles.iter().map(|tile| tile.0))
            .collect::<std::collections::HashSet<_>>();

        assert_eq!(encounters.len(), 80);
        assert_eq!(names.len(), 16);
        assert_eq!(terrains.len(), 5);
        assert!(names.contains("Orc"));
        assert!(names.contains("Balron"));
        assert_eq!(
            encounters
                .iter()
                .find(|encounter| encounter.name == "Python")
                .map(|encounter| encounter.tile),
            Some(TileId(204))
        );
    }

    #[test]
    fn decodes_row_major_city_map_before_npc_records() {
        let mut source = vec![0; CITY_MAP_SIZE + 256];
        source[3 * 32 + 5] = 42;
        source[CITY_MAP_SIZE] = 99;

        let map = decode_city_map(&source).unwrap();

        assert_eq!(map.width(), 32);
        assert_eq!(map.height(), 32);
        assert_eq!(map.tile(5, 3), Some(TileId(42)));
        assert_eq!(map.tile(0, 0), Some(TileId(0)));
    }

    #[test]
    fn decodes_city_people_and_their_talk_identity() {
        let mut city = vec![0; CITY_FILE_SIZE];
        city[CITY_PERSON_TILE_OFFSET] = 35;
        city[CITY_PERSON_X_OFFSET] = 4;
        city[CITY_PERSON_Y_OFFSET] = 5;
        city[CITY_PERSON_MOVEMENT_OFFSET] = 1;
        city[CITY_PERSON_CONVERSATION_OFFSET] = 1;
        let mut talk = vec![0; TALK_RECORD_SIZE];
        talk[0] = 5;
        let mut cursor = 3;
        for string in [
            "Iolo",
            "he",
            "A bard singing",
            "I sing for Britain.",
            "I am well.",
            "Music is my life.",
            "My lute is nearby.",
            "Dost thou love music?",
            "Then sing!",
            "Then listen.",
            "MUSI",
            "LUTE",
        ] {
            let bytes = string.as_bytes();
            talk[cursor..cursor + bytes.len()].copy_from_slice(bytes);
            cursor += bytes.len() + 1;
        }

        let people = decode_city_people(&city, &talk);

        assert_eq!(people.len(), 1);
        assert_eq!(people[0].tile, TileId(35));
        assert_eq!(people[0].position, Position { x: 4, y: 5 });
        assert_eq!(people[0].movement, PersonMovement::Wander);
        let dialogue = people[0].dialogue.as_ref().unwrap();
        assert_eq!(dialogue.name, "Iolo");
        assert_eq!(dialogue.pronoun, "he");
        assert_eq!(dialogue.description, "A bard singing");
        assert_eq!(dialogue.job, "I sing for Britain.");
        assert_eq!(dialogue.topics.len(), 2);
        assert_eq!(dialogue.topics[0].keyword, "MUSI");
        assert_eq!(dialogue.follow_up, Some(DialogueTrigger::Topic(0)));
        assert_eq!(dialogue.yes, "Then sing!");
    }

    #[test]
    fn loads_a_location_from_its_supplied_specification() {
        let temporary = TempDirectory::new();
        let mut city = vec![0; CITY_FILE_SIZE];
        city[CITY_PERSON_TILE_OFFSET] = 35;
        city[CITY_PERSON_X_OFFSET] = 4;
        city[CITY_PERSON_Y_OFFSET] = 5;
        city[CITY_PERSON_MOVEMENT_OFFSET] = 1;
        fs::write(temporary.0.join("TEST.ULT"), city).unwrap();
        fs::write(temporary.0.join("TEST.TLK"), []).unwrap();
        let spec = DosLocationSpec {
            id: LocationId(42),
            name: "Test",
            map_file: "TEST.ULT",
            talk_file: "TEST.TLK",
            overworld_entrance: Some(Position { x: 7, y: 8 }),
            start: Position { x: 9, y: 10 },
            border_tile: TileId(4),
            portals: &[],
        };

        let location = load_location(&temporary.0, &spec).unwrap();

        assert_eq!(location.id, LocationId(42));
        assert_eq!(location.name, "Test");
        assert_eq!(location.overworld_entrance, Some(Position { x: 7, y: 8 }));
        assert_eq!(location.start, Position { x: 9, y: 10 });
        assert_eq!(location.people.len(), 1);
        assert_eq!(location.people[0].movement, PersonMovement::Wander);
    }

    #[test]
    fn location_catalog_has_unique_ids_entrances_and_files() {
        let mut ids = DOS_LOCATIONS
            .iter()
            .map(|location| location.id)
            .collect::<Vec<_>>();
        ids.sort_unstable_by_key(|id| id.0);
        ids.dedup();
        let mut entrances = DOS_LOCATIONS
            .iter()
            .filter_map(|location| location.overworld_entrance)
            .collect::<Vec<_>>();
        entrances.sort_unstable_by_key(|position| (position.y, position.x));
        entrances.dedup();
        let mut map_files = DOS_LOCATIONS
            .iter()
            .map(|location| location.map_file)
            .collect::<Vec<_>>();
        map_files.sort_unstable();
        map_files.dedup();

        assert_eq!(DOS_LOCATIONS.len(), 17);
        assert_eq!(ids.len(), DOS_LOCATIONS.len());
        assert_eq!(entrances.len(), 16);
        assert_eq!(map_files.len(), DOS_LOCATIONS.len());
        assert!(DOS_LOCATIONS.iter().all(|location| {
            location.start.x < CITY_MAP_WIDTH && location.start.y < CITY_MAP_HEIGHT
        }));

        let first_floor = DOS_LOCATIONS
            .iter()
            .find(|location| location.id == LocationId(1))
            .unwrap();
        let second_floor = DOS_LOCATIONS
            .iter()
            .find(|location| location.id == LocationId(56))
            .unwrap();
        assert_eq!(first_floor.portals.len(), 2);
        assert!(
            first_floor
                .portals
                .iter()
                .all(|portal| portal.destination == second_floor.id)
        );
        assert!(second_floor.overworld_entrance.is_none());
        assert_eq!(second_floor.portals.len(), 2);
        assert!(
            second_floor
                .portals
                .iter()
                .all(|portal| portal.destination == first_floor.id)
        );
    }

    #[test]
    fn preserves_known_and_unknown_city_movement_behaviors() {
        assert_eq!(decode_person_movement(0), PersonMovement::Fixed);
        assert_eq!(decode_person_movement(1), PersonMovement::Wander);
        assert_eq!(decode_person_movement(0x80), PersonMovement::FollowAvatar);
        assert_eq!(decode_person_movement(0xff), PersonMovement::AttackAvatar);
        assert_eq!(decode_person_movement(7), PersonMovement::Unknown(7));
    }

    #[test]
    fn rejects_an_invalid_world_map_length() {
        let error = decode_world_map(&vec![0; WORLD_MAP_SIZE - 1]).unwrap_err();

        assert!(matches!(
            error,
            WorldError::InvalidLength {
                expected: WORLD_MAP_SIZE,
                actual
            } if actual == WORLD_MAP_SIZE - 1
        ));
    }

    #[test]
    fn decodes_initial_party_location() {
        let mut party = vec![0; PARTY_STATE_SIZE];
        party[PARTY_X_OFFSET] = 86;
        party[PARTY_Y_OFFSET] = 108;
        party[PARTY_MOVES_OFFSET..PARTY_MOVES_OFFSET + 4]
            .copy_from_slice(&23_456_u32.to_le_bytes());
        party[PARTY_TRANSPORT_OFFSET..PARTY_TRANSPORT_OFFSET + 2]
            .copy_from_slice(&0x001f_u16.to_le_bytes());
        party[PARTY_LOCATION_OFFSET..PARTY_LOCATION_OFFSET + 2]
            .copy_from_slice(&0_u16.to_le_bytes());

        let state = decode_party_state(&party).unwrap();

        assert_eq!(state.moves, 23_456);
        assert_eq!(state.position, Position { x: 86, y: 108 });
        assert_eq!(state.transport, TransportMode::Foot);
        assert_eq!(state.transport_tile, TileId(0x1f));
        assert_eq!(state.location, 0);
        assert!(state.members.is_empty());
    }

    #[test]
    fn decodes_active_party_members_and_resources() {
        let mut party = vec![0; PARTY_STATE_SIZE];
        party[PARTY_TRANSPORT_OFFSET..PARTY_TRANSPORT_OFFSET + 2]
            .copy_from_slice(&0x001f_u16.to_le_bytes());
        party[PARTY_MEMBERS_OFFSET..PARTY_MEMBERS_OFFSET + 2].copy_from_slice(&2_u16.to_le_bytes());
        party[PARTY_FOOD_OFFSET..PARTY_FOOD_OFFSET + 4].copy_from_slice(&12_345_u32.to_le_bytes());
        party[PARTY_GOLD_OFFSET..PARTY_GOLD_OFFSET + 2].copy_from_slice(&678_u16.to_le_bytes());

        let first = PARTY_HEADER_SIZE;
        party[first..first + 2].copy_from_slice(&200_u16.to_le_bytes());
        party[first + 16..first + 18].copy_from_slice(&3_u16.to_le_bytes());
        party[first + 20..first + 25].copy_from_slice(b"Iolo\0");
        party[first + 37] = 5;
        party[first + 38] = b'G';
        let second = PARTY_HEADER_SIZE + PARTY_MEMBER_RECORD_SIZE;
        party[second..second + 2].copy_from_slice(&150_u16.to_le_bytes());
        party[second + 20..second + 26].copy_from_slice(b"Jaana\0");
        party[second + 38] = b'P';

        let state = decode_party_state(&party).unwrap();

        assert_eq!(state.members.len(), 2);
        assert_eq!(state.members[0].name, "Iolo");
        assert_eq!(state.members[0].hit_points, 200);
        assert_eq!(state.members[0].combat_tile, TileId(37));
        assert_eq!(state.members[0].weapon_name, "Sling");
        assert_eq!(state.members[0].attack_damage, 32);
        assert_eq!(state.members[0].attack_range, 11);
        assert!(!state.members[0].attacks_through_party);
        assert_eq!(state.members[1].status, PartyStatus::Poisoned);
        assert_eq!(state.food_hundredths, 12_345);
        assert_eq!(state.gold, 678);
    }

    #[test]
    fn current_save_takes_precedence_over_the_new_game_template() {
        let temporary = TempDirectory::new();
        let mut template = vec![0; PARTY_STATE_SIZE];
        template[PARTY_X_OFFSET] = 10;
        template[PARTY_TRANSPORT_OFFSET..PARTY_TRANSPORT_OFFSET + 2]
            .copy_from_slice(&0x001f_u16.to_le_bytes());
        let mut saved = template.clone();
        saved[PARTY_X_OFFSET] = 42;
        fs::write(temporary.0.join("PARTY.NEW"), template).unwrap();
        fs::write(temporary.0.join("PARTY.SAV"), saved).unwrap();

        let state = load_party(&temporary.0).unwrap();

        assert_eq!(state.position.x, 42);
    }

    #[test]
    fn decodes_all_known_transport_classes() {
        for (value, expected) in [
            (0x10_u16, TransportMode::Ship),
            (0x14, TransportMode::Horse),
            (0x18, TransportMode::Balloon),
            (0x1f, TransportMode::Foot),
        ] {
            let mut party = vec![0; PARTY_STATE_SIZE];
            party[PARTY_TRANSPORT_OFFSET..PARTY_TRANSPORT_OFFSET + 2]
                .copy_from_slice(&value.to_le_bytes());

            assert_eq!(decode_party_state(&party).unwrap().transport, expected);
        }
    }

    #[test]
    fn dos_surface_rules_distinguish_land_and_water_transport() {
        let rules = surface_movement_rules().unwrap();
        let map = WorldMap::new(2, 1, vec![TileId(4), TileId(0)]).unwrap();
        let tiles = TileSet::from_rgba8(1, 1, vec![0; EGA_TILE_COUNT * 4]).unwrap();
        let mut walker = ultimate4_core::Engine::new();
        walker
            .load_world(
                tiles.clone(),
                map.clone(),
                Position { x: 0, y: 0 },
                TileId(31),
                TransportMode::Foot,
                rules.clone(),
            )
            .unwrap();
        let mut ship = ultimate4_core::Engine::new();
        ship.load_world(
            tiles,
            map,
            Position { x: 1, y: 0 },
            TileId(16),
            TransportMode::Ship,
            rules,
        )
        .unwrap();

        assert!(matches!(
            walker.update(ultimate4_core::Action::MoveEast),
            ultimate4_core::ActionOutcome::Blocked { .. }
        ));
        assert!(matches!(
            ship.update(ultimate4_core::Action::MoveWest),
            ultimate4_core::ActionOutcome::Blocked { .. }
        ));
    }
}
