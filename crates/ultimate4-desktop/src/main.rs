use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use pixels::{Pixels, ScalingMode, SurfaceTexture};
use ultimate4_core::{
    Action, ActionOutcome, EncounterDefinition, Engine, Framebuffer, LOGICAL_HEIGHT, LOGICAL_WIDTH,
    LoadWorldError, LocationMap, PixelFormat, UiMode,
};
use ultimate4_dos::{
    DetectionReport, inspect_installation, load_charset_ega, load_locations, load_new_game_content,
    load_party, load_shapes_ega, load_surface_encounters, load_ui_graphics, load_world_map,
    surface_movement_rules,
};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, KeyEvent, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Window, WindowId};

const WINDOW_SCALE: u32 = 3;
const ANIMATION_INTERVAL: Duration = Duration::from_millis(250);

#[derive(Default)]
struct App {
    window: Option<Arc<Window>>,
    pixels: Option<Pixels<'static>>,
    engine: Engine,
    next_animation: Option<Instant>,
}

impl App {
    fn create_window(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let logical_size = LogicalSize::new(
            f64::from(LOGICAL_WIDTH * WINDOW_SCALE),
            f64::from(LOGICAL_HEIGHT * WINDOW_SCALE),
        );
        let minimum_size = LogicalSize::new(f64::from(LOGICAL_WIDTH), f64::from(LOGICAL_HEIGHT));
        let attributes = Window::default_attributes()
            .with_title("Ultimate4")
            .with_inner_size(logical_size)
            .with_min_inner_size(minimum_size);

        let window = Arc::new(event_loop.create_window(attributes)?);
        let size = window.inner_size();
        let surface_texture = SurfaceTexture::new(size.width, size.height, Arc::clone(&window));
        let mut pixels = Pixels::new(LOGICAL_WIDTH, LOGICAL_HEIGHT, surface_texture)?;
        pixels.set_scaling_mode(ScalingMode::PixelPerfect);

        self.pixels = Some(pixels);
        self.window = Some(window);
        self.request_redraw();
        Ok(())
    }

    fn request_redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn handle_key(&mut self, event: &KeyEvent) -> (bool, bool) {
        if event.state != ElementState::Pressed {
            return (false, false);
        }

        let gameplay = self.engine.ui_mode() == UiMode::Gameplay;
        let text_entry = self.engine.accepts_text_input();
        let action = match event.physical_key {
            PhysicalKey::Code(KeyCode::ArrowUp) => Action::MoveNorth,
            PhysicalKey::Code(KeyCode::ArrowDown) => Action::MoveSouth,
            PhysicalKey::Code(KeyCode::ArrowLeft) => Action::MoveWest,
            PhysicalKey::Code(KeyCode::ArrowRight) => Action::MoveEast,
            PhysicalKey::Code(KeyCode::KeyW) if gameplay && !text_entry => Action::MoveNorth,
            PhysicalKey::Code(KeyCode::KeyS) if gameplay && !text_entry => Action::MoveSouth,
            PhysicalKey::Code(KeyCode::KeyA) if gameplay && !text_entry => Action::MoveWest,
            PhysicalKey::Code(KeyCode::KeyD) if gameplay && !text_entry => Action::MoveEast,
            PhysicalKey::Code(KeyCode::KeyE) if gameplay && !text_entry => Action::Confirm,
            PhysicalKey::Code(KeyCode::KeyF) if gameplay && !text_entry => Action::Attack,
            PhysicalKey::Code(KeyCode::KeyT) if gameplay && !text_entry => Action::Talk,
            PhysicalKey::Code(KeyCode::Space) if text_entry => Action::Text(' '),
            PhysicalKey::Code(KeyCode::Enter | KeyCode::Space) => Action::Confirm,
            PhysicalKey::Code(KeyCode::Escape) => Action::Cancel,
            PhysicalKey::Code(KeyCode::Backspace) => Action::Backspace,
            _ => {
                let Some(character) = event.text.as_deref().and_then(|text| text.chars().next())
                else {
                    return (false, false);
                };
                Action::Text(character)
            }
        };
        if event.repeat && !action_accepts_repeat(action, text_entry) {
            return (false, false);
        }

        let outcome = self.engine.update(action);
        (true, outcome == ActionOutcome::QuitRequested)
    }

    fn resize(&mut self, size: PhysicalSize<u32>) -> Result<(), pixels::Error> {
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }

        if let Some(pixels) = &mut self.pixels {
            pixels.resize_surface(size.width, size.height)?;
        }
        Ok(())
    }

    fn draw(&mut self) -> Result<(), Box<dyn Error>> {
        let Some(pixels) = &mut self.pixels else {
            return Ok(());
        };

        {
            let stride = usize::try_from(LOGICAL_WIDTH)? * 4;
            let mut framebuffer = Framebuffer::new(
                pixels.frame_mut(),
                LOGICAL_WIDTH,
                LOGICAL_HEIGHT,
                stride,
                PixelFormat::Rgba8,
            )?;
            self.engine.render(&mut framebuffer)?;
        }

        pixels.render()?;
        Ok(())
    }

    fn report_fatal_error(event_loop: &ActiveEventLoop, error: &dyn Error) {
        eprintln!("Ultimate4 stopped: {error}");
        event_loop.exit();
    }
}

