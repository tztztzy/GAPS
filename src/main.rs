mod compatibility;
mod puzzle;
mod solver;

use clap::Parser;
use puzzle::Puzzle;
use solver::{GapsSolver, SolverConfig};
use std::path::PathBuf;
use std::time::Instant;

/// GAPS 拼图求解器 - 基于遗传算法，从碎片直接拼回原图
#[derive(Parser, Debug)]
#[command(name = "gaps-puzzle", version, about = "使用 GAPS 遗传算法从碎片自动还原拼图")]
struct Args {
    /// 碎片文件夹路径
    #[arg(short, long)]
    input: PathBuf,

    /// 输出图像路径
    #[arg(short, long, default_value = "output.png")]
    output: PathBuf,

    /// 拼图列数 (不指定则自动推断)
    #[arg(short = 'c', long)]
    cols: Option<u32>,

    /// 拼图行数 (不指定则自动推断)
    #[arg(short = 'r', long)]
    rows: Option<u32>,

    /// 种群大小
    #[arg(long, default_value = "200")]
    population: usize,

    /// 最大迭代代数
    #[arg(long, default_value = "500")]
    generations: usize,

    /// 交叉概率
    #[arg(long, default_value = "0.85")]
    crossover: f64,

    /// 变异概率
    #[arg(long, default_value = "0.15")]
    mutation: f64,

    /// 精英保留数量
    #[arg(long, default_value = "10")]
    elite: usize,

    /// 锦标赛选择大小
    #[arg(long, default_value = "5")]
    tournament: usize,

    /// 局部搜索概率
    #[arg(long, default_value = "0.3")]
    local_search: f64,

    /// 每隔多少代打印进度 (0=只打印最终结果)
    #[arg(short, long, default_value = "50")]
    verbose: usize,
}

fn main() {
    let args = Args::parse();

    println!("╔══════════════════════════════════════╗");
    println!("║   GAPS 拼图求解器 v0.1.0            ║");
    println!("║   基于遗传算法的碎片拼图还原         ║");
    println!("╚══════════════════════════════════════╝");
    println!();

    // 先扫描碎片数量，推断行列
    let count = match std::fs::read_dir(&args.input) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .filter(|e| {
                e.path()
                    .extension()
                    .is_some_and(|ext| {
                        let ext = ext.to_string_lossy().to_lowercase();
                        matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "webp" | "tiff" | "gif")
                    })
            })
            .count(),
        Err(e) => {
            eprintln!("❌ 无法读取文件夹: {}", e);
            std::process::exit(1);
        }
    };

    let (cols, rows) = match (args.cols, args.rows) {
        (Some(c), Some(r)) => (c, r),
        (Some(c), None) => {
            let r = (count as u32 + c - 1) / c; // 向上取整
            (c, r)
        }
        (None, Some(r)) => {
            let c = (count as u32 + r - 1) / r;
            (c, r)
        }
        (None, None) => {
            // 自动推断：找最近的完全平方数
            let sqrt = (count as f64).sqrt() as u32;
            if sqrt * sqrt == count as u32 {
                (sqrt, sqrt)
            } else {
                // 尝试因式分解找最接近正方形的组合
                let mut best_c = sqrt;
                let mut best_r = sqrt;
                for c in 1..=count {
                    if count % c == 0 {
                        let r = count / c;
                        let diff = (c as i64 - r as i64).abs();
                        let best_diff = (best_c as i64 - best_r as i64).abs();
                        if diff < best_diff {
                            best_c = c as u32;
                            best_r = r as u32;
                        }
                    }
                }
                (best_c, best_r)
            }
        }
    };

    if (cols * rows) as usize != count {
        eprintln!("❌ 碎片数量 {} 无法拼成 {}x{}={} 块", count, cols, rows, cols * rows);
        eprintln!("   提示: 请用 -c 和 -r 指定正确的行列数");
        std::process::exit(1);
    }

    println!("📁 加载碎片: {}", args.input.display());
    let puzzle = match Puzzle::from_folder(&args.input, cols, rows) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("❌ {}", e);
            std::process::exit(1);
        }
    };

    println!("   规格: {}x{} = {} 块", cols, rows, puzzle.total_pieces());
    println!();

    // 构建配置
    let config = SolverConfig {
        population_size: args.population,
        max_generations: args.generations,
        crossover_rate: args.crossover,
        mutation_rate: args.mutation,
        elite_count: args.elite,
        tournament_size: args.tournament,
        local_search_rate: args.local_search,
    };

    println!("🧬 算法参数:");
    println!("   种群: {}  代数: {}  交叉: {:.2}  变异: {:.2}  精英: {}  局部搜索: {:.2}",
        config.population_size, config.max_generations, config.crossover_rate,
        config.mutation_rate, config.elite_count, config.local_search_rate);
    println!();

    // 计算兼容性矩阵
    println!("🔄 计算边缘兼容性矩阵...");
    let t0 = Instant::now();
    let compat = compatibility::CompatibilityMatrix::compute(&puzzle.pieces);
    println!("   完成 ({:.2}s)", t0.elapsed().as_secs_f64());
    println!();

    // 求解
    println!("🚀 开始求解...");
    println!("──────────────────────────────────────────────────────────");

    let mut solver = GapsSolver::new(config, compat, cols, rows);
    let t1 = Instant::now();
    let interval = args.verbose.max(1);

    loop {
        let state = solver.evolve_one_generation();

        if args.verbose > 0 && state.generation % interval == 0 {
            let acc = state.correct_pieces as f64 / state.total_pieces as f64 * 100.0;
            let adj = state.correct_adjacent as f64 / state.max_adjacent as f64 * 100.0;
            println!(
                "  代 {:>4} | 适应度 {:>12.0} | 正确块 {}/{} ({:5.1}%) | 相邻 {}/{} ({:5.1}%) | {:.1}s",
                state.generation, state.best_fitness,
                state.correct_pieces, state.total_pieces, acc,
                state.correct_adjacent, state.max_adjacent, adj,
                t1.elapsed().as_secs_f64(),
            );
        }

        if state.finished {
            break;
        }
    }

    println!("──────────────────────────────────────────────────────────");
    println!();

    // 输出结果
    let state = solver.state();
    let acc = state.correct_pieces as f64 / state.total_pieces as f64 * 100.0;
    let adj = state.correct_adjacent as f64 / state.max_adjacent as f64 * 100.0;

    println!("✅ 求解完成!");
    println!("   代数: {}  适应度: {:.0}", state.generation, state.best_fitness);
    println!("   正确块: {}/{} ({:.1}%)  正确相邻: {}/{} ({:.1}%)",
        state.correct_pieces, state.total_pieces, acc,
        state.correct_adjacent, state.max_adjacent, adj);
    println!("   兼容性: {:.2}s  求解: {:.2}s", t0.elapsed().as_secs_f64(), t1.elapsed().as_secs_f64());
    println!();

    // 展示布局
    println!("🧩 布局 (碎片编号):");
    for row in 0..rows {
        print!("   ");
        for col in 0..cols {
            let pos = (row * cols + col) as usize;
            let piece = state.best_solution.placement[pos];
            print!("{:>3} ", piece);
        }
        println!();
    }
    println!();

    // 保存结果
    let out_path = {
        let p = &args.output;
        if p.extension().is_none() {
            p.with_extension("png")
        } else {
            p.clone()
        }
    };
    let result_img = puzzle.render_solution(&state.best_solution);
    match result_img.save(&out_path) {
        Ok(()) => println!("💾 已保存: {}", out_path.display()),
        Err(e) => eprintln!("❌ 保存失败: {}", e),
    }
}
