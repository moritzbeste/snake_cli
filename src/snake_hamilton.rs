use std::collections::VecDeque;

use crate::hamilton::Hamilton;
use crate::strategy::SnakeStrategy;
use crate::utility::{BodySegment, Direction, Uvec2};

pub struct SnakeHamilton {
    size: Uvec2,
    body: VecDeque<BodySegment>,
    hamilton: Hamilton,
}

impl SnakeHamilton {
    pub fn new(start: Uvec2, n_parts: usize, size: Uvec2) -> Self {
        // ============================================ Build Hamilton =============================================
        let mut hamilton = Hamilton::new(size);
        hamilton.build();
        // =========================================================================================================

        // ============================================= Build Snake ===============================================
        let mut body = VecDeque::with_capacity(n_parts);

        let start_index = hamilton.get_member(start);
        let facing = Direction::ALL
            .into_iter()
            .find(|&d| {
                start
                    .add_delta(d, &size)
                    .is_some_and(|v| hamilton.is_next(start_index, hamilton.get_member(v)))
            })
            .expect("hamiltonian cycle must have a next cell from start");

        for _ in 0..n_parts {
            body.push_back(BodySegment::new(start, Direction::opposite(facing), facing));
        }
        // =========================================================================================================

        Self { size, body, hamilton }
    }

    pub fn step(&mut self, food_coordinates: Uvec2) -> (Option<Uvec2>, Uvec2) {
        let head = self.peek_head();
        let (head_pos, head_to) = (head.coordinates, head.to);
        let new_pos = head_pos
            .add_delta(head_to, &self.size)
            .expect("snake attempted to move outside the board");
        let path = self.find_path(new_pos, head_to, self.hamilton.get_member(food_coordinates));

        self.update_snake(new_pos == food_coordinates, new_pos, path)
    }

    fn update_snake(&mut self, ate: bool, new_pos: Uvec2, path: Direction) -> (Option<Uvec2>, Uvec2) {
        let head_to = self.peek_head().to;
        if ate {
            // if the snake ate, a new segment is added
            let new_head = BodySegment::new(new_pos, Direction::opposite(head_to), path);
            self.body.push_front(new_head);

            (None, new_pos)
        } else {
            // if the snake did not eat, the tail is moved to the front and is the new head
            let mut segment = self.body.pop_back().unwrap();
            let clear_pos = segment.coordinates;
            segment.coordinates = new_pos;
            segment.from = Direction::opposite(head_to);
            segment.to = path;
            self.body.push_front(segment);

            (Some(clear_pos), new_pos)
        }
    }

    fn find_path(&self, head_pos: Uvec2, head_to: Direction, food_index: usize) -> Direction {
        let head_index = self.hamilton.get_member(head_pos);
        let tail_index = self.hamilton.get_member(self.peek_tail().coordinates);
        let reverse = Direction::opposite(head_to);

        let mut best: Option<(Direction, usize)> = None;
        let mut next_cont: Option<Direction> = None;

        for d in Direction::ALL {
            if d == reverse {
                continue;
            }

            let Some(next_pos) = head_pos.add_delta(d, &self.size) else {
                continue;
            };
            let check_index = self.hamilton.get_member(next_pos);

            if self.hamilton.is_next(head_index, check_index) {
                next_cont = Some(d);
            }

            if !self.hamilton.is_between(head_index, tail_index, check_index) {
                let dist_food = self.hamilton.cycle_distance(check_index, food_index);
                if best.is_none_or(|(_, best_dist)| dist_food < best_dist) {
                    best = Some((d, dist_food));
                }
            }
        }

        best.map(|(dir, _)| dir)
            .or(next_cont)
            .expect("hamiltonian cycle must provide a valid next step")
    }

    pub fn peek_head(&self) -> &BodySegment {
        self.body.front().unwrap()
    }

    pub fn get_length(&self) -> usize {
        self.body.len()
    }

    fn peek_tail(&self) -> &BodySegment {
        self.body.back().unwrap()
    }
}

impl SnakeStrategy for SnakeHamilton {
    fn step(&mut self, food_coordinates: Uvec2) -> (Option<Uvec2>, Uvec2) {
        SnakeHamilton::step(self, food_coordinates)
    }

    fn peek_head(&self) -> &BodySegment {
        SnakeHamilton::peek_head(self)
    }

    fn body(&self) -> &VecDeque<BodySegment> {
        &self.body
    }

    fn get_length(&self) -> usize {
        SnakeHamilton::get_length(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn snake_completes_small_boards_without_colliding() {
        for (w, h) in [(4, 4), (6, 6), (8, 6)] {
            let size = Uvec2 { x: w, y: h };
            let total = w * h;
            let n_parts = 3;
            let start = Uvec2 { x: 1, y: h / 2 };

            let mut empty: HashSet<Uvec2> = (0..w)
                .flat_map(|x| (0..h).map(move |y| Uvec2 { x, y }))
                .collect();
            empty.remove(&start);

            let mut snake = SnakeHamilton::new(start, n_parts, size);
            let mut food = *empty.iter().next().unwrap();

            let mut steps = 0usize;
            let max_steps = total * total * 2;
            while snake.get_length() < total {
                steps += 1;
                assert!(steps <= max_steps, "snake exceeded step budget on {w}x{h}");

                let (clear_option, new_pos) = snake.step(food);
                if let Some(pos) = clear_option && steps >= n_parts {
                    empty.insert(pos);
                }

                if snake.get_length() == total {
                    break;
                }

                assert!(
                    empty.remove(&new_pos),
                    "snake collided at {new_pos:?} on step {steps} ({w}x{h})"
                );

                if new_pos == food {
                    food = *empty.iter().next().unwrap();
                }
            }
        }
    }
}
