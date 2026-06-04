use crate::compatibility::{evaluate_solution, CompatibilityMatrix};
use crate::puzzle::{Edge, PuzzleSolution};
use rand::Rng;
use rand::seq::SliceRandom;
use rayon::prelude::*;

#[derive(Clone, Debug)]
pub struct SolverConfig {
    pub population_size: usize,
    pub max_generations: usize,
    pub crossover_rate: f64,
    pub mutation_rate: f64,
    pub elite_count: usize,
    pub tournament_size: usize,
    pub local_search_rate: f64,
}

impl Default for SolverConfig {
    fn default() -> Self {
        SolverConfig {
            population_size: 300,
            max_generations: 800,
            crossover_rate: 0.85,
            mutation_rate: 0.20,
            elite_count: 15,
            tournament_size: 5,
            local_search_rate: 0.5,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SolverState {
    pub generation: usize,
    pub best_fitness: f64,
    pub best_solution: PuzzleSolution,
    pub avg_fitness: f64,
    pub finished: bool,
    pub correct_pieces: usize,
    pub correct_adjacent: usize,
    pub total_pieces: usize,
    pub max_adjacent: usize,
}

pub struct GapsSolver {
    config: SolverConfig,
    population: Vec<PuzzleSolution>,
    compatibility: CompatibilityMatrix,
    cols: u32,
    rows: u32,
    total_pieces: usize,
    state: SolverState,
}

impl GapsSolver {
    pub fn new(
        config: SolverConfig,
        compatibility: CompatibilityMatrix,
        cols: u32,
        rows: u32,
    ) -> Self {
        let total_pieces = (cols * rows) as usize;
        let max_adjacent = ((cols - 1) * rows + (rows - 1) * cols) as usize;

        let mut population = Vec::with_capacity(config.population_size);

        // 贪心初始化：1/3 种群用贪心，从不同起点构建（并行）
        let greedy_count = config.population_size / 3;
        let greedy_solutions: Vec<PuzzleSolution> = (0..greedy_count)
            .into_par_iter()
            .map(|i| {
                Self::greedy_init(&compatibility, cols, rows, i % total_pieces)
            })
            .collect();
        population.extend(greedy_solutions);

        // 剩余随机初始化
        while population.len() < config.population_size {
            population.push(PuzzleSolution::random(total_pieces));
        }

        // 并行评估初始种群
        let fitnesses: Vec<f64> = population.par_iter()
            .map(|sol| evaluate_solution(sol, &compatibility, cols, rows))
            .collect();
        for (sol, f) in population.iter_mut().zip(fitnesses) {
            sol.fitness = f;
        }

        let best = population
            .iter()
            .min_by(|a, b| a.fitness.partial_cmp(&b.fitness).unwrap())
            .cloned()
            .unwrap();

        let state = SolverState {
            generation: 0,
            best_fitness: best.fitness,
            best_solution: best,
            avg_fitness: population.iter().map(|s| s.fitness).sum::<f64>() / population.len() as f64,
            finished: false,
            correct_pieces: 0,
            correct_adjacent: 0,
            total_pieces,
            max_adjacent,
        };

        GapsSolver {
            config,
            population,
            compatibility,
            cols,
            rows,
            total_pieces,
            state,
        }
    }

    /// 贪心初始化：从指定块开始，每次选最兼容的邻居
    fn greedy_init(compat: &CompatibilityMatrix, cols: u32, rows: u32, start_piece: usize) -> PuzzleSolution {
        let n = (cols * rows) as usize;
        let mut placement = vec![0usize; n];
        let mut used = vec![false; n];

        placement[0] = start_piece;
        used[start_piece] = true;

        for pos in 1..n {
            let row = pos as u32 / cols;
            let col = pos as u32 % cols;

            let mut best_piece = 0;
            let mut best_score = f64::MAX;

            for piece in 0..n {
                if used[piece] { continue; }
                let mut score = 0.0;
                if col > 0 {
                    score += compat.get(placement[pos - 1], piece, Edge::Right);
                }
                if row > 0 {
                    let above = ((row - 1) * cols + col) as usize;
                    score += compat.get(placement[above], piece, Edge::Bottom);
                }
                if score < best_score {
                    best_score = score;
                    best_piece = piece;
                }
            }

            placement[pos] = best_piece;
            used[best_piece] = true;
        }

        PuzzleSolution { placement, fitness: f64::MAX }
    }

    pub fn state(&self) -> &SolverState { &self.state }

    pub fn evolve_one_generation(&mut self) -> &SolverState {
        if self.state.finished { return &self.state; }

        self.evaluate_population();
        self.population.sort_by(|a, b| a.fitness.partial_cmp(&b.fitness).unwrap());

        // 对精英做局部搜索优化（先提取再放回，避免借用冲突）
        let elite_count = self.config.elite_count;
        let mut elites: Vec<PuzzleSolution> = self.population[..elite_count].to_vec();
        for sol in &mut elites {
            Self::local_search_on(sol, &self.compatibility, self.cols, self.rows, self.total_pieces);
        }
        for (i, sol) in elites.into_iter().enumerate() {
            self.population[i] = sol;
        }

        let mut new_pop: Vec<PuzzleSolution> = self.population[..self.config.elite_count].to_vec();

        while new_pop.len() < self.config.population_size {
            let p1 = self.tournament_select().clone();
            let p2 = self.tournament_select().clone();
            let mut rng = rand::rng();

            let mut child = if rng.random::<f64>() < self.config.crossover_rate {
                self.crossover(&p1, &p2)
            } else {
                p1
            };

            if rng.random::<f64>() < self.config.mutation_rate {
                self.mutate(&mut child);
            }
            if rng.random::<f64>() < self.config.local_search_rate {
                Self::local_search_on(&mut child, &self.compatibility, self.cols, self.rows, self.total_pieces);
            }

            new_pop.push(child);
        }

        self.population = new_pop;
        self.state.generation += 1;

        self.evaluate_population();
        self.population.sort_by(|a, b| a.fitness.partial_cmp(&b.fitness).unwrap());

        let best = &self.population[0];
        self.state.best_fitness = best.fitness;
        self.state.best_solution = best.clone();
        self.state.avg_fitness = self.population.iter().map(|s| s.fitness).sum::<f64>() / self.population.len() as f64;
        self.state.correct_pieces = best.correct_pieces();
        self.state.correct_adjacent = best.correct_adjacent_pairs(self.cols, self.rows);

        if self.state.generation >= self.config.max_generations {
            self.state.finished = true;
        }
        &self.state
    }

    fn evaluate_population(&mut self) {
        let cols = self.cols;
        let rows = self.rows;
        let compat = &self.compatibility;
        let fitnesses: Vec<f64> = self.population.par_iter()
            .map(|sol| evaluate_solution(sol, compat, cols, rows))
            .collect();
        for (sol, f) in self.population.iter_mut().zip(fitnesses) {
            sol.fitness = f;
        }
    }

    fn tournament_select(&self) -> &PuzzleSolution {
        let mut rng = rand::rng();
        let mut best: Option<&PuzzleSolution> = None;
        for _ in 0..self.config.tournament_size {
            let idx = rng.random_range(0..self.population.len());
            let c = &self.population[idx];
            if best.is_none() || c.fitness < best.unwrap().fitness { best = Some(c); }
        }
        best.unwrap()
    }

    fn crossover(&self, p1: &PuzzleSolution, p2: &PuzzleSolution) -> PuzzleSolution {
        let n = self.total_pieces;
        let cols = self.cols;

        let segs1 = self.find_good_segments(p1);
        let segs2 = self.find_good_segments(p2);

        let mut child = vec![None::<usize>; n];
        let mut used = vec![false; n];

        let mut all_segs: Vec<Vec<usize>> = Vec::new();
        all_segs.extend(segs1);
        all_segs.extend(segs2);
        all_segs.sort_by(|a, b| b.len().cmp(&a.len()));

        for seg in &all_segs {
            let ok1 = seg.iter().all(|&pos| child[pos].is_none() && !used[p1.placement[pos]]);
            let ok2 = seg.iter().all(|&pos| child[pos].is_none() && !used[p2.placement[pos]]);
            if ok1 || ok2 {
                let c1 = if ok1 { self.seg_cost(p1, seg) } else { f64::MAX };
                let c2 = if ok2 { self.seg_cost(p2, seg) } else { f64::MAX };
                let src = if c1 <= c2 { p1 } else { p2 };
                for &pos in seg {
                    let piece = src.placement[pos];
                    child[pos] = Some(piece);
                    used[piece] = true;
                }
            }
        }

        for pos in 0..n {
            if child[pos].is_none() {
                let row = pos as u32 / cols;
                let col = pos as u32 % cols;
                let bp = self.find_best_piece(pos, row, col, &child, &used);
                child[pos] = Some(bp);
                used[bp] = true;
            }
        }

        PuzzleSolution { placement: child.iter().map(|x| x.unwrap()).collect(), fitness: f64::MAX }
    }

    fn find_good_segments(&self, sol: &PuzzleSolution) -> Vec<Vec<usize>> {
        let cols = self.cols;
        let rows = self.rows;
        let n = self.total_pieces;

        let mut edge_costs = Vec::new();
        for row in 0..rows {
            for col in 0..cols {
                let pos = (row * cols + col) as usize;
                let piece = sol.placement[pos];
                if col + 1 < cols {
                    edge_costs.push(self.compatibility.get(piece, sol.placement[pos + 1], Edge::Right));
                }
                if row + 1 < rows {
                    let below = ((row + 1) * cols + col) as usize;
                    edge_costs.push(self.compatibility.get(piece, sol.placement[below], Edge::Bottom));
                }
            }
        }
        edge_costs.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let threshold = edge_costs.get(edge_costs.len() / 3).copied().unwrap_or(f64::MAX);

        let mut parent = vec![0usize; n];
        for i in 0..n { parent[i] = i; }

        let find = |uf: &mut [usize], x: usize| -> usize {
            let mut root = x;
            while uf[root] != root { root = uf[root]; }
            let mut curr = x;
            while uf[curr] != root { let next = uf[curr]; uf[curr] = root; curr = next; }
            root
        };

        for row in 0..rows {
            for col in 0..cols {
                let pos = (row * cols + col) as usize;
                let piece = sol.placement[pos];
                if col + 1 < cols {
                    let cost = self.compatibility.get(piece, sol.placement[pos + 1], Edge::Right);
                    if cost <= threshold {
                        let (ra, rb) = (find(&mut parent, pos), find(&mut parent, pos + 1));
                        if ra != rb { parent[rb] = ra; }
                    }
                }
                if row + 1 < rows {
                    let below = ((row + 1) * cols + col) as usize;
                    let cost = self.compatibility.get(piece, sol.placement[below], Edge::Bottom);
                    if cost <= threshold {
                        let (ra, rb) = (find(&mut parent, pos), find(&mut parent, below));
                        if ra != rb { parent[rb] = ra; }
                    }
                }
            }
        }

        let mut map: std::collections::HashMap<usize, Vec<usize>> = std::collections::HashMap::new();
        for pos in 0..n { let root = find(&mut parent, pos); map.entry(root).or_default().push(pos); }
        map.into_values().filter(|s| s.len() > 1).collect()
    }

    fn seg_cost(&self, sol: &PuzzleSolution, positions: &[usize]) -> f64 {
        // 用 HashSet 加速 contains 查找
        let pos_set: std::collections::HashSet<usize> = positions.iter().copied().collect();
        let mut cost = 0.0;
        for &pos in positions {
            let row = pos as u32 / self.cols;
            let col = pos as u32 % self.cols;
            let piece = sol.placement[pos];
            if col + 1 < self.cols && pos_set.contains(&(pos + 1)) {
                cost += self.compatibility.get(piece, sol.placement[pos + 1], Edge::Right);
            }
            if row + 1 < self.rows {
                let below = ((row + 1) * self.cols + col) as usize;
                if pos_set.contains(&below) {
                    cost += self.compatibility.get(piece, sol.placement[below], Edge::Bottom);
                }
            }
        }
        cost
    }

    fn mutate(&self, sol: &mut PuzzleSolution) {
        let mut rng = rand::rng();
        let n = self.total_pieces;
        if n < 2 { return; }
        for _ in 0..rng.random_range(1..=3) {
            let i = rng.random_range(0..n);
            let j = rng.random_range(0..n);
            if i != j { sol.placement.swap(i, j); }
        }
    }

    /// 增强版局部搜索：更多最差位置 + 增量适应度计算 + 行/列区域搜索
    fn local_search_on(sol: &mut PuzzleSolution, compat: &CompatibilityMatrix, cols: u32, rows: u32, n: usize) {

        // 计算每个位置的边缘代价
        let mut costs: Vec<(f64, usize)> = (0..n).map(|pos| {
            let row = pos as u32 / cols;
            let col = pos as u32 % cols;
            let piece = sol.placement[pos];
            let mut c = 0.0;
            if col > 0 { c += compat.get(sol.placement[pos - 1], piece, Edge::Right); }
            if col + 1 < cols { c += compat.get(piece, sol.placement[pos + 1], Edge::Right); }
            if row > 0 { c += compat.get(sol.placement[((row - 1) * cols + col) as usize], piece, Edge::Bottom); }
            if row + 1 < rows { c += compat.get(piece, sol.placement[((row + 1) * cols + col) as usize], Edge::Bottom); }
            (c, pos)
        }).collect();

        costs.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());

        // 取更多最差位置尝试
        let tries = std::cmp::min(5, costs.len());
        let mut rng = rand::rng();
        for i in 0..tries {
            let worst_pos = costs[i].1;
            let worst_row = worst_pos as u32 / cols;
            let worst_col = worst_pos as u32 % cols;

            let orig = sol.fitness;

            // 策略1：随机采样交换
            let sample = std::cmp::min(n / 2, 400);
            let mut cands: Vec<usize> = (0..n).filter(|&j| j != worst_pos).collect();
            cands.shuffle(&mut rng);
            cands.truncate(sample);

            let mut best_swap = None;
            let mut best_gain = 0.0;

            for &j in &cands {
                sol.placement.swap(worst_pos, j);
                let nf = evaluate_solution(sol, compat, cols, rows);
                let gain = orig - nf;
                if gain > best_gain { best_gain = gain; best_swap = Some(j); }
                sol.placement.swap(worst_pos, j);
            }

            // 策略2：与同行/同列的邻居交换（位置相近更可能有改进）
            if worst_col > 0 {
                let left_pos = worst_pos - 1;
                sol.placement.swap(worst_pos, left_pos);
                let nf = evaluate_solution(sol, compat, cols, rows);
                if orig - nf > best_gain { best_gain = orig - nf; best_swap = Some(left_pos); }
                sol.placement.swap(worst_pos, left_pos);
            }
            if worst_col + 1 < cols {
                let right_pos = worst_pos + 1;
                sol.placement.swap(worst_pos, right_pos);
                let nf = evaluate_solution(sol, compat, cols, rows);
                if orig - nf > best_gain { best_gain = orig - nf; best_swap = Some(right_pos); }
                sol.placement.swap(worst_pos, right_pos);
            }
            if worst_row > 0 {
                let above_pos = worst_pos - cols as usize;
                sol.placement.swap(worst_pos, above_pos);
                let nf = evaluate_solution(sol, compat, cols, rows);
                if orig - nf > best_gain { best_gain = orig - nf; best_swap = Some(above_pos); }
                sol.placement.swap(worst_pos, above_pos);
            }
            if worst_row + 1 < rows {
                let below_pos = worst_pos + cols as usize;
                sol.placement.swap(worst_pos, below_pos);
                let nf = evaluate_solution(sol, compat, cols, rows);
                if orig - nf > best_gain { best_gain = orig - nf; best_swap = Some(below_pos); }
                sol.placement.swap(worst_pos, below_pos);
            }

            if let Some(j) = best_swap {
                sol.placement.swap(worst_pos, j);
                sol.fitness = orig - best_gain;
            }
        }
    }

    fn find_best_piece(&self, pos: usize, row: u32, col: u32, child: &[Option<usize>], used: &[bool]) -> usize {
        let mut best_piece = 0;
        let mut best_score = f64::MAX;
        for piece in 0..self.total_pieces {
            if used[piece] { continue; }
            let mut score = 0.0;
            let mut has_nb = false;
            if col > 0 {
                if let Some(lp) = child[pos - 1] {
                    score += self.compatibility.get(lp, piece, Edge::Right);
                    has_nb = true;
                }
            }
            if row > 0 {
                if let Some(ap) = child[((row - 1) * self.cols + col) as usize] {
                    score += self.compatibility.get(ap, piece, Edge::Bottom);
                    has_nb = true;
                }
            }
            if !has_nb { score = f64::MAX * 0.5; }
            if score < best_score { best_score = score; best_piece = piece; }
        }
        best_piece
    }
}
