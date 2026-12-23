use std::cmp::Ordering;
use std::collections::{BinaryHeap, VecDeque};

use crate::strategy::SnakeStrategy;
use crate::utility::{BodySegment, Direction, Uvec2};

/// Dynamic Cell Tree Snake solver.
///
/// Partitions an even-by-even board into `2×2` macro-cells and enforces
/// "right-hand driving" inside each macro-cell. Any spanning tree over the
/// `(W/2) × (H/2)` macro-grid induces a full-board Hamiltonian cycle.
///
/// Safety (100% completion) and liveness (zero stalling) are guaranteed by two
/// invariants:
/// 1. When not executing a fully simulated & verified path directly to food,
///    the solver always holds a valid spanning tree `active_tree` consistent
///    with every edge of the snake's current body.
/// 2. Every non-eating step strictly decreases a bounded integer potential:
///    either remaining steps in the verified plan, or `cycle_distance(head, food)`
///    along `active_tree` (which is always `< W * H`).
pub struct SnakeCellTree {
    size: Uvec2,
    mw: usize,
    mh: usize,
    n_h: usize,
    n_edges: usize,
    body: VecDeque<BodySegment>,
    active_tree: Vec<bool>,
    plan: VecDeque<Direction>,
    plan_target: Option<Uvec2>,
    plan_post_tree: Option<Vec<bool>>,
}

#[derive(Copy, Clone, Eq, PartialEq)]
struct AStarNode {
    f: usize,
    g: usize,
    tile: usize,
}

impl Ord for AStarNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f
            .cmp(&self.f)
            .then_with(|| other.g.cmp(&self.g))
            .then_with(|| other.tile.cmp(&self.tile))
    }
}

impl PartialOrd for AStarNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

struct UnionFind {
    parent: Vec<usize>,
    rank: Vec<u8>,
    components: usize,
}

impl UnionFind {
    fn new(n: usize) -> Self {
        Self { parent: (0..n).collect(), rank: vec![0; n], components: n }
    }

    fn find(&mut self, mut x: usize) -> usize {
        while self.parent[x] != x {
            let p = self.parent[x];
            self.parent[x] = self.parent[p];
            x = p;
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) -> bool {
        let ra = self.find(a);
        let rb = self.find(b);
        if ra == rb {
            return false;
        }
        match self.rank[ra].cmp(&self.rank[rb]) {
            Ordering::Less => self.parent[ra] = rb,
            Ordering::Greater => self.parent[rb] = ra,
            Ordering::Equal => {
                self.parent[rb] = ra;
                self.rank[ra] += 1;
            }
        }
        self.components -= 1;
        true
    }
}

impl SnakeCellTree {
    pub fn new(start: Uvec2, n_parts: usize, size: Uvec2) -> Self {
        assert!(
            size.x >= 2 && size.y >= 2 && size.x % 2 == 0 && size.y % 2 == 0,
            "CellTree requires even board dimensions >= 2x2, got {}x{}",
            size.x,
            size.y
        );

        let mw = size.x / 2;
        let mh = size.y / 2;
        let n_h = (mw - 1) * mh;
        let n_v = mw * (mh - 1);
        let n_edges = n_h + n_v;

        let mut solver = Self {
            size,
            mw,
            mh,
            n_h,
            n_edges,
            body: VecDeque::with_capacity(n_parts),
            active_tree: vec![false; n_edges],
            plan: VecDeque::new(),
            plan_target: None,
            plan_post_tree: None,
        };

        // Build an initial valid spanning tree on the macro-grid.
        solver.active_tree = solver.build_initial_tree();
        let facing = solver.dir_from(solver.active_tree.as_slice(), start);

        for _ in 0..n_parts {
            solver
                .body
                .push_back(BodySegment::new(start, Direction::opposite(facing), facing));
        }

        solver
    }

