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

    pub fn build(self, start: Uvec2, n_parts: usize, size: Uvec2) -> Box<dyn SnakeStrategy> {
        match self {
            Self::Hamilton => Box::new(SnakeHamilton::new(start, n_parts, size)),
            Self::CellTree => Box::new(SnakeCellTree::new(start, n_parts, size)),
        }
    }
}