const fn action_accepts_repeat(action: Action, text_entry: bool) -> bool {
    matches!(
        action,
        Action::MoveNorth | Action::MoveSouth | Action::MoveEast | Action::MoveWest
    ) || matches!(action, Action::Backspace)
        || matches!(action, Action::Text(_)) && text_entry
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_none() {
            if let Err(error) = self.create_window(event_loop) {
                Self::report_fatal_error(event_loop, error.as_ref());
            }
        } else {
            self.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.window.as_ref().map(|window| window.id()) != Some(window_id) {
            return;
        }

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Err(error) = self.resize(size) {
                    Self::report_fatal_error(event_loop, &error);
                } else {
                    self.request_redraw();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                let (handled, quit_requested) = self.handle_key(&event);
                if quit_requested {
                    event_loop.exit();
                } else if handled {
                    self.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.draw() {
                    Self::report_fatal_error(event_loop, error.as_ref());
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let mut deadline = self.next_animation.unwrap_or(now + ANIMATION_INTERVAL);
        let mut changed = false;
        while now >= deadline {
            changed |= self.engine.advance_animation();
            deadline += ANIMATION_INTERVAL;
        }
        self.next_animation = Some(deadline);
        if changed {
            self.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::WaitUntil(deadline));
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let startup_mode = parse_startup_mode()?;
    let mut app = App::default();

    match startup_mode {
        StartupMode::Run(None) => {}
        StartupMode::Run(Some(path)) => {
            let report = inspect_installation(path)?;
            if !report.is_known_and_complete() {
                print_detection_report(&report);
                return Err(
                    "the selected DOS data does not match a complete known revision".into(),
                );
            }
            let font = load_charset_ega(&report.game_directory)?;
            let new_game = load_new_game_content(&report.game_directory)?;
            let ui_graphics = load_ui_graphics(&report.game_directory)?;
            let tiles = load_shapes_ega(&report.game_directory)?;
            let map = load_world_map(&report.game_directory)?;
            let locations = load_locations(&report.game_directory)?;
            let encounters = load_surface_encounters(&report.game_directory)?;
            let party = load_party(&report.game_directory)?;
            let overview = party.overview();
            app.engine.load_world(
                tiles,
                map,
                party.position,
                party.transport_tile,
                party.transport,
                surface_movement_rules()?,
            )?;
            app.engine.set_move_count(party.moves)?;
            install_locations(&mut app.engine, locations)?;
            install_encounters(&mut app.engine, encounters)?;
            app.engine.install_gameplay_ui(font, overview);
            app.engine.install_new_game_content(new_game);
            app.engine.install_ui_graphics(ui_graphics);
            println!(
                "Loaded Britannia at ({}, {}) from {}",
                party.position.x,
                party.position.y,
                report.game_directory.display()
            );
        }
        StartupMode::Inspect(path) => {
            let report = inspect_installation(path)?;
            print_detection_report(&report);
            if report.is_known_and_complete() {
                inspect_known_installation(&report, &mut app)?;
            }
            return Ok(());
        }
    }

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Wait);
    event_loop.run_app(&mut app)?;
    Ok(())
}

fn inspect_known_installation(
    report: &DetectionReport,
    app: &mut App,
) -> Result<(), Box<dyn Error>> {
    let font = load_charset_ega(&report.game_directory)?;
    let new_game = load_new_game_content(&report.game_directory)?;
    let ui_graphics = load_ui_graphics(&report.game_directory)?;
    let tiles = load_shapes_ega(&report.game_directory)?;
    let map = load_world_map(&report.game_directory)?;
    let locations = load_locations(&report.game_directory)?;
    let encounters = load_surface_encounters(&report.game_directory)?;
    let party = load_party(&report.game_directory)?;
    let tile_count = tiles.len();
    let tile_width = tiles.tile_width();
    let tile_height = tiles.tile_height();
    let map_width = map.width();
    let map_height = map.height();
    let location_summaries = locations.iter().map(location_summary).collect::<Vec<_>>();
    let surface_location_count = locations
        .iter()
        .filter(|location| location.overworld_entrance.is_some())
        .count();
    let active_members = party.members.len();
    let encounter_profile_count = encounters.len();
    let mut encounter_names = encounters
        .iter()
        .map(|encounter| encounter.name.clone())
        .collect::<Vec<_>>();
    encounter_names.sort_unstable();
    encounter_names.dedup();
    let mut encounter_terrains = encounters
        .iter()
        .flat_map(|encounter| encounter.surface_tiles.iter().map(|tile| tile.0))
        .collect::<Vec<_>>();
    encounter_terrains.sort_unstable();
    encounter_terrains.dedup();
    let overview = party.overview();
    app.engine.load_world(
        tiles,
        map,
        party.position,
        party.transport_tile,
        party.transport,
        surface_movement_rules()?,
    )?;
    app.engine.set_move_count(party.moves)?;
    install_locations(&mut app.engine, locations)?;
    install_encounters(&mut app.engine, encounters)?;
    app.engine.install_gameplay_ui(font, overview);
    app.engine.install_new_game_content(new_game);
    app.engine.install_ui_graphics(ui_graphics);
    println!("  Graphics: {tile_count} tiles, {tile_width}×{tile_height} pixels, 16-color EGA");
    println!(
        "  World: {}×{} tiles, initial position ({}, {}), location {:#04x}, {:?}, {} moves",
        map_width,
        map_height,
        party.position.x,
        party.position.y,
        party.location,
        party.transport,
        party.moves
    );
    println!(
        "  Locations: {} ({surface_location_count} surface)",
        location_summaries.len()
    );
    for summary in location_summaries {
        println!("    {summary}");
    }
    println!(
        "  Combat: {} creatures across {} terrain maps ({encounter_profile_count} profiles)",
        encounter_names.len(),
        encounter_terrains.len()
    );
    println!(
        "  Party: {active_members} active, food {}, gold {}",
        party.food_hundredths / 100,
        party.gold
    );
    Ok(())
}

fn location_summary(location: &LocationMap) -> String {
    let conversations = location
        .people
        .iter()
        .filter(|person| person.dialogue.is_some())
        .count();
    format!(
        "{}: {}×{} tiles, {} people, {conversations} conversations",
        location.name,
        location.map.width(),
        location.map.height(),
        location.people.len()
    )
}

fn install_locations(
    engine: &mut Engine,
    locations: Vec<LocationMap>,
) -> Result<(), LoadWorldError> {
    for location in locations {
        engine.install_location(location)?;
    }
    Ok(())
}

fn install_encounters(
    engine: &mut Engine,
    encounters: Vec<EncounterDefinition>,
) -> Result<(), LoadWorldError> {
    for encounter in encounters {
        engine.install_encounter(encounter)?;
    }
    Ok(())
}

enum StartupMode {
    Run(Option<PathBuf>),
    Inspect(PathBuf),
}

fn parse_startup_mode() -> Result<StartupMode, Box<dyn Error>> {
    let mut arguments = std::env::args_os().skip(1);
    let Some(command) = arguments.next() else {
        return Ok(StartupMode::Run(None));
    };

    if command != "--data" && command != "--inspect-data" {
        return Err(format!(
            "unknown argument {}; expected --data <path> or --inspect-data <path>",
            command.to_string_lossy()
        )
        .into());
    }

    let path = arguments
        .next()
        .ok_or("the data option requires a game directory or macOS app path")?;
    if let Some(extra) = arguments.next() {
        return Err(format!("unexpected argument {}", extra.to_string_lossy()).into());
    }

    let path = PathBuf::from(path);
    if command == "--inspect-data" {
        Ok(StartupMode::Inspect(path))
    } else {
        Ok(StartupMode::Run(Some(path)))
    }
}

fn print_detection_report(report: &DetectionReport) {
    println!("Ultima IV data inspection");
    println!("  Selected: {}", report.selected_path.display());
    println!("  Layout: {}", report.layout);
    println!("  Game data: {}", report.game_directory.display());
    println!("  Revision: {}", report.revision);
    if let Some(metadata) = &report.gog_metadata {
        println!(
            "  GOG metadata: {} (game {}, build {}, {})",
            metadata.name, metadata.game_id, metadata.build_id, metadata.language
        );
    }
    println!(
        "  Anchor files: {}/{} recognized",
        report
            .files
            .iter()
            .filter(|file| file.matches_known_revision)
            .count(),
        report.files.len() + report.missing_anchor_files.len()
    );
    for file in &report.files {
        let status = if file.matches_known_revision {
            "match"
        } else {
            "unknown"
        };
        println!("    {:<12} {:>8} bytes  {status}", file.name, file.size);
    }
    for missing in &report.missing_anchor_files {
        println!("    {missing:<12} missing");
    }
    for warning in &report.warnings {
        println!("  Warning: {warning}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeats_navigation_and_name_editing_but_not_commands() {
        assert!(action_accepts_repeat(Action::MoveNorth, false));
        assert!(action_accepts_repeat(Action::MoveSouth, false));
        assert!(action_accepts_repeat(Action::Text('a'), true));
        assert!(action_accepts_repeat(Action::Backspace, true));
        assert!(!action_accepts_repeat(Action::Confirm, false));
        assert!(!action_accepts_repeat(Action::Talk, false));
        assert!(!action_accepts_repeat(Action::Attack, false));
        assert!(!action_accepts_repeat(Action::Text('a'), false));
    }
}