    pub fn step(&mut self, food_coordinates: Uvec2) -> (Option<Uvec2>, Uvec2) {
        let head = self.peek_head();
        let (head_pos, head_to) = (head.coordinates, head.to);
        let new_pos = head_pos
            .add_delta(head_to, &self.size)
            .expect("snake attempted to move outside the board");
        let ate = new_pos == food_coordinates;

        // Advance the body onto `new_pos` first so planning sees the exact state.
        let clear_pos = if ate {
            self.body.push_front(BodySegment::new(
                new_pos,
                Direction::opposite(head_to),
                head_to,
            ));
            None
        } else {
            let mut segment = self.body.pop_back().unwrap();
            let cleared = segment.coordinates;
            segment.coordinates = new_pos;
            segment.from = Direction::opposite(head_to);
            segment.to = head_to;
            self.body.push_front(segment);
            Some(cleared)
        };

        let total_cells = self.size.x * self.size.y;
        if self.body.len() == total_cells {
            return (clear_pos, new_pos);
        }

        let next_dir = if ate {
            // If we just finished a verified plan, promote its verified post-eat tree.
            if let Some(post_tree) = self.plan_post_tree.take() {
                self.active_tree = post_tree;
            }
            self.plan.clear();
            self.plan_target = None;
            // Next food is not known yet; follow our verified active spanning tree.
            self.dir_from(self.active_tree.as_slice(), new_pos)
        } else {
            self.choose_next_direction(new_pos, food_coordinates)
        };

        self.body.front_mut().unwrap().to = next_dir;
        (clear_pos, new_pos)
    }

    pub fn peek_head(&self) -> &BodySegment {
        self.body.front().unwrap()
    }

    pub fn get_length(&self) -> usize {
        self.body.len()
    }

    // -------------------------------------------------------------------------
    // Core decision logic
    // -------------------------------------------------------------------------

    fn choose_next_direction(&mut self, head: Uvec2, food: Uvec2) -> Direction {
        // 1. If we already have a verified plan targeting this exact food, pop its next step.
        if self.plan_target == Some(food) {
            if let Some(dir) = self.plan.pop_front() {
                return dir;
            }
            self.plan_target = None;
            self.plan_post_tree = None;
        } else {
            self.plan.clear();
            self.plan_target = None;
            self.plan_post_tree = None;
        }

        // Compute the guaranteed upper-bound distance along our active spanning tree.
        let current_tree_dist = self.cycle_distance(self.active_tree.as_slice(), head, food);

        // 2. Try to find a verified multi-step right-hand-driving plan straight to `food`
        //    that finishes in <= current_tree_dist steps (so remaining steps strictly drop).
        if let Some((mut plan, post_tree)) = self.find_verified_plan(head, food, current_tree_dist)
            && let Some(first_dir) = plan.pop_front()
        {
            self.plan = plan;
            self.plan_target = Some(food);
            self.plan_post_tree = Some(post_tree);
            return first_dir;
        }

        // 3. Fallback: dynamic spanning-tree re-optimization with strict monotonicity.
        //    Keeping `active_tree` always achieves `current_tree_dist - 1`.
        let fallback_dir = self.dir_from(self.active_tree.as_slice(), head);
        let mut best_dir = fallback_dir;
        let mut best_tree: Option<Vec<bool>> = None;
        let mut best_dist = current_tree_dist - 1;

        for dir in [Self::stay_dir(head), Self::cross_dir(head)] {
            let Some(next_pos) = head.add_delta(dir, &self.size) else {
                continue;
            };
            let will_eat = next_pos == food;

            if let Some((edge_in, edge_out, post_tail)) =
                self.simulate_single_step_constraints(next_pos, will_eat)
                && let Some(candidate_tree) = self.build_food_directed_tree(
                    edge_in.as_slice(),
                    edge_out.as_slice(),
                    next_pos,
                    food,
                    post_tail,
                )
            {
                let dist = if will_eat {
                    0
                } else {
                    self.cycle_distance(candidate_tree.as_slice(), next_pos, food)
                };
                if dist < best_dist {
                    best_dist = dist;
                    best_dir = dir;
                    best_tree = Some(candidate_tree);
                }
            }
        }

        if let Some(new_tree) = best_tree {
            self.active_tree = new_tree;
        }

        best_dir
    }

    // -------------------------------------------------------------------------
    // Multi-step verified A* search
    // -------------------------------------------------------------------------

