use std::{io, process::ExitCode};

use crossterm::{
    event::{self, Event, KeyCode},
    execute,
    terminal::{enable_raw_mode, disable_raw_mode, size, EnterAlternateScreen, LeaveAlternateScreen, Clear, ClearType},
    cursor::{Hide, Show},
    style::{Color},
};

mod args;
mod utility;
mod world;
mod hamilton;
mod snake_hamilton;
use world::{World, GameState};

fn main() -> ExitCode {
    // ============================================ Parse Arguments ============================================
    let args: args::Args = match args::parse(std::env::args().skip(1)) {
        Ok(args::Parsed::Run(a)) => a,
        Ok(args::Parsed::Help) => {
            print!("{}", args::USAGE);
            return ExitCode::SUCCESS;
        }
        Err(e) => {
            eprintln!("snake: {e}\nTry 'snake --help'.");
            return ExitCode::from(2);
        }
    };
    // =========================================================================================================

    match run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("snake: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: args::Args) -> Result<(), io::Error> {
    let (w, h) = size()?;
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, Hide)?;
    execute!(stdout, EnterAlternateScreen)?;
    execute!(stdout, Clear(ClearType::All)).unwrap();

    // ============================================ Hyperparameters ============================================
    let step_delay = args.step_delay;
    let n_parts: usize = 3;
    let color_snake: Color = Color::Green;
    let color_food:  Color = Color::Yellow;
    let color_reset: Color = Color::Reset;
    let auto_replay: bool = args.auto_replay;
    // =========================================================================================================

    // ============================================== Build World ==============================================
    let width:  usize = if w  % 2 == 0 { w  as usize}  else { (w - 1) as usize};
    let height: usize = if h % 2 == 0 { h  as usize} else { (h - 1) as usize};
    assert!(width  >= 2, "width too small!");
    assert!(height >= 2, "height too small!");
    let mut world: World = World::new(width, height, n_parts, color_snake, color_food, color_reset);
    // =========================================================================================================
    
    // =============================================== Game Loop ===============================================
    let final_state: GameState;
    loop {
        // simulation step
        let state: GameState = world.simulation_step();
        if state != GameState::Running {
            execute!(stdout, Clear(ClearType::All)).unwrap();
            if auto_replay {
                world = World::new(width, height, n_parts, color_snake, color_food, color_reset);
            }
            else {
                final_state = state;
                break;
            }
        }

        // handle input
        if event::poll(step_delay)? {
            if let Event::Key(key) = event::read()? {
                if key.code == KeyCode::Char('q') {
                    final_state = GameState::Interrupt;
                    break;
                }
            }
        }
    }
    // =========================================================================================================

    disable_raw_mode()?;
    execute!(stdout, LeaveAlternateScreen)?;
    execute!(stdout, Show)?;
    println!("Game ended by {:?}.", final_state);
    Ok(())
}
