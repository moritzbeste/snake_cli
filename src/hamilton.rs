use crate::utility::{Direction, Uvec2};
use rand::Rng;
use rand::seq::IteratorRandom;

pub struct Hamilton {
    size: Uvec2,
    len: usize,
    spanning_tree: SpanningTree,
    pub cycle: Vec<usize>,
}

impl Hamilton {
    pub fn new(size: Uvec2) -> Self {
        let spanning_tree_size = Uvec2 { x: size.x / 2, y: size.y / 2 };
        let mut spanning_tree = SpanningTree::new(spanning_tree_size);
        spanning_tree.build();
        let len = size.x * size.y;
        let cycle = vec![0; len];
        Self { size, len, spanning_tree, cycle }
    }

    pub fn build(&mut self) {
        let turn_priority: [fn(Direction) -> Direction; 3] = [
            Direction::right_of,
            Direction::identity,
            Direction::left_of,
        ];
        let mut current_coordinates = Uvec2 { x: 0, y: 0 };
        let mut current_facing = Direction::Up;
        for current_member in 1..self.len {
            // attempt to turn right, then straight, then left to hug the SpanningTree wall
            for turn_fn in turn_priority {
                let turn = turn_fn(current_facing);
                if self.check_direction(turn, &current_coordinates) {
                    current_facing = turn;
                    break;
                }
            }
            current_coordinates = current_coordinates
                .add_delta(current_facing, &self.size)
                .expect("Invalid step executed while building Hamiltonian cycle");
            self.set_member(current_coordinates, current_member);
        }
    }

    fn check_direction(&self, turn: Direction, current_coordinates: &Uvec2) -> bool {
        let Some(to_coordinates) = current_coordinates.add_delta(turn, &self.size) else {
            return false;
        };

        let Some(to_node) = self.edge_to_check(current_coordinates, &to_coordinates) else {
            return true;
        };
        let current_node = self.spanning_tree.get(Uvec2 {
            x: current_coordinates.x / 2,
            y: current_coordinates.y / 2,
        });
        !current_node.has_edge(&to_node)
    }

    fn edge_to_check(&self, from: &Uvec2, to: &Uvec2) -> Option<Uvec2> {
        let from_tile = Uvec2 { x: from.x / 2, y: from.y / 2 };
        let to_tile = Uvec2 { x: to.x / 2, y: to.y / 2 };

        if from_tile == to_tile {
            let from_pos = Uvec2 { x: from.x % 2, y: from.y % 2 };
            let to_pos = Uvec2 { x: to.x % 2, y: to.y % 2 };

            let dx = to_pos.x as isize - from_pos.x as isize;
            let dy = to_pos.y as isize - from_pos.y as isize;

            let dir = match (dx, dy) {
                (0, _) if from_pos.x == 0 => Direction::Left,
                (0, _) if from_pos.x == 1 => Direction::Right,
                (_, 0) if from_pos.y == 0 => Direction::Up,
                (_, 0) if from_pos.y == 1 => Direction::Down,
                _ => panic!("Invalid step tested"),
            };

            return from_tile.add_delta(dir, &self.spanning_tree.size);
        }
        None
    }

    #[allow(dead_code)]
    pub fn print(&self) {
        for i in 0..self.cycle.len() {
            let coordinates = Uvec2 { x: i % self.size.x, y: i / self.size.x };
            let mut v = Vec::with_capacity(4);
            for d in Direction::ALL {
                let b = match coordinates.add_delta(d, &self.size) {
                    None => false,
                    Some(pos) => self.is_prev_or_next(pos, i),
                };
                v.push(b);
            }
            let c = match v.as_slice() {
                [false, false, true, true] => '│',
                [false, true, false, true] => '┐',
                [false, true, true, false] => '┘',
                [true, false, false, true] => '┌',
                [true, false, true, false] => '└',
                [true, true, false, false] => '─',
                _ => ' ',
            };
            print!("{c}");
            if i % self.size.x == self.size.x - 1 {
                println!();
            }
        }
    }

    #[allow(dead_code)]
    fn is_prev_or_next(&self, current: Uvec2, target: usize) -> bool {
        let current_member = self.get_member(current);
        let target_member = self.cycle[target];
        self.is_next(target_member, current_member) || self.is_next(current_member, target_member)
    }

    pub fn is_next(&self, current: usize, is_next: usize) -> bool {
        is_next == (current + 1) % self.len
    }

    pub fn cycle_distance(&self, from: usize, to: usize) -> usize {
        if to >= from {
            to - from
        } else {
            self.len - from + to
        }
    }

    pub fn is_between(&self, bound1: usize, bound2: usize, index: usize) -> bool {
        if bound1 > bound2 {
            index >= bound2 && index <= bound1
        } else {
            index >= bound2 || index <= bound1
        }
    }

    pub fn get_member(&self, pos: Uvec2) -> usize {
        self.cycle[pos.y * self.size.x + pos.x]
    }

    fn set_member(&mut self, pos: Uvec2, member: usize) {
        self.cycle[pos.y * self.size.x + pos.x] = member;
    }
}

struct SpanningTree {
    size: Uvec2,
    nodes: Vec<Option<CellNode>>,
}

impl SpanningTree {
    fn new(size: Uvec2) -> Self {
        let nodes = vec![None; size.x * size.y];
        Self { size, nodes }
    }

    fn index(&self, coordinates: Uvec2) -> usize {
        coordinates.y * self.size.x + coordinates.x
    }

