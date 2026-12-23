use crate::{
    color::ColorScheme,
    render::Renderer,
    strategy::{SnakeSolver, SnakeStrategy, StrategyKind},
    utility::Uvec2,
};
use rand::{prelude::IteratorRandom, thread_rng};
use std::collections::HashSet;
use std::io::{self, stdout};

pub struct World {
    size: Uvec2,
    n_steps: u64,
    n_parts: u64,
    empty: HashSet<Uvec2>,
    snake: SnakeSolver,
    renderer: Renderer,
    food_pos: Uvec2,
}

impl World {
    pub fn new(
        width: usize,
        height: usize,
        n_parts: usize,
        strategy: StrategyKind,
        color_scheme: ColorScheme,
    ) -> io::Result<Self> {
        let size = Uvec2 { x: width, y: height };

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
        let snake = strategy.build(start, n_parts, size);
        empty.remove(&start);
        // =============================================================================================================

        // ================================================= Set Food ==================================================
        let food_pos = Self::find_random_empty(&empty);
        // =============================================================================================================

        let mut renderer = Renderer::new(size, color_scheme);
        {
            let mut out = stdout().lock();
            renderer.render_initial(&mut out, snake.peek_head(), food_pos)?;
        }

        Ok(Self {
            size,
            n_steps: 0,
            n_parts: n_parts as u64,
            empty,
            snake,
            renderer,
            food_pos,
        })
    }

    pub fn simulation_step(&mut self) -> io::Result<GameState> {
        self.n_steps += 1;

        // =============================================== Update Snake ================================================
        let (clear_option, new_pos) = self.snake.step(self.food_pos);
        // =============================================================================================================

        // ================================== Handle Collision & Update Empty ==========================================
        let cleared_tail = if let Some(pos) = clear_option
            && self.n_steps >= self.n_parts
        {
            self.empty.insert(pos);
            Some(pos)
        } else {
            None
        };

        if self.snake.get_length() == self.size.x * self.size.y {
            let mut out = stdout().lock();
            self.renderer
                .render_step(&mut out, self.snake.body(), cleared_tail, None, self.n_steps)?;
            return Ok(GameState::Win);
        }
        if !self.empty.contains(&new_pos) {
            return Ok(GameState::Loss);
        }

        self.empty.remove(&new_pos);
        // =============================================================================================================

        // ================================================ Handle Food ================================================
        let new_food = if new_pos == self.food_pos {
            self.food_pos = Self::find_random_empty(&self.empty);
            Some(self.food_pos)
        } else {
            None
        };
        // =============================================================================================================

        // ================================================== Render ===================================================
        {
            let mut out = stdout().lock();
            self.renderer.render_step(
                &mut out,
                self.snake.body(),
                cleared_tail,
                new_food,
                self.n_steps,
            )?;
        }
        // =============================================================================================================

        Ok(GameState::Running)
    }

    fn find_random_empty(empty: &HashSet<Uvec2>) -> Uvec2 {
        let mut rng = thread_rng();
        *empty.iter().choose(&mut rng).expect("No empty cells")
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum GameState {
    Running,
    Win,
    Loss,
    Interrupt,
}
