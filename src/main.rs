use std::{
    io,
    process::ExitCode,
    time::{Duration, Instant},
};

use crossterm::{
    cursor::{Hide, Show},
    event::{self, Event, KeyCode, KeyModifiers},
    execute,
    terminal::{
        Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode,
        enable_raw_mode, size,
    },
};

mod args;
mod color;
mod hamilton;
mod render;
mod snake_cell_tree;
mod snake_hamilton;
mod strategy;
mod utility;
mod world;
use world::{GameState, World};

struct TerminalGuard;

impl TerminalGuard {
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        if let Err(e) = execute!(stdout, Hide, EnterAlternateScreen, Clear(ClearType::All)) {
            let _ = disable_raw_mode();
            return Err(e);
        }
        Ok(Self)
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let mut stdout = io::stdout();
        let _ = execute!(stdout, Show, LeaveAlternateScreen);
        let _ = disable_raw_mode();
    }
}

fn is_quit_key(code: KeyCode, modifiers: KeyModifiers) -> bool {
    code == KeyCode::Char('q')
        || (code == KeyCode::Char('c') && modifiers.contains(KeyModifiers::CONTROL))
}

fn main() -> ExitCode {
    // ============================================ Parse Arguments ============================================
    let args = match args::parse(std::env::args().skip(1)) {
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

fn run(args: args::Args) -> io::Result<()> {
    let (w, h) = size()?;
    let width = (w as usize) & !1;
    let height = (h as usize) & !1;
    if width < 2 || height < 2 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("terminal too small ({w}x{h}), need at least 2x2"),
        ));
    }

    let terminal = TerminalGuard::enter()?;
    let mut stdout = io::stdout();

    // ============================================ Hyperparameters ============================================
    let step_delay = args.step_delay;
    let n_parts = 3;
    let auto_replay = args.auto_replay;
    // =========================================================================================================

    // ============================================== Build World ==============================================
    let mut world = World::new(width, height, n_parts, args.strategy, args.color)?;
    // =========================================================================================================

    // =============================================== Game Loop ===============================================
    let final_state = loop {
        // simulation step
        let state = world.simulation_step()?;
        if state != GameState::Running {
            execute!(stdout, Clear(ClearType::All))?;
            if auto_replay {
                world = World::new(width, height, n_parts, args.strategy, args.color)?;
            } else {
                break state;
            }
        }

        // handle input until the next step deadline (or non-blocking when delay is zero)
        let mut interrupted = false;
        if step_delay.is_zero() {
            while event::poll(Duration::ZERO)? {
                if let Event::Key(key) = event::read()?
                    && is_quit_key(key.code, key.modifiers)
                {
                    interrupted = true;
                    break;
                }
            }
        } else {
            let deadline = Instant::now() + step_delay;
            while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
                if !event::poll(remaining)? {
                    break;
                }
                if let Event::Key(key) = event::read()?
                    && is_quit_key(key.code, key.modifiers)
                {
                    interrupted = true;
                    break;
                }
            }
        }
        if interrupted {
            break GameState::Interrupt;
        }
    };
    // =========================================================================================================

    drop(terminal);
    println!("Game ended by {:?}.", final_state);
    Ok(())
}