    fn find_verified_plan(
        &self,
        head: Uvec2,
        food: Uvec2,
        max_len: usize,
    ) -> Option<(VecDeque<Direction>, Vec<bool>)> {
        let total = self.size.x * self.size.y;
        let body_len = self.body.len();

        // Precompute tile vacate times and macro-edge release times from the current body.
        // `body.back()` is tail (index 0), `body.front()` is head (index body_len - 1).
        let mut vacate_time = vec![0usize; total];
        let mut edge_in_until = vec![0usize; self.n_edges];
        let mut edge_out_until = vec![0usize; self.n_edges];

        for (i, seg) in self.body.iter().rev().enumerate() {
            vacate_time[self.tidx(seg.coordinates)] = i + 1;
        }

        let mut prev_pos: Option<Uvec2> = None;
        for (i, seg) in self.body.iter().rev().enumerate() {
            if let Some(a) = prev_pos
                && a != seg.coordinates
                && let Some(e) = self.macro_edge_of_tile(a)
            {
                let drop_step = i; // segment `i - 1` pops at step `i`
                if a.add_delta(Self::cross_dir(a), &self.size) == Some(seg.coordinates) {
                    edge_in_until[e] = edge_in_until[e].max(drop_step);
                } else {
                    edge_out_until[e] = edge_out_until[e].max(drop_step);
                }
            }
            prev_pos = Some(seg.coordinates);
        }

        // Compute connected components of long-lived `edge_in` edges for cycle-aware search.
        let est_dist = Self::manhattan(head, food);
        let long_lived_comps =
            self.macro_components_from_edge_times(edge_in_until.as_slice(), est_dist);

        // Try 3 lightweight A* variants:
        // 0: Pure shortest right-hand-driving path
        // 1: Avoid macro-edges that close a cycle with long-lived body `edge_in`
        // 2: Penalize bisecting empty macro-cells (prefer hugging walls / existing body)
        for variant in 0..3 {
            if let Some(path) = self.run_astar(
                head,
                food,
                max_len,
                variant,
                vacate_time.as_slice(),
                edge_in_until.as_slice(),
                edge_out_until.as_slice(),
                long_lived_comps.as_slice(),
                body_len,
            ) && let Some(post_tree) = self.simulate_and_verify(&path, food)
            {
                return Some((path, post_tree));
            }
        }

        None
    }

    #[allow(clippy::too_many_arguments)]
    fn run_astar(
        &self,
        head: Uvec2,
        food: Uvec2,
        max_len: usize,
        variant: u8,
        vacate_time: &[usize],
        edge_in_until: &[usize],
        edge_out_until: &[usize],
        long_lived_comps: &[usize],
        _body_len: usize,
    ) -> Option<VecDeque<Direction>> {
        let total = self.size.x * self.size.y;
        let start_idx = self.tidx(head);
        let goal_idx = self.tidx(food);

        let mut best_cost = vec![usize::MAX; total];
        let mut best_steps = vec![usize::MAX; total];
        let mut parent_tile = vec![usize::MAX; total];
        let mut parent_dir = vec![Direction::Right; total];

        let mut heap = BinaryHeap::new();
        best_cost[start_idx] = 0;
        best_steps[start_idx] = 0;
        heap.push(AStarNode { f: Self::manhattan(head, food), g: 0, tile: start_idx });

        while let Some(node) = heap.pop() {
            if node.g > best_cost[node.tile] {
                continue;
            }
            if node.tile == goal_idx {
                let mut path = VecDeque::new();
                let mut cur = goal_idx;
                while cur != start_idx {
                    path.push_front(parent_dir[cur]);
                    cur = parent_tile[cur];
                }
                return Some(path);
            }

            let cur_steps = best_steps[node.tile];
            let u = self.pos_of(node.tile);
            let edge_opt = self.macro_edge_of_tile(u);

            for (is_cross, dir) in [(false, Self::stay_dir(u)), (true, Self::cross_dir(u))] {
                let Some(v) = u.add_delta(dir, &self.size) else {
                    continue;
                };
                let next_steps = cur_steps + 1;
                let h = Self::manhattan(v, food);
                if next_steps + h > max_len {
                    continue;
                }

                let v_idx = self.tidx(v);
                if vacate_time[v_idx] > next_steps {
                    continue;
                }

                let mut step_cost = 1usize;

                if let Some(e) = edge_opt {
                    if is_cross {
                        if edge_out_until[e] > next_steps {
                            continue;
                        }
                        if variant >= 1 && edge_in_until[e] <= next_steps {
                            let (c1, c2) = self.edge_endpoints(e);
                            if long_lived_comps[c1] == long_lived_comps[c2] {
                                if variant == 1 {
                                    continue;
                                }
                                step_cost += 6;
                            }
                        }
                    } else {
                        if edge_in_until[e] > next_steps {
                            continue;
                        }
                        if variant == 2 {
                            // Slightly penalize blocking free macro-edges between open cells
                            // to discourage bisecting the board.
                            let (c1, c2) = self.edge_endpoints(e);
                            if edge_out_until[e] == 0
                                && self.macro_cell_is_empty(c1, vacate_time, next_steps)
                                && self.macro_cell_is_empty(c2, vacate_time, next_steps)
                            {
                                step_cost += 2;
                            }
                        }
                    }
                }

                let ng = node.g + step_cost;
                if ng < best_cost[v_idx] {
                    best_cost[v_idx] = ng;
                    best_steps[v_idx] = next_steps;
                    parent_tile[v_idx] = node.tile;
                    parent_dir[v_idx] = dir;
                    heap.push(AStarNode { f: ng + h, g: ng, tile: v_idx });
                }
            }
        }

        None
    }

