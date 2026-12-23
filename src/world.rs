use crate::{
    snake_hamilton::SnakeHamilton,
    utility::{Direction, Uvec2},
};
use crossterm::{
    cursor::MoveTo,
    queue,
    style::{Color, Print, ResetColor, SetBackgroundColor, SetForegroundColor},
};
use rand::{prelude::IteratorRandom, thread_rng};
use std::collections::HashSet;
use std::io::{self, Write, stdout};

pub struct World {
    size: Uvec2,
    color_snake: Color,
    color_food: Color,
    color_reset: Color,
    n_steps: u32,
    n_parts: u32,
    empty: HashSet<Uvec2>,
    snake: SnakeHamilton,
    food_pos: Uvec2,
}

impl World {
    pub fn new(
        width: usize,
        height: usize,
        n_parts: usize,
        color_snake: Color,
        color_food: Color,
        color_reset: Color,
    ) -> io::Result<Self> {
        let size = Uvec2 { x: width, y: height };
        let mut out = stdout();

        // ================================================ Build Empty ================================================
        let mut empty = HashSet::with_capacity(width * height);
        for x in 0..size.x {
            for y in 0..size.y {
                empty.insert(Uvec2 { x, y });
            }
        }
        // =============================================================================================================

        // ================================================ Build Snake ================================================
        assert!(n_parts >= 1, "Initial Snake Length too short!");
        let start = Uvec2 { x: 1, y: size.y / 2 };
        let snake = SnakeHamilton::new(start, n_parts, size);
        // add snake position to data structures
        empty.remove(&start);
        let head = snake.peek_head();
        let c1 = Direction::get_connection(head.from, head.to);
        Self::queue_cell(&mut out, start, c1, color_snake, color_reset)?;
        // =============================================================================================================

        // ================================================= Set Food ==================================================
        let food_pos = Self::find_random_empty(&empty);
        Self::queue_cell(&mut out, food_pos, Self::get_food_symbol(), color_food, color_reset)?;
        // =============================================================================================================

        out.flush()?;

        Ok(Self {
            size,
            color_snake,
            color_food,
            color_reset,
            n_steps: 0,
            n_parts: n_parts as u32,
            empty,
            snake,
            food_pos,
        })
    }

    pub fn simulation_step(&mut self) -> io::Result<GameState> {
        self.n_steps += 1;
        let mut out = stdout();

        // =============================================== Update Snake ================================================
        let (clear_option, new_pos) = self.snake.step(self.food_pos);
        // =============================================================================================================

        // ================================== Handle Collision & Update Empty, Frame ===================================
        if let Some(pos) = clear_option && self.n_steps >= self.n_parts {
            self.empty.insert(pos);
            Self::queue_cell(&mut out, pos, ' ', self.color_reset, self.color_reset)?;
        }

        if self.snake.get_length() == self.size.x * self.size.y {
            out.flush()?;
            return Ok(GameState::Win);
        }
        if !self.empty.contains(&new_pos) {
            out.flush()?;
            return Ok(GameState::Loss);
        }

        self.empty.remove(&new_pos);
        let head = self.snake.peek_head();
        let c = Direction::get_connection(head.from, head.to);
        Self::queue_cell(&mut out, new_pos, c, self.color_snake, self.color_reset)?;
        // =============================================================================================================

        // ================================================ Handle Food ================================================
        if new_pos == self.food_pos {
            self.food_pos = Self::find_random_empty(&self.empty);
            Self::queue_cell(
                &mut out,
                self.food_pos,
                Self::get_food_symbol(),
                self.color_food,
                self.color_reset,
            )?;
        }
        // =============================================================================================================

        out.flush()?;
        Ok(GameState::Running)
    }

    fn find_random_empty(empty: &HashSet<Uvec2>) -> Uvec2 {
        let mut rng = thread_rng();
        *empty.iter().choose(&mut rng).expect("No empty cells")
    }

    fn get_food_symbol() -> char {
        '\u{25CF}' // ●
    }

    fn queue_cell(out: &mut impl Write, pos: Uvec2, ch: char, fg: Color, bg: Color) -> io::Result<()> {
        queue!(
            out,
            MoveTo(pos.x as u16, pos.y as u16),
            SetForegroundColor(fg),
            SetBackgroundColor(bg),
            Print(ch),
            ResetColor
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum GameState {
    Running,
    Win,
    Loss,
    Interrupt,
}