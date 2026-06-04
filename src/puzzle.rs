use image::{GenericImageView, ImageBuffer, RgbaImage};
use rand::seq::SliceRandom;
use std::path::Path;

/// 拼图块的四个边
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

impl Edge {
    pub fn opposite(self) -> Self {
        match self {
            Edge::Top => Edge::Bottom,
            Edge::Right => Edge::Left,
            Edge::Bottom => Edge::Top,
            Edge::Left => Edge::Right,
        }
    }

    pub fn all() -> [Edge; 4] {
        [Edge::Top, Edge::Right, Edge::Bottom, Edge::Left]
    }
}

/// 拼图块
#[derive(Clone)]
pub struct PuzzlePiece {
    /// 块的索引（加载顺序编号）
    pub index: usize,
    /// 块的像素数据 (RGBA)
    pub pixels: RgbaImage,
    /// 块的宽度
    pub width: u32,
    /// 块的高度
    pub height: u32,
}

impl PuzzlePiece {
    /// 从图像文件加载一块拼图
    pub fn from_file(path: &Path, index: usize) -> Result<Self, String> {
        let img = image::open(path).map_err(|e| format!("无法加载 {}: {}", path.display(), e))?;
        let rgba = img.to_rgba8();
        let (w, h) = rgba.dimensions();
        Ok(PuzzlePiece {
            index,
            pixels: rgba,
            width: w,
            height: h,
        })
    }

    /// 获取指定边的像素行/列（用于兼容性计算）
    pub fn get_edge_pixels(&self, edge: Edge) -> Vec<[u8; 4]> {
        let mut pixels = Vec::new();
        match edge {
            Edge::Top => {
                for x in 0..self.width {
                    pixels.push(self.pixels.get_pixel(x, 0).0);
                }
            }
            Edge::Bottom => {
                for x in 0..self.width {
                    pixels.push(self.pixels.get_pixel(x, self.height - 1).0);
                }
            }
            Edge::Left => {
                for y in 0..self.height {
                    pixels.push(self.pixels.get_pixel(0, y).0);
                }
            }
            Edge::Right => {
                for y in 0..self.height {
                    pixels.push(self.pixels.get_pixel(self.width - 1, y).0);
                }
            }
        }
        pixels
    }

    /// 获取指定边的内部一排像素（距离边缘1像素的位置）
    pub fn get_inner_edge_pixels(&self, edge: Edge) -> Vec<[u8; 4]> {
        let mut pixels = Vec::new();
        match edge {
            Edge::Top => {
                if self.height < 2 {
                    return self.get_edge_pixels(edge);
                }
                for x in 0..self.width {
                    pixels.push(self.pixels.get_pixel(x, 1).0);
                }
            }
            Edge::Bottom => {
                if self.height < 2 {
                    return self.get_edge_pixels(edge);
                }
                for x in 0..self.width {
                    pixels.push(self.pixels.get_pixel(x, self.height - 2).0);
                }
            }
            Edge::Left => {
                if self.width < 2 {
                    return self.get_edge_pixels(edge);
                }
                for y in 0..self.height {
                    pixels.push(self.pixels.get_pixel(1, y).0);
                }
            }
            Edge::Right => {
                if self.width < 2 {
                    return self.get_edge_pixels(edge);
                }
                for y in 0..self.height {
                    pixels.push(self.pixels.get_pixel(self.width - 2, y).0);
                }
            }
        }
        pixels
    }
}

/// 拼图整体结构
pub struct Puzzle {
    /// 所有拼图块
    pub pieces: Vec<PuzzlePiece>,
    /// 拼图的列数
    pub cols: u32,
    /// 拼图的行数
    pub rows: u32,
    /// 每个块的宽度
    pub piece_width: u32,
    /// 每个块的高度
    pub piece_height: u32,
}