    /// Simulates the exact snake motion along `path` to `food` and verifies:
    /// 1. Zero collisions (accounting for uncoiling duplicates and growth on eating).
    /// 2. The post-eating snake body's macro-edge constraints extend to a valid spanning tree.
    fn simulate_and_verify(&self, path: &VecDeque<Direction>, food: Uvec2) -> Option<Vec<bool>> {
        if path.is_empty() {
            return None;
        }

        let total = self.size.x * self.size.y;
        let mut occupied = vec![0u16; total];
        let mut sim_body: VecDeque<Uvec2> = VecDeque::with_capacity(self.body.len() + 1);

        for seg in &self.body {
            sim_body.push_back(seg.coordinates);
            occupied[self.tidx(seg.coordinates)] += 1;
        }

        for (step_idx, &dir) in path.iter().enumerate() {
            let cur_head = *sim_body.front().unwrap();
            let next = cur_head.add_delta(dir, &self.size)?;
            let is_last = step_idx + 1 == path.len();

            if (next == food) != is_last {
                return None;
            }

            if !is_last {
                let tail = sim_body.pop_back().unwrap();
                occupied[self.tidx(tail)] -= 1;
            }

            let next_idx = self.tidx(next);
            if occupied[next_idx] != 0 {
                return None;
            }

            sim_body.push_front(next);
            occupied[next_idx] += 1;
        }

        let (edge_in, edge_out) = self.extract_constraints_from_coords(&sim_body)?;
        self.build_any_spanning_tree(edge_in.as_slice(), edge_out.as_slice())
    }

    fn simulate_single_step_constraints(
        &self,
        next_pos: Uvec2,
        will_eat: bool,
    ) -> Option<(Vec<bool>, Vec<bool>, Uvec2)> {
        let total = self.size.x * self.size.y;
        let mut occupied = vec![0u16; total];
        let mut sim_body: VecDeque<Uvec2> = VecDeque::with_capacity(self.body.len() + 1);

        for seg in &self.body {
            sim_body.push_back(seg.coordinates);
            occupied[self.tidx(seg.coordinates)] += 1;
        }

        if !will_eat {
            let tail = sim_body.pop_back().unwrap();
            occupied[self.tidx(tail)] -= 1;
        }

        if occupied[self.tidx(next_pos)] != 0 {
            return None;
        }
        sim_body.push_front(next_pos);

        let post_tail = *sim_body.back().unwrap();
        let (edge_in, edge_out) = self.extract_constraints_from_coords(&sim_body)?;
        Some((edge_in, edge_out, post_tail))
    }

    /// Extracts `(edge_in, edge_out)` for a body ordered head-at-front, tail-at-back.
    /// Returns `None` if any macro-edge is both required and forbidden.
    fn extract_constraints_from_coords(
        &self,
        body: &VecDeque<Uvec2>,
    ) -> Option<(Vec<bool>, Vec<bool>)> {
        let mut edge_in = vec![false; self.n_edges];
        let mut edge_out = vec![false; self.n_edges];

        let mut prev: Option<Uvec2> = None;
        for &pos in body.iter().rev() {
            if let Some(a) = prev
                && a != pos
                && let Some(e) = self.macro_edge_of_tile(a)
            {
                if a.add_delta(Self::cross_dir(a), &self.size) == Some(pos) {
                    if edge_out[e] {
                        return None;
                    }
                    edge_in[e] = true;
                } else {
                    if edge_in[e] {
                        return None;
                    }
                    edge_out[e] = true;
                }
            }
            prev = Some(pos);
        }

        Some((edge_in, edge_out))
    }

