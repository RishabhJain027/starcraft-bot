extern crate bwapi;
extern crate bwapi_sys;

use bwapi::aimodule::wrap_handler;
use bwapi::game::{Game, CoordinateType, EventHandler, CheatFlag};
use bwapi::unit::{Unit, UnitType};
use bwapi::player::Player;
use bwapi::position::Position;
use bwapi::color::Color;

use std::os::raw::c_void as void;

/// Entry point #1 exported by every BWAPI module.
/// Receives and stashes the Game pointer globally.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn gameInit(game: *mut void) {
    println!("[StarCraftBot] gameInit called!");
    bwapi_sys::BWAPIC_setGame(game as *mut bwapi_sys::Game);
}

/// Entry point #2 exported by every BWAPI module.
/// Instantiates the bot module and returns a C++ compatible vtable wrapper.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn newAIModule() -> *mut void {
    println!("[StarCraftBot] newAIModule called!");
    let bot = StarCraftBot::new("Antigravity-SCBW-Bot");
    wrap_handler(Box::new(bot))
}

pub struct StarCraftBot {
    name: String,
}

impl StarCraftBot {
    pub fn new(name: &str) -> Self {
        StarCraftBot {
            name: name.to_string(),
        }
    }

    /// Renders debug overlay on the screen (HUD).
    fn draw_debug_overlay(&mut self) {
        let game = Game::get();
        let frame = game.frame_count();
        let fps = game.average_fps();
        let apm = game.get_apm(false);

        let status_text = format!("{} | Frame: {} | FPS: {:.1} | APM: {}", self.name, frame, fps, apm);
        game.draw_text(CoordinateType::Screen, (10, 10), &status_text);
        game.draw_line(CoordinateType::Screen, (10, 22), (280, 22), Color::Green);
    }

    /// Executes worker mining micro and unit production.
    fn update_strategy(&mut self) {
        let game = Game::get();
        let player = game.self_player();

        for unit in player.units() {
            match unit.get_type() {
                // Worker Micro (SCV / Drone / Probe)
                UnitType::Terran_SCV | UnitType::Zerg_Drone | UnitType::Protoss_Probe => {
                    if !unit.is_idle() {
                        continue;
                    }

                    // If carrying cargo, return it to depot
                    if unit.is_carrying_gas() || unit.is_carrying_minerals() {
                        unit.return_cargo(false);
                        continue;
                    }

                    // Otherwise find the closest visible mineral patch and mine
                    if let Some(mineral) = game.minerals().min_by_key(|m| unit.distance_to(m)) {
                        unit.right_click(&mineral, false);
                    }
                }

                // Resource depots train workers
                UnitType::Terran_Command_Center => {
                    unit.train(UnitType::Terran_SCV);
                }
                UnitType::Protoss_Nexus => {
                    unit.train(UnitType::Protoss_Probe);
                }
                UnitType::Zerg_Hatchery | UnitType::Zerg_Lair | UnitType::Zerg_Hive => {
                    unit.train(UnitType::Zerg_Drone);
                }

                // Barracks / Production structures
                UnitType::Terran_Barracks => {
                    unit.train(UnitType::Terran_Marine);
                }
                UnitType::Protoss_Gateway => {
                    unit.train(UnitType::Protoss_Zealot);
                }

                _ => {}
            }
        }
    }
}

impl EventHandler for StarCraftBot {
    fn on_start(&mut self) {
        let game = Game::get();
        game.send_text(&format!("Hello from Rust! Bot [{}] initialized.", self.name));
        game.enable_flag(CheatFlag::UserInput);
        game.enable_flag(CheatFlag::CompleteMapInfo);
        println!("[StarCraftBot] Match started.");
    }

    fn on_frame(&mut self) {
        self.draw_debug_overlay();
        self.update_strategy();
    }

    fn on_end(&mut self, is_winner: bool) {
        println!("[StarCraftBot] Match ended. Winner: {}", is_winner);
    }

    fn on_send_text(&mut self, text: &str) {
        println!("[StarCraftBot] Sent text: {}", text);
    }

    fn on_receive_text(&mut self, _player: &mut Player, text: &str) {
        println!("[StarCraftBot] Received text: {}", text);
    }

    fn on_player_left(&mut self, player: &mut Player) {
        println!("[StarCraftBot] Player left: {:?}", player.name());
    }

    fn on_nuke_detect(&mut self, _target: Position) {}
    fn on_unit_discover(&mut self, _unit: &mut Unit) {}
    fn on_unit_evade(&mut self, _unit: &mut Unit) {}
    fn on_unit_show(&mut self, _unit: &mut Unit) {}
    fn on_unit_hide(&mut self, _unit: &mut Unit) {}
    fn on_unit_create(&mut self, _unit: &mut Unit) {}
    fn on_unit_destroy(&mut self, _unit: &mut Unit) {}
    fn on_unit_morph(&mut self, _unit: &mut Unit) {}
    fn on_unit_renegade(&mut self, _unit: &mut Unit) {}
    fn on_save_game(&mut self, game_name: &str) {
        println!("[StarCraftBot] Game saved: {}", game_name);
    }
    fn on_unit_complete(&mut self, _unit: &mut Unit) {}
}