impl Puzzle {
    /// 从文件夹加载拼图碎片
    /// 文件夹中每个图像文件就是一块碎片
    pub fn from_folder(dir: &Path, cols: u32, rows: u32) -> Result<Self, String> {
        if !dir.is_dir() {
            return Err(format!("{} 不是文件夹", dir.display()));
        }

        let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
            .map_err(|e| format!("无法读取文件夹 {}: {}", dir.display(), e))?
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && p.extension()
                        .is_some_and(|ext| {
                            let ext = ext.to_string_lossy().to_lowercase();
                            matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "bmp" | "webp" | "tiff" | "gif")
                        })
            })
            .collect();

        if entries.is_empty() {
            return Err(format!("文件夹 {} 中没有找到图像文件", dir.display()));
        }

        // 按文件名排序，确保加载顺序一致
        entries.sort();

        let expected = (cols * rows) as usize;
        if entries.len() != expected {
            return Err(format!(
                "碎片数量不匹配: 文件夹中有 {} 个图像文件，但 {}x{} 需要 {} 块",
                entries.len(), cols, rows, expected
            ));
        }

        // 加载所有碎片
        let mut pieces = Vec::with_capacity(expected);
        for (i, path) in entries.iter().enumerate() {
            let piece = PuzzlePiece::from_file(path, i)?;
            pieces.push(piece);
        }

        // 检查所有碎片尺寸一致
        let pw = pieces[0].width;
        let ph = pieces[0].height;
        for (i, p) in pieces.iter().enumerate() {
            if p.width != pw || p.height != ph {
                return Err(format!(
                    "碎片尺寸不一致: 第0块是 {}x{}, 第{}块是 {}x{}",
                    pw, ph, i, p.width, p.height
                ));
            }
        }

        println!("   已加载 {} 块碎片, 每块 {}x{} 像素", pieces.len(), pw, ph);
        for (i, path) in entries.iter().enumerate() {
            println!("     [{}] {}", i, path.file_name().unwrap_or_default().to_string_lossy());
        }

        Ok(Puzzle {
            pieces,
            cols,
            rows,
            piece_width: pw,
            piece_height: ph,
        })
    }

    /// 从单张图像切割拼图（用于生成测试碎片）
    pub fn from_image(path: &Path, cols: u32, rows: u32) -> Result<Self, String> {
        let img = image::open(path).map_err(|e| format!("无法加载图像: {}", e))?;
        let (img_w, img_h) = img.dimensions();
        let piece_w = img_w / cols;
        let piece_h = img_h / rows;

        if piece_w == 0 || piece_h == 0 {
            return Err("图像太小或行列数太多".to_string());
        }

        let mut pieces = Vec::with_capacity((cols * rows) as usize);

        for row in 0..rows {
            for col in 0..cols {
                let x = col * piece_w;
                let y = row * piece_h;
                let mut sub_img = ImageBuffer::new(piece_w, piece_h);
                for py in 0..piece_h {
                    for px in 0..piece_w {
                        if x + px < img_w && y + py < img_h {
                            sub_img.put_pixel(px, py, img.get_pixel(x + px, y + py));
                        }
                    }
                }
                let index = (row * cols + col) as usize;
                pieces.push(PuzzlePiece {
                    index,
                    pixels: sub_img,
                    width: piece_w,
                    height: piece_h,
                });
            }
        }

        Ok(Puzzle {
            pieces,
            cols,
            rows,
            piece_width: piece_w,
            piece_height: piece_h,
        })
    }

    /// 拼图块总数
    pub fn total_pieces(&self) -> usize {
        (self.cols * self.rows) as usize
    }

    /// 根据解重建完整图像
    pub fn render_solution(&self, solution: &PuzzleSolution) -> RgbaImage {
        let total_w = self.piece_width * self.cols;
        let total_h = self.piece_height * self.rows;
        let mut result = RgbaImage::new(total_w, total_h);

        for row in 0..self.rows {
            for col in 0..self.cols {
                let pos = (row * self.cols + col) as usize;
                let piece_idx = solution.placement[pos];
                let piece = &self.pieces[piece_idx];

                let x_offset = col * self.piece_width;
                let y_offset = row * self.piece_height;

                for py in 0..piece.height {
                    for px in 0..piece.width {
                        let pixel = piece.pixels.get_pixel(px, py);
                        let x = x_offset + px;
                        let y = y_offset + py;
                        if x < total_w && y < total_h {
                            result.put_pixel(x, y, *pixel);
                        }
                    }
                }
            }
        }

        result
    }

    /// 切碎图像并保存碎片到指定文件夹（用于生成测试数据）
    pub fn save_pieces(&self, dir: &Path) -> Result<(), String> {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("无法创建文件夹 {}: {}", dir.display(), e))?;

        for piece in &self.pieces {
            let filename = format!("piece_{:04}.png", piece.index);
            let filepath = dir.join(&filename);
            piece.pixels.save(&filepath)
                .map_err(|e| format!("无法保存 {}: {}", filepath.display(), e))?;
        }
        Ok(())
    }
}

/// 一个拼图解：记录每个位置上放置的块索引
#[derive(Clone, Debug)]
pub struct PuzzleSolution {
    /// placement[position] = piece_index
    /// 位置按行优先排列: position = row * cols + col
    pub placement: Vec<usize>,
    /// 适应度值（越小越好）
    pub fitness: f64,
}

impl PuzzleSolution {
    /// 创建随机解
    pub fn random(total_pieces: usize) -> Self {
        let mut placement: Vec<usize> = (0..total_pieces).collect();
        let mut rng = rand::rng();
        placement.shuffle(&mut rng);
        PuzzleSolution {
            placement,
            fitness: f64::MAX,
        }
    }

    /// 从已有排列创建解
    pub fn from_placement(placement: Vec<usize>) -> Self {
        PuzzleSolution {
            placement,
            fitness: f64::MAX,
        }
    }

    /// 计算正确放置的块数
    pub fn correct_pieces(&self) -> usize {
        self.placement
            .iter()
            .enumerate()
            .filter(|&(pos, piece)| pos == *piece)
            .count()
    }

    /// 计算正确相邻对数
    pub fn correct_adjacent_pairs(&self, cols: u32, rows: u32) -> usize {
        let mut count = 0;
        for row in 0..rows {
            for col in 0..cols {
                let pos = (row * cols + col) as usize;
                let piece = self.placement[pos];
                if col + 1 < cols {
                    let right_piece = self.placement[pos + 1];
                    if piece + 1 == right_piece && piece / cols as usize == right_piece / cols as usize {
                        count += 1;
                    }
                }
                if row + 1 < rows {
                    let below_pos = ((row + 1) * cols + col) as usize;
                    let below_piece = self.placement[below_pos];
                    if piece + cols as usize == below_piece {
                        count += 1;
                    }
                }
            }
        }
        count
    }
}