    // -------------------------------------------------------------------------
    // Spanning tree construction & food-directed completion
    // -------------------------------------------------------------------------

    fn build_initial_tree(&self) -> Vec<bool> {
        let n_cells = self.mw * self.mh;
        let mut uf = UnionFind::new(n_cells);
        let mut tree = vec![false; self.n_edges];

        // Simple comb spanning tree: connect rows horizontally, then connect column 0 vertically.
        for e in 0..self.n_edges {
            let (u, v) = self.edge_endpoints(e);
            if uf.union(u, v) {
                tree[e] = true;
            }
        }
        tree
    }

    fn build_any_spanning_tree(&self, edge_in: &[bool], edge_out: &[bool]) -> Option<Vec<bool>> {
        let n_cells = self.mw * self.mh;
        let mut uf = UnionFind::new(n_cells);
        let mut tree = vec![false; self.n_edges];

        for e in 0..self.n_edges {
            if edge_in[e] {
                if edge_out[e] {
                    return None;
                }
                let (u, v) = self.edge_endpoints(e);
                if !uf.union(u, v) {
                    return None; // `edge_in` has a cycle
                }
                tree[e] = true;
            }
        }

        for e in 0..self.n_edges {
            if !edge_out[e] && !tree[e] {
                let (u, v) = self.edge_endpoints(e);
                if uf.union(u, v) {
                    tree[e] = true;
                }
            }
        }

        (uf.components == 1).then_some(tree)
    }

    /// Extends `(edge_in, edge_out)` into a valid spanning tree trying multiple
    /// completion heuristics and picking the one minimizing `cycle_distance(head, food)`.
    fn build_food_directed_tree(
        &self,
        edge_in: &[bool],
        edge_out: &[bool],
        head: Uvec2,
        food: Uvec2,
        tail: Uvec2,
    ) -> Option<Vec<bool>> {
        // First validate that `(edge_in, edge_out)` is extendable at all.
        let base_tree = self.build_any_spanning_tree(edge_in, edge_out)?;
        if head == food {
            return Some(base_tree);
        }

        let head_cell = self.cidx_of(head);
        let food_cell = self.cidx_of(food);
        let tail_cell = self.cidx_of(tail);

        let mut best_tree = base_tree;
        let mut best_dist = self.cycle_distance(best_tree.as_slice(), head, food);

        // Candidate 1: Shortest macro-path head->food, then attach remaining cells from tail.
        // Candidate 2: Shortest macro-path head->food, then attach remaining cells from food.
        // Candidate 3: Pure BFS attachment from tail (keeps head-side branches lean).
        let path_edges = self.shortest_macro_path(edge_in, edge_out, head_cell, food_cell);

        for (use_path, primary_seed, secondary_seed) in [
            (true, tail_cell, food_cell),
            (true, food_cell, tail_cell),
            (false, tail_cell, food_cell),
        ] {
            let preferred: &[usize] = if use_path { path_edges.as_slice() } else { [].as_slice() };
            if let Some(tree) = self.complete_tree_seeded(
                edge_in,
                edge_out,
                preferred,
                primary_seed,
                secondary_seed,
            ) {
                let dist = self.cycle_distance(tree.as_slice(), head, food);
                if dist < best_dist {
                    best_dist = dist;
                    best_tree = tree;
                }
            }
        }

        Some(best_tree)
    }

    fn shortest_macro_path(
        &self,
        edge_in: &[bool],
        edge_out: &[bool],
        start_cell: usize,
        goal_cell: usize,
    ) -> Vec<usize> {
        let n_cells = self.mw * self.mh;
        let mut dist = vec![usize::MAX; n_cells];
        let mut prev_cell = vec![usize::MAX; n_cells];
        let mut prev_edge = vec![usize::MAX; n_cells];
        let mut deque = VecDeque::new();

        dist[start_cell] = 0;
        deque.push_front(start_cell);

        while let Some(u) = deque.pop_front() {
            if u == goal_cell {
                break;
            }
            let d = dist[u];
            for (v, e) in self.macro_neighbors(u) {
                if edge_out[e] {
                    continue;
                }
                let w = usize::from(!edge_in[e]);
                if d + w < dist[v] {
                    dist[v] = d + w;
                    prev_cell[v] = u;
                    prev_edge[v] = e;
                    if w == 0 {
                        deque.push_front(v);
                    } else {
                        deque.push_back(v);
                    }
                }
            }
        }

        let mut edges = Vec::new();
        if dist[goal_cell] == usize::MAX {
            return edges;
        }
        let mut cur = goal_cell;
        while cur != start_cell {
            edges.push(prev_edge[cur]);
            cur = prev_cell[cur];
        }
        edges.reverse();
        edges
    }

