# 🧩 GAPS — Genetic Algorithm Puzzle Solver

基于遗传算法的碎片拼图自动还原工具。给定一组被打乱的图像碎片，GAPS 能够自动将它们拼回原图。

## ✨ 特性

- **遗传算法求解** — 采用锦标赛选择、段保留交叉（segment-preserving crossover）、交换变异和精英保留策略
- **贪心初始化** — 1/3 种群通过贪心策略从不同起点构建，提供优质初始解
- **局部搜索增强** — 对精英个体和子代施加局部搜索（最差位置替换 + 邻域搜索），加速收敛
- **兼容性矩阵预计算** — 基于边缘像素 SSD（Sum of Squared Differences）构建兼容性矩阵，并行计算
- **并行加速** — 使用 Rayon 并行计算兼容性矩阵与种群适应度评估
- **自动推断行列** — 支持自动推断拼图行列数，无需手动指定
- **多种图像格式** — 支持 PNG、JPG、BMP、WebP、TIFF、GIF 等常见格式

## 🚀 安装

确保已安装 [Rust](https://www.rust-lang.org/tools/install)，然后克隆并编译：

```bash
git clone https://github.com/yourname/gaps.git
cd gaps
cargo build --release
```

编译后的二进制文件位于 `target/release/gaps-puzzle`。

## 📖 使用方法

### 基本用法

```bash
gaps-puzzle -i <碎片文件夹> -o <输出图像>
```

### 示例

```bash
# 使用 example 目录中的碎片（25×25 = 625 块）
gaps-puzzle -i example/fragment3 -o result.png

# 指定行列数
gaps-puzzle -i ./my_fragments -o output.png -c 10 -r 10

# 调整算法参数
gaps-puzzle -i ./fragments -o result.png --population 300 --generations 800 --mutation 0.20
```

### 参数说明

| 参数 | 缩写 | 默认值 | 说明 |
|------|------|--------|------|
| `--input` | `-i` | — | 碎片文件夹路径（必填） |
| `--output` | `-o` | `output.png` | 输出图像路径 |
| `--cols` | `-c` | 自动推断 | 拼图列数 |
| `--rows` | `-r` | 自动推断 | 拼图行数 |
| `--population` | — | `200` | 种群大小 |
| `--generations` | — | `500` | 最大迭代代数 |
| `--crossover` | — | `0.85` | 交叉概率 |
| `--mutation` | — | `0.15` | 变异概率 |
| `--elite` | — | `10` | 精英保留数量 |
| `--tournament` | — | `5` | 锦标赛选择大小 |
| `--local-search` | — | `0.3` | 局部搜索概率 |
| `--verbose` | `-v` | `50` | 进度打印间隔（0 = 仅打印最终结果） |

## 🏗️ 项目结构

```
src/
├── main.rs            # 入口：CLI 参数解析、流程编排
├── puzzle.rs          # 拼图数据结构：碎片加载、解的表示与渲染
├── compatibility.rs   # 兼容性矩阵：SSD 计算与并行预计算
└── solver.rs          # 遗传算法求解器：选择、交叉、变异、局部搜索
```

## 🔬 算法细节

### 适应度函数

适应度定义为所有相邻碎片对的边缘 SSD 之和，值越小表示拼合质量越好：

$$
F = \sum_{\text{adjacent } (i,j)} \text{SSD}(\text{edge}_i, \text{edge}_j)
$$

### 兼容性矩阵

预计算所有碎片对之间的边缘兼容性（右-左、下-上），存储为扁平化一维数组，缓存友好。Top/Left 方向通过对称查询获取，减少一半存储。

### 遗传算法流程

1. **初始化** — 1/3 种群贪心构建（从不同起点选择最兼容邻居），其余随机生成
2. **评估** — 并行计算种群中每个个体的适应度
3. **精英保留** — 保留最优个体直接进入下一代，并对精英施加局部搜索
4. **选择** — 锦标赛选择
5. **交叉** — 段保留交叉：通过并查集识别父代中的优质片段，优先保留到子代
6. **变异** — 随机交换 1-3 对碎片位置
7. **局部搜索** — 以一定概率对子代进行局部搜索优化（最差位置替换 + 邻域交换）

### 局部搜索策略

- 定位适应度贡献最差的 5 个位置
- 对每个最差位置，随机采样候选交换 + 枚举上下左右邻居交换
- 仅接受有正向增益的交换

## 📦 依赖

| 依赖 | 用途 |
|------|------|
| [image](https://crates.io/crates/image) | 图像加载与保存 |
| [rand](https://crates.io/crates/rand) | 随机数生成 |
| [rayon](https://crates.io/crates/rayon) | 数据并行 |
| [clap](https://crates.io/crates/clap) | 命令行参数解析 |

## 📄 License

Apache-2.0
