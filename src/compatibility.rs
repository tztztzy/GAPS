use crate::puzzle::{Edge, PuzzlePiece, PuzzleSolution};
use rayon::iter::{IntoParallelIterator, ParallelIterator};

/// 边缘兼容性矩阵 — 扁平化一维数组，缓存友好
/// 只存储 Right 和 Bottom 两个方向（Top/Left 可通过对称查询）
pub struct CompatibilityMatrix {
    /// data_right[i * n + j] = piece_i 右边 与 piece_j 左边 的 SSD
    data_right: Vec<f64>,
    /// data_bottom[i * n + j] = piece_i 下边 与 piece_j 上边 的 SSD
    data_bottom: Vec<f64>,
    n: usize,
}

impl CompatibilityMatrix {
    /// 并行预计算兼容性矩阵
    pub fn compute(pieces: &[PuzzlePiece]) -> Self {
        let n = pieces.len();

        // 预提取边缘像素
        let right_pixels: Vec<Vec<[u8; 4]>> = pieces.iter().map(|p| p.get_edge_pixels(Edge::Right)).collect();
        let left_pixels: Vec<Vec<[u8; 4]>> = pieces.iter().map(|p| p.get_edge_pixels(Edge::Left)).collect();
        let bottom_pixels: Vec<Vec<[u8; 4]>> = pieces.iter().map(|p| p.get_edge_pixels(Edge::Bottom)).collect();
        let top_pixels: Vec<Vec<[u8; 4]>> = pieces.iter().map(|p| p.get_edge_pixels(Edge::Top)).collect();

        // 按 i 分块并行 — 每个线程处理若干行
        let data_right: Vec<f64> = (0..n)
            .into_par_iter()
            .flat_map(|i| {
                let ri = &right_pixels[i];
                let mut row = vec![f64::MAX; n];
                for j in 0..n {
                    if i != j {
                        row[j] = fast_ssd(ri, &left_pixels[j]);
                    }
                }
                row
            })
            .collect();

        let data_bottom: Vec<f64> = (0..n)
            .into_par_iter()
            .flat_map(|i| {
                let bi = &bottom_pixels[i];
                let mut row = vec![f64::MAX; n];
                for j in 0..n {
                    if i != j {
                        row[j] = fast_ssd(bi, &top_pixels[j]);
                    }
                }
                row
            })
            .collect();

        CompatibilityMatrix { data_right, data_bottom, n }
    }

    #[inline(always)]
    pub fn get(&self, piece_i: usize, piece_j: usize, edge: Edge) -> f64 {
        let idx = piece_i * self.n + piece_j;
        match edge {
            Edge::Right => self.data_right[idx],
            Edge::Bottom => self.data_bottom[idx],
            Edge::Left => self.data_right[piece_j * self.n + piece_i], // 对称：j的右边对i = i的左边对j
            Edge::Top => self.data_bottom[piece_j * self.n + piece_i],
        }
    }
}

/// 快速 SSD 计算 — 整数累加避免浮点开销
#[inline(always)]
fn fast_ssd(a: &[[u8; 4]], b: &[[u8; 4]]) -> f64 {
    let mut sum: u64 = 0;
    for i in 0..a.len() {
        let dr = a[i][0] as i32 - b[i][0] as i32;
        let dg = a[i][1] as i32 - b[i][1] as i32;
        let db = a[i][2] as i32 - b[i][2] as i32;
        sum += (dr * dr) as u64 + (dg * dg) as u64 + (db * db) as u64;
    }
    sum as f64
}

/// 快速适应度计算 — 内联查表
#[inline(always)]
pub fn evaluate_solution(
    solution: &PuzzleSolution,
    compat: &CompatibilityMatrix,
    cols: u32,
    rows: u32,
) -> f64 {
    let n = compat.n;
    let dr = &compat.data_right;
    let db = &compat.data_bottom;
    let pl = &solution.placement;
    let mut total = 0.0;

    for row in 0..rows {
        let row_off = (row * cols) as usize;
        for col in 0..cols {
            let pos = row_off + col as usize;
            let piece = pl[pos];
            if col + 1 < cols {
                total += dr[piece * n + pl[pos + 1]];
            }
            if row + 1 < rows {
                total += db[piece * n + pl[pos + cols as usize]];
            }
        }
    }
    total
}