    fn complete_tree_seeded(
        &self,
        edge_in: &[bool],
        edge_out: &[bool],
        preferred_edges: &[usize],
        primary_seed: usize,
        secondary_seed: usize,
    ) -> Option<Vec<bool>> {
        let n_cells = self.mw * self.mh;
        let mut uf = UnionFind::new(n_cells);
        let mut tree = vec![false; self.n_edges];

        for e in 0..self.n_edges {
            if edge_in[e] {
                let (u, v) = self.edge_endpoints(e);
                if !uf.union(u, v) {
                    return None;
                }
                tree[e] = true;
            }
        }

        for &e in preferred_edges {
            if !edge_out[e] && !tree[e] {
                let (u, v) = self.edge_endpoints(e);
                if uf.union(u, v) {
                    tree[e] = true;
                }
            }
        }

        // BFS from `primary_seed`, then `secondary_seed`, then any remaining cells to attach
        // unlinked components away from the head->food corridor.
        let mut visited = vec![false; n_cells];
        let mut queue = VecDeque::with_capacity(n_cells);

        for seed in [primary_seed, secondary_seed] {
            if !visited[seed] {
                visited[seed] = true;
                queue.push_back(seed);
            }
        }

        while uf.components > 1 {
            if queue.is_empty() {
                let Some(next) = visited.iter().position(|&v| !v) else {
                    break;
                };
                visited[next] = true;
                queue.push_back(next);
            }

            while let Some(u) = queue.pop_front() {
                for (v, e) in self.macro_neighbors(u) {
                    if edge_out[e] {
                        continue;
                    }
                    if !tree[e] && uf.union(u, v) {
                        tree[e] = true;
                    }
                    if !visited[v] {
                        visited[v] = true;
                        queue.push_back(v);
                    }
                }
            }
        }

        (uf.components == 1).then_some(tree)
    }

    fn macro_components_from_edge_times(
        &self,
        edge_in_until: &[usize],
        min_alive_steps: usize,
    ) -> Vec<usize> {
        let n_cells = self.mw * self.mh;
        let mut uf = UnionFind::new(n_cells);
        for (e, &until) in edge_in_until.iter().enumerate() {
            if until > min_alive_steps {
                let (u, v) = self.edge_endpoints(e);
                uf.union(u, v);
            }
        }
        (0..n_cells).map(|c| uf.find(c)).collect()
    }

    fn macro_cell_is_empty(&self, cell: usize, vacate_time: &[usize], step: usize) -> bool {
        let cx = cell % self.mw;
        let cy = cell / self.mw;
        for dy in 0..2 {
            for dx in 0..2 {
                let idx = (cy * 2 + dy) * self.size.x + (cx * 2 + dx);
                if vacate_time[idx] > step {
                    return false;
                }
            }
        }
        true
    }

    // -------------------------------------------------------------------------
    // Geometry & right-hand-driving primitives
    // -------------------------------------------------------------------------

    /// Direction that stays inside the current `2×2` macro-cell (right-hand wall-following).
    #[inline]
    fn stay_dir(pos: Uvec2) -> Direction {
        match (pos.x & 1, pos.y & 1) {
            (0, 0) => Direction::Down,
            (0, 1) => Direction::Right,
            (1, 1) => Direction::Up,
            (1, 0) => Direction::Left,
            _ => unreachable!(),
        }
    }

    /// Direction that crosses into the adjacent `2×2` macro-cell.
    #[inline]
    fn cross_dir(pos: Uvec2) -> Direction {
        match (pos.x & 1, pos.y & 1) {
            (0, 0) => Direction::Left,
            (0, 1) => Direction::Down,
            (1, 1) => Direction::Right,
            (1, 0) => Direction::Up,
            _ => unreachable!(),
        }
    }

    #[inline]
    fn dir_from(&self, tree: &[bool], pos: Uvec2) -> Direction {
        if let Some(e) = self.macro_edge_of_tile(pos)
            && tree[e]
        {
            Self::cross_dir(pos)
        } else {
            Self::stay_dir(pos)
        }
    }