    fn set(&mut self, coordinates: Uvec2, node: CellNode) {
        let idx = self.index(coordinates);
        self.nodes[idx] = Some(node);
    }

    pub fn get(&self, coordinates: Uvec2) -> &CellNode {
        self.nodes[self.index(coordinates)]
            .as_ref()
            .expect("accessed spanning tree node before initialization")
    }

    pub fn build(&mut self) {
        let mut rng = rand::thread_rng();
        let start = Uvec2 {
            x: rng.gen_range(0..self.size.x),
            y: rng.gen_range(0..self.size.y),
        };

        let mut in_frontier = vec![false; self.size.x * self.size.y];
        let mut frontier = Vec::new();

        self.set(start, CellNode::new(start));
        in_frontier[self.index(start)] = true;
        for neighbor in Self::grid_neighbors(start, self.size) {
            in_frontier[self.index(neighbor)] = true;
            frontier.push(neighbor);
        }

        while !frontier.is_empty() {
            let pick = rng.gen_range(0..frontier.len());
            let to_coord = frontier.swap_remove(pick);

            let from_coord = Self::grid_neighbors(to_coord, self.size)
                .filter(|&n| self.nodes[self.index(n)].is_some())
                .choose(&mut rng)
                .expect("frontier cell must have at least one neighbor in tree");

            let from_idx = self.index(from_coord);
            self.nodes[from_idx].as_mut().unwrap().add_edge(to_coord);

            let mut to_node = CellNode::new(to_coord);
            to_node.add_edge(from_coord);
            self.set(to_coord, to_node);

            for neighbor in Self::grid_neighbors(to_coord, self.size) {
                let n_idx = self.index(neighbor);
                if !in_frontier[n_idx] {
                    in_frontier[n_idx] = true;
                    frontier.push(neighbor);
                }
            }
        }
    }

    fn grid_neighbors(pos: Uvec2, size: Uvec2) -> impl Iterator<Item = Uvec2> {
        Direction::ALL
            .into_iter()
            .filter_map(move |d| pos.add_delta(d, &size))
    }

    #[allow(dead_code)]
    pub fn print(&self) {
        for (count, op) in self.nodes.iter().enumerate() {
            let c = match op {
                None => ' ',
                Some(node) => {
                    let mut v = Vec::with_capacity(4);
                    for d in Direction::ALL {
                        let b = match node.coordinates.add_delta(d, &self.size) {
                            None => false,
                            Some(pos) => node.has_edge(&pos),
                        };
                        v.push(b);
                    }

                    match v.as_slice() {
                        [false, false, false, false] => ' ',
                        [false, false, false, true] => '╷',
                        [false, false, true, false] => '╵',
                        [false, false, true, true] => '│',
                        [false, true, false, false] => '╴',
                        [false, true, false, true] => '┐',
                        [false, true, true, false] => '┘',
                        [false, true, true, true] => '┤',
                        [true, false, false, false] => '╶',
                        [true, false, false, true] => '┌',
                        [true, false, true, false] => '└',
                        [true, false, true, true] => '├',
                        [true, true, false, false] => '─',
                        [true, true, false, true] => '┬',
                        [true, true, true, false] => '┴',
                        [true, true, true, true] => '┼',
                        _ => unreachable!(),
                    }
                }
            };
            print!("{c}");
            if count % self.size.x == self.size.x - 1 {
                println!();
            }
        }
    }
}

#[derive(Clone)]
struct CellNode {
    coordinates: Uvec2,
    edges: Vec<Uvec2>,
}

impl CellNode {
    fn new(coordinates: Uvec2) -> Self {
        Self { coordinates, edges: Vec::with_capacity(4) }
    }

    fn add_edge(&mut self, to: Uvec2) {
        self.edges.push(to);
    }

    fn has_edge(&self, to: &Uvec2) -> bool {
        self.edges.iter().any(|edge| edge == to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_valid_cycle(width: usize, height: usize) {
        let size = Uvec2 { x: width, y: height };
        let mut hamilton = Hamilton::new(size);
        hamilton.build();

        let total = width * height;
        let mut positions = vec![None; total];
        for y in 0..height {
            for x in 0..width {
                let pos = Uvec2 { x, y };
                let member = hamilton.get_member(pos);
                assert!(member < total, "member index out of bounds");
                assert!(positions[member].is_none(), "duplicate member index {member}");
                positions[member] = Some(pos);
            }
        }

        for i in 0..total {
            let a = positions[i].unwrap();
            let b = positions[(i + 1) % total].unwrap();
            let manhattan = a.x.abs_diff(b.x) + a.y.abs_diff(b.y);
            assert_eq!(manhattan, 1, "non-adjacent step from {a:?} to {b:?}");
        }
    }

    #[test]
    fn builds_valid_hamiltonian_cycles() {
        assert_valid_cycle(2, 2);
        assert_valid_cycle(6, 4);
        assert_valid_cycle(40, 20);
    }

    #[test]
    fn cycle_distance_wraps_without_off_by_one() {
        let mut hamilton = Hamilton::new(Uvec2 { x: 4, y: 4 });
        hamilton.build();
        assert_eq!(hamilton.cycle_distance(5, 5), 0);
        assert_eq!(hamilton.cycle_distance(5, 8), 3);
        assert_eq!(hamilton.cycle_distance(15, 0), 1);
        assert_eq!(hamilton.cycle_distance(14, 2), 4);
    }
}
