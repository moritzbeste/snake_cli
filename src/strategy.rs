use std::collections::VecDeque;

use crate::snake_cell_tree::SnakeCellTree;
use crate::snake_hamilton::SnakeHamilton;
use crate::utility::{BodySegment, Uvec2};

pub trait SnakeStrategy {
    fn step(&mut self, food_coordinates: Uvec2) -> (Option<Uvec2>, Uvec2);
    fn peek_head(&self) -> &BodySegment;
    fn body(&self) -> &VecDeque<BodySegment>;
    fn get_length(&self) -> usize;
}

/// Static-dispatch wrapper over available plug-and-play snake strategies.
pub enum SnakeSolver {
    Hamilton(SnakeHamilton),
    CellTree(SnakeCellTree),
}

impl SnakeStrategy for SnakeSolver {
    fn step(&mut self, food_coordinates: Uvec2) -> (Option<Uvec2>, Uvec2) {
        match self {
            Self::Hamilton(s) => s.step(food_coordinates),
            Self::CellTree(s) => s.step(food_coordinates),
        }
    }

    fn peek_head(&self) -> &BodySegment {
        match self {
            Self::Hamilton(s) => s.peek_head(),
            Self::CellTree(s) => s.peek_head(),
        }
    }

    fn body(&self) -> &VecDeque<BodySegment> {
        match self {
            Self::Hamilton(s) => s.body(),
            Self::CellTree(s) => s.body(),
        }
    }

    fn get_length(&self) -> usize {
        match self {
            Self::Hamilton(s) => s.get_length(),
            Self::CellTree(s) => s.get_length(),
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub enum StrategyKind {
    #[default]
    Hamilton,
    CellTree,
}

impl StrategyKind {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value.trim().to_ascii_lowercase().as_str() {
            "hamilton" => Ok(Self::Hamilton),
            "cell-tree" | "cell_tree" | "celltree" => Ok(Self::CellTree),
            _ => Err(format!(
                "unknown strategy '{value}' (expected 'hamilton' or 'cell-tree')"
            )),
        }
    }

    pub fn build(self, start: Uvec2, n_parts: usize, size: Uvec2) -> SnakeSolver {
        match self {
            Self::Hamilton => SnakeSolver::Hamilton(SnakeHamilton::new(start, n_parts, size)),
            Self::CellTree => SnakeSolver::CellTree(SnakeCellTree::new(start, n_parts, size)),
        }
    }
}