    fn cycle_distance(&self, tree: &[bool], from: Uvec2, to: Uvec2) -> usize {
        let total = self.size.x * self.size.y;
        let mut cur = from;
        for dist in 0..total {
            if cur == to {
                return dist;
            }
            let dir = self.dir_from(tree, cur);
            cur = cur
                .add_delta(dir, &self.size)
                .expect("spanning tree cycle must stay in bounds");
        }
        panic!("spanning tree did not form a single Hamiltonian cycle");
    }

    #[inline]
    fn macro_edge_of_tile(&self, pos: Uvec2) -> Option<usize> {
        let cx = pos.x / 2;
        let cy = pos.y / 2;
        match (pos.x & 1, pos.y & 1) {
            // TL -> Left: horizontal edge between (cx - 1, cy) and (cx, cy)
            (0, 0) => (cx > 0).then(|| cy * (self.mw - 1) + (cx - 1)),
            // BL -> Down: vertical edge between (cx, cy) and (cx, cy + 1)
            (0, 1) => (cy + 1 < self.mh).then(|| self.n_h + cy * self.mw + cx),
            // BR -> Right: horizontal edge between (cx, cy) and (cx + 1, cy)
            (1, 1) => (cx + 1 < self.mw).then(|| cy * (self.mw - 1) + cx),
            // TR -> Up: vertical edge between (cx, cy - 1) and (cx, cy)
            (1, 0) => (cy > 0).then(|| self.n_h + (cy - 1) * self.mw + cx),
            _ => unreachable!(),
        }
    }

    #[inline]
    fn edge_endpoints(&self, e: usize) -> (usize, usize) {
        if e < self.n_h {
            let cy = e / (self.mw - 1);
            let cx = e % (self.mw - 1);
            let u = cy * self.mw + cx;
            (u, u + 1)
        } else {
            let v_idx = e - self.n_h;
            let cy = v_idx / self.mw;
            let cx = v_idx % self.mw;
            let u = cy * self.mw + cx;
            (u, u + self.mw)
        }
    }

    fn macro_neighbors(&self, cell: usize) -> impl Iterator<Item = (usize, usize)> {
        let cx = cell % self.mw;
        let cy = cell / self.mw;
        let mut out = [(0usize, 0usize); 4];
        let mut len = 0;

        if cx > 0 {
            out[len] = (cell - 1, cy * (self.mw - 1) + (cx - 1));
            len += 1;
        }
        if cx + 1 < self.mw {
            out[len] = (cell + 1, cy * (self.mw - 1) + cx);
            len += 1;
        }
        if cy > 0 {
            out[len] = (cell - self.mw, self.n_h + (cy - 1) * self.mw + cx);
            len += 1;
        }
        if cy + 1 < self.mh {
            out[len] = (cell + self.mw, self.n_h + cy * self.mw + cx);
            len += 1;
        }

        out.into_iter().take(len)
    }

    #[inline]
    fn tidx(&self, pos: Uvec2) -> usize {
        pos.y * self.size.x + pos.x
    }

    #[inline]
    fn pos_of(&self, idx: usize) -> Uvec2 {
        Uvec2 { x: idx % self.size.x, y: idx / self.size.x }
    }

    #[inline]
    fn cidx_of(&self, pos: Uvec2) -> usize {
        (pos.y / 2) * self.mw + (pos.x / 2)
    }

    #[inline]
    fn manhattan(a: Uvec2, b: Uvec2) -> usize {
        a.x.abs_diff(b.x) + a.y.abs_diff(b.y)
    }
}

impl SnakeStrategy for SnakeCellTree {
    fn step(&mut self, food_coordinates: Uvec2) -> (Option<Uvec2>, Uvec2) {
        SnakeCellTree::step(self, food_coordinates)
    }

    fn peek_head(&self) -> &BodySegment {
        SnakeCellTree::peek_head(self)
    }

    fn body(&self) -> &VecDeque<BodySegment> {
        &self.body
    }

    fn get_length(&self) -> usize {
        SnakeCellTree::get_length(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snake_hamilton::SnakeHamilton;
    use rand::rngs::StdRng;
    use rand::{SeedableRng, seq::IteratorRandom};
    use std::collections::HashSet;

    fn simulate_game<S: SnakeStrategy>(
        mut strategy: S,
        w: usize,
        h: usize,
        seed: u64,
    ) -> (usize, usize) {
        let total = w * h;
        let n_parts = 3;
        let start = Uvec2 { x: 1, y: h / 2 };
        let mut rng = StdRng::seed_from_u64(seed);

        let mut empty: HashSet<Uvec2> = (0..w)
            .flat_map(|x| (0..h).map(move |y| Uvec2 { x, y }))
            .collect();
        empty.remove(&start);

        let mut food = *empty.iter().choose(&mut rng).unwrap();
        let mut total_steps = 0usize;
        let mut steps_since_food = 0usize;
        let mut max_steps_per_food = 0usize;

        while strategy.get_length() < total {
            total_steps += 1;
            steps_since_food += 1;
            assert!(
                steps_since_food <= total * 2,
                "stalled on {w}x{h} (seed {seed}): {steps_since_food} steps without eating at len {}",
                strategy.get_length()
            );

            let (clear_option, new_pos) = strategy.step(food);
            if let Some(pos) = clear_option
                && total_steps >= n_parts
            {
                empty.insert(pos);
            }

            if strategy.get_length() == total {
                max_steps_per_food = max_steps_per_food.max(steps_since_food);
                break;
            }

            assert!(
                empty.remove(&new_pos),
                "collision at {new_pos:?} on step {total_steps} ({w}x{h}, seed {seed})"
            );

            if new_pos == food {
                max_steps_per_food = max_steps_per_food.max(steps_since_food);
                steps_since_food = 0;
                food = *empty.iter().choose(&mut rng).unwrap();
            }
        }

        (total_steps, max_steps_per_food)
    }

    #[test]
    fn cell_tree_completes_various_boards_without_colliding_or_stalling() {
        for (w, h) in [(2, 2), (2, 6), (4, 4), (6, 6), (8, 6), (10, 10), (16, 12)] {
            let size = Uvec2 { x: w, y: h };
            let start = Uvec2 { x: 1, y: h / 2 };
            for seed in 0..5 {
                let solver = SnakeCellTree::new(start, 3, size);
                let (_steps, max_per_food) = simulate_game(solver, w, h, seed);
                // Hard guarantee: every apple eaten in <= W * H steps (zero stalling).
                assert!(
                    max_per_food <= w * h,
                    "exceeded W*H steps per food on {w}x{h}: {max_per_food}"
                );
            }
        }
    }

    #[test]
    fn cell_tree_uses_fewer_steps_than_hamilton() {
        let (w, h) = (16, 16);
        let size = Uvec2 { x: w, y: h };
        let start = Uvec2 { x: 1, y: h / 2 };
        let games = 10u64;

        let mut hamilton_total = 0usize;
        let mut cell_tree_total = 0usize;

        for seed in 0..games {
            let (h_steps, _) = simulate_game(SnakeHamilton::new(start, 3, size), w, h, seed);
            let (c_steps, c_max) = simulate_game(SnakeCellTree::new(start, 3, size), w, h, seed);
            assert!(c_max <= w * h);
            hamilton_total += h_steps;
            cell_tree_total += c_steps;
        }

        assert!(
            cell_tree_total < hamilton_total,
            "expected CellTree ({cell_tree_total}) to use fewer steps than Hamilton ({hamilton_total})"
        );
    }

    #[test]
    #[ignore]
    fn benchmark_hamilton_vs_cell_tree() {
        for (w, h, games) in [(10, 10, 50u64), (20, 20, 30u64), (30, 30, 20u64)] {
            let size = Uvec2 { x: w, y: h };
            let start = Uvec2 { x: 1, y: h / 2 };

            let mut h_sum = 0usize;
            let mut c_sum = 0usize;
            let mut h_max_food = 0usize;
            let mut c_max_food = 0usize;

            for seed in 0..games {
                let (hs, hm) = simulate_game(SnakeHamilton::new(start, 3, size), w, h, seed);
                let (cs, cm) = simulate_game(SnakeCellTree::new(start, 3, size), w, h, seed);
                h_sum += hs;
                c_sum += cs;
                h_max_food = h_max_food.max(hm);
                c_max_food = c_max_food.max(cm);
            }

            let h_mean = h_sum as f64 / games as f64;
            let c_mean = c_sum as f64 / games as f64;
            println!(
                "{w}x{h} ({games} games): Hamilton mean={h_mean:.1} (max/food={h_max_food}) | CellTree mean={c_mean:.1} (max/food={c_max_food}) | speedup={:.2}x",
                h_mean / c_mean
            );
        }
    }
}
