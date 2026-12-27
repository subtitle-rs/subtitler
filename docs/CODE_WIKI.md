# Subtitler Code Wiki

> 版本: v2.15.1 · Rust Edition 2024 · MSRV 1.86
> 17 字幕格式 · 600 tests · 可信转换与只读 QC · IMSC 1.1 校验 · VTT/ASS/TTML document layers · 选定 WPT conformance · 锚点自动对轴 · 卡拉OK · WASM-tested · fuzz targets · Pipeline DSL · API-unified · CI-hardened · Guideline QC 预设 · Shot-change 规则 · 嵌入字体/样式/位置发射

---

## 目录

1. [项目概览](#1-项目概览)
2. [整体架构](#2-整体架构)
3. [目录结构](#3-目录结构)
4. [核心数据模型](#4-核心数据模型)
5. [模块职责详解](#5-模块职责详解)
6. [关键类与函数说明](#6-关键类与函数说明)
7. [依赖关系](#7-依赖关系)
8. [Feature Flags](#8-feature-flags)
9. [构建与运行](#9-构建与运行)
10. [CLI 使用手册](#10-cli-使用手册)
11. [库 API 使用指南](#11-库-api-使用指南)
12. [Pipeline 与 Builder DSL](#12-pipeline-与-builder-dsl)（v2.0+）
13. [WASM 集成](#13-wasm-集成)（v2.0+）
14. [测试体系](#14-测试体系)
15. [CI 与发布](#15-ci-与发布)
16. [路线图](#16-路线图)
17. [设计决策与约定](#17-设计决策与约定)

---

## 1. 项目概览

`subtitler` 是一个纯 Rust 实现的字幕处理工具集，同时提供:

- **库 (library)**: 可被任何 Rust 项目依赖，用于程序化处理字幕。
- **CLI 二进制**: 名为 `subtitler` 的命令行工具，面向终端用户。

### 支持的 17 种格式

| 领域 | 格式 | 扩展名 | Feature |
|------|------|--------|---------|
| Web | SRT | `.srt` | `srt` |
| Web | WebVTT | `.vtt` | `vtt` |
| Web | TTML/IMSC | `.ttml`, `.xml` | `ttml` |
| Web | DFXP | `.dfxp` | `dfxp` |
| Web | iTT (iTunes/IMSC1) | `.itt` | `itt` |
| Web | SAMI | `.smi`, `.sami` | `sami` |
| 视频编辑 | ASS | `.ass` | `ass` |
| 视频编辑 | SSA | `.ssa` | `ssa` |
| DVD | MicroDVD | `.sub` | `microdvd` |
| DVD | SubViewer | `.sub` | `subviewer` |
| DVD | Spruce STL（帧时码，fps 默认 25） | `.stl`* | `spruce` |
| 广播 | SCC | `.scc` | `scc` |
| 广播 | EBU STL | `.stl` | `ebu_stl` |
| YouTube | SBV | `.sbv` | `sbv` |
| 卡拉OK | LRC | `.lrc` | `lrc` |
| 东欧 | MPL2 | `.mpl`, `.txt` | `mpl2` |

### 核心能力

- 解析 / 生成 / 格式转换
- 自动格式检测（基于内容签名）
- 编码自动识别 (UTF-8/UTF-16/BOM/chardetng)
- 富文本提取 (bold / italic / underline / color / voice)
- 帧时间码支持
- 流式解析器 (大文件友好)
- 工具操作: 排序、合并、拆分、校验、帧率转换、时间偏移
- 异步 I/O (基于 `tokio`)
- Serde 序列化 / 反序列化

---

## 2. 整体架构

```
┌─────────────────────────────────────────────────────────────┐
│                        CLI (main.rs)                         │
│  subtitler parse|convert|validate|edit|info|detect|quality|  │
│             normalize|shift|pipeline <args>                  │
└──────────────┬──────────────────────────────────────────────┘
               │
               ▼
┌─────────────────────────────────────────────────────────────┐
│                     cli.rs (clap 定义)                       │
│   Parse / Convert / Validate / Edit / Info / Detect / ...    │
└──────────────┬──────────────────────────────────────────────┘
               │  调用
               ▼
┌─────────────────────────────────────────────────────────────┐
│                   lib.rs (公共 API 层)                       │
│   parse_bytes / parse_file / parse_url / detect_format       │
└──────┬──────────────────────────────────┬───────────────────┘
       │                                  │
       ▼                                  ▼
┌─────────────────┐          ┌────────────────────────────┐
│   model/        │          │   格式模块 (13 个)          │
│  数据模型 +     │◀─────────│  srt/vtt/ass/ttml/...      │
│  SubtitleFormat │          │  每个模块独立 feature       │
│  trait 统一接口 │          └────────────────────────────┘
└────┬────────────┘
     │
     ├──── utils.rs      (时间戳解析/格式化)
     ├──── config.rs     (共享正则常量)
     ├──── encoding.rs   (编码检测，UTF-16 BOM 自 2.1)
     ├──── error.rs      (ParseError + SubtitleError)
     ├──── types.rs      (AnyResult 别名)
     ├──── normalize.rs  (文本规范化)
     ├──── quality.rs    (质量分析 + Translator trait)
     ├──── guidelines.rs (广播机构规范预设，validate --guideline)
     ├──── pipeline.rs   (Pipeline + SubtitleBuilder DSL，v2.0+)
     └──── wasm.rs       (#[wasm_bindgen] 浏览器 API，v2.0+)
```

### 分层原则

1. **公共 API 层** ([lib.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/lib.rs)): 提供 `parse_bytes`、`parse_file`、`parse_url`、`detect_format`、`parse_bytes_as` 等高层入口，自动路由到具体格式模块。
2. **数据模型层** ([model/](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/model)): 定义统一的 `SubtitleFile` 枚举和 `SubtitleFormat` trait，所有格式的编辑方法（sort/merge/validate 等）通过 trait 默认实现共享。v2.0 拆分为 9 个子模块（详见 §5.2）。
3. **格式实现层** (`srt.rs`, `vtt.rs`, ...): 每个格式一个模块，编译期通过 feature flag 启用/禁用。每个模块对外暴露统一的 `parse_content` / `parse_bytes` / `parse_file` / `to_string` / `generate` / `detect_format` 接口模式。
4. **工具层**: `utils`、`encoding`、`normalize`、`quality` 提供横切关注点支持。
5. **CLI 层** ([main.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/main.rs) + [cli.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/cli.rs)): 用 `clap` 定义子命令，调用库层完成具体功能。

---

## 3. 目录结构

```
subtitler/
├── Cargo.toml              # 包定义、依赖、feature flags、example 声明
├── Cargo.lock
├── README.md               # 用户文档
├── CHANGELOG.md            # 版本变更记录（newest-first）
├── MIGRATION.md            # 跨版本升级指南（含 2.0→2.1 行为变更）
├── AGENTS.md               # ★ 开发手册（14 条踩坑 + 发布 runbook）
├── SKILL.md                # Skill 描述文件（17 格式）
├── LICENSE                 # Apache-2.0
├── rustfmt.toml            # 2 空格缩进配置
├── dist-workspace.toml     # cargo-dist 发布配置
│
├── src/                    # 源代码
│   ├── lib.rs              # ★ 库根，公共 API
│   ├── main.rs             # ★ CLI 入口（cmd_parse_text helper 自 2.1）
│   ├── cli.rs              # ★ clap 命令定义
│   ├── conversion.rs       # 能力表、转换策略、损失报告
│   ├── conversion/documents.rs # ASS/SSA 与 TTML 家族文档处理
│   ├── qc.rs               # 只读 QC 报告
│   ├── pipeline.rs         # ★ Pipeline + SubtitleBuilder DSL（v2.0+）
│   ├── wasm.rs             # ★ WASM 绑定（cfg target_arch="wasm32"，v2.0+）
│   ├── model/              # ★ 数据模型子模块（v2.0 拆分）
│   │   ├── mod.rs          #   re-exports + 测试
│   │   ├── format.rs       #   Format + SubtitleFile 枚举 + SubtitleFormat impl
│   │   ├── subtitle.rs     #   Subtitle + TextPart + TextFormat bitflags
│   │   ├── trait.rs        #   SubtitleFormat trait + 18 个默认方法
│   │   ├── types.rs        #   AssData/AssStyle/Timestamp/WritePolicy
│   │   ├── builder.rs      #   SubtitleFileBuilder + ParseConfig
│   │   ├── streaming.rs    #   StreamingParser trait
│   │   ├── convert.rs      #   帧转换 + parse_ass_color + split_text_chunks
│   │   └── validation.rs   #   ValidationIssue 枚举
│   ├── utils.rs            # ★ 时间戳工具（手动字节扫描快速路径）
│   ├── config.rs           # 共享正则常量
│   ├── encoding.rs         # 编码检测与解码（UTF-16 BOM 处理自 2.1）
│   ├── error.rs            # 结构化错误类型（ParseError + SubtitleError）
│   ├── types.rs            # AnyResult 类型别名
│   ├── normalize.rs        # 文本规范化
│   ├── shotlist.rs         # CMX3600 EDL 切点解析（shot-change 规则输入）
│   ├── quality.rs          # 质量报告 + Translator trait
│   ├── guidelines.rs       # 广播机构规范预设（Netflix/BBC/TED/ARD/C4）
│   │
│   ├── srt.rs              # 格式: SRT
│   ├── vtt.rs              # 格式: WebVTT
│   ├── ass.rs              # 格式: ASS/SSA (共享)
│   ├── microdvd.rs         # 格式: MicroDVD
│   ├── subviewer.rs        # 格式: SubViewer
│   ├── ttml.rs             # 格式: TTML/IMSC (用 quick-xml)
│   ├── sbv.rs              # 格式: SBV
│   ├── lrc.rs              # 格式: LRC
│   ├── sami.rs             # 格式: SAMI
│   ├── mpl2.rs             # 格式: MPL2
│   ├── scc.rs              # 格式: SCC (CEA-608，SMPTE 12M drop-frame 自 2.1)
│   ├── ebu_stl.rs          # 格式: EBU STL (二进制，round-trip 自 2.1 修复)
│   ├── dfxp.rs             # 格式: DFXP (委托 TTML，自 2.4)
│   ├── whisper.rs          # 格式: Whisper JSON (词级合并自 2.7)
│   ├── itt.rs              # 格式: iTT (IMSC1，委托 TTML，自 2.7)
│   └── spruce.rs           # 格式: Spruce STL (帧时码 fps=25 默认，自 2.7)
│
├── examples/               # 23 使用示例 (每个 [[example]] 在 Cargo.toml 声明)
│   └── wasm/               #   浏览器 WASM demo (index.html + README)
├── benches/                # criterion 性能基准
│   └── subtitler_benchmark.rs
├── tests/                  # 集成测试
│   ├── trusted.rs          # CLI 与跨格式策略
│   ├── conversion_evidence.rs # 源文本和目标内容核对
│   ├── document_conversion.rs # 文档保真
│   ├── broadcast_conversion.rs # 广播格式损失
│   ├── qc_report.rs        # QC 边界与确定性
│   ├── fixtures/sync/      # 对轴基准
│   ├── integration.rs      #   端到端流程
│   ├── cross_format.rs     #   跨格式转换测试
│   ├── arch_unification.rs #   架构统一性
│   ├── cleanup_batch.rs    #   清理批处理
│   ├── error_assertions.rs #   错误类型 Display 测试
│   ├── pipeline_integration.rs # Pipeline + Builder 集成（v2.0+）
│   ├── streaming_tests.rs  #   流式解析测试
│   ├── cli_binary_format.rs #   CLI 二进制格式处理（v2.1+）
│   └── proptest.rs         #   属性测试
│
├── docs/                   # 内部设计与分析文档
│   ├── CODE_WIKI.md        #   ★ 本文件
│   ├── superpowers/        #   brainstorming/writing-plans 产出（v2.0+）
│   │   ├── specs/          #     设计 spec（路线图、2.1 等）
│   │   └── plans/          #     实施 plan（2.0.1 hotfix、2.1 等）
│   └── ...
└── .github/workflows/      # CI: rust.yml + release.yml (cargo-dist)
```

---

## 4. 核心数据模型

### 4.1 `Subtitle` — 单条字幕

定义于 [model/subtitle.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/model/subtitle.rs)。

```rust
pub struct Subtitle {
  pub index: Option<usize>,            // 字幕序号
  pub start: u64,                      // 起始时间（毫秒）
  pub end: u64,                        // 结束时间（毫秒）
  pub text: String,                    // 纯文本（已剥离标签）
  pub settings: Option<String>,        // VTT cue 设置
  pub text_parts: SmallVec<[TextPart; 4]>, // 富文本结构化分段
  pub style: Option<String>,           // ASS/SSA 样式名
  pub actor: Option<String>,           // ASS/SSA 说话人
  pub is_comment: bool,                // ASS Comment 行
}
```

**设计要点**:
- 时间一律用**毫秒** (`u64`)，不是秒。
- `text_parts` 用 `SmallVec<[TextPart; 4]>`：大多数字幕 ≤4 个样式段，可栈分配避免堆开销。
- 提供 builder 风格的 `with_index` / `with_style` / `with_settings`。

### 4.2 `TextPart` — 富文本片段

```rust
pub struct TextPart {
  pub text: String,
  format: TextFormat,        // bitflags: BOLD | ITALIC | UNDERLINE
  pub color: Option<String>, // 颜色（来自 <font color=...>）
  pub voice: Option<String>, // VTT 说话人（<v Alice>）
}
```

`TextFormat` 使用 `bitflags` 宏定义，把 bold/italic/underline 压缩进一个 `u8`，每个 `TextPart` 节省 2~7 字节内存。提供 `bold()` / `set_bold()` 等访问器保持 API 兼容。

### 4.3 `SubtitleFile` — 字幕文件（多态枚举）

```rust
pub enum SubtitleFile {
  Srt(Vec<Subtitle>),
  Vtt { header: Option<String>, subtitles: Vec<Subtitle> },
  Ass(AssData),
  Ssa(AssData),
  MicroDvd { fps: f64, subtitles: Vec<Subtitle> },
  SubViewer { header: Option<String>, subtitles: Vec<Subtitle> },
  Ttml { header: Option<String>, subtitles: Vec<Subtitle> },
  Sbv(Vec<Subtitle>),
  Lrc(Vec<Subtitle>),
  Sami(SamiData),
  Mpl2(Vec<Subtitle>),
  Scc(SccData),
  EbuStl(Box<EbuStlData>),  // 体积大，用 Box
}
```

每个变体在编译期由对应 feature flag 控制 (`#[cfg(feature = "srt")]` 等)。EBU STL 因含 1024 字节 GSI 块，使用 `Box` 减小枚举体积。

### 4.4 `SubtitleFormat` trait — 统一操作接口

定义于 [model/trait.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/model/trait.rs)。

```rust
pub trait SubtitleFormat: Debug + Clone + Send + Sync {
  // 必须 实现（每格式变体各自实现）
  fn subtitles(&self) -> &[Subtitle];
  fn subtitles_mut(&mut self) -> &mut Vec<Subtitle>;
  fn format(&self) -> Format;
  fn to_string_with_format(&self, format: &Format) -> String;

  // 默认实现 —— 所有格式免费获得
  fn to_string(&self) -> String;
  fn shift_all(&mut self, offset_ms: i64);
  fn map<F: FnMut(&mut Subtitle)>(self, f: F) -> Self;
  fn filter<F: FnMut(&Subtitle) -> bool>(self, f: F) -> Self;
  fn sort(&mut self);
  fn validate(&self) -> Vec<ValidationIssue>;
  fn validate_extended(&self, max_chars, max_gap_ms, max_cps) -> Vec<ValidationIssue>;
  fn merge_adjacent(&mut self, max_gap_ms: u64);
  fn remove_overlaps(&mut self);
  fn enforce_min_duration(&mut self, min_ms: u64);
  fn enforce_max_duration(&mut self, max_ms: u64);
  fn auto_extend_for_cps(&mut self, max_cps: f64);
  fn extract_range(&self, start_ms: u64, end_ms: u64) -> Vec<Subtitle>;
  fn split_long(&mut self, max_chars: usize);
  fn transform_framerate(&mut self, in_fps: f64, out_fps: f64);
}
```

**这是整个库的关键抽象**: 编辑/校验逻辑只写一次，13 种格式全部复用。这是通过 trait 默认方法 + `subtitles()` / `subtitles_mut()` 两个必需访问器实现的。

> ⚠ 使用时需 `use subtitler::SubtitleFormat;` 把 trait 方法引入作用域。

### 4.5 `Format` 枚举

```rust
pub enum Format { Srt, Vtt, Ass, Ssa, MicroDvd, SubViewer,
                  Ttml, Sbv, Lrc, Sami, Mpl2, Scc, EbuStl }
```

用于格式检测和转换的目标指定。

### 4.6 `ValidationIssue` — 校验问题

```rust
pub enum ValidationIssue {
  Overlap { index_a, index_b, end_a, start_b },
  NegativeDuration { index, start, end },
  ZeroDuration { index, time },
  DecreasingStartTime { index, prev_start, curr_start },
  TooLongGap { index, prev_end, curr_start, gap_ms },
  TextTooLong { index, chars, max_chars },
  CpsTooHigh { index, cps, max_cps },
}
```

每个变体携带结构化上下文，`.description()` 方法返回人类可读字符串。

### 4.7 辅助类型

| 类型 | 说明 |
|------|------|
| `AssStyle` | ASS/SSA 样式定义（23 字段） |
| `AssData` | `Ass` / `Ssa` 变体共享：`info` + `styles` + `subtitles` |
| `Timestamp` | `{ start, end, settings }` 三元组 |
| `WritePolicy` | `Overwrite` / `RefuseIfExists` / `Append` |
| `ParseConfig` | 解析行为配置（builder API） |
| `SubtitleFileBuilder` | 流式构建 `SubtitleFile` |
| `StreamingParser` trait | 流式解析器统一接口 |

---

## 5. 模块职责详解

### 5.1 [lib.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/lib.rs) — 库根

**职责**: 模块声明 + 高层 API + 格式自动路由。

**核心函数**:
- `detect_format(&[u8]) -> Option<Format>` — 顺序尝试每个启用格式模块的 `detect_format`。
- `parse_bytes(&[u8]) -> Result<SubtitleFile>` — 自动检测 + 解析。
- `parse_bytes_as(&[u8], Format) -> Result<SubtitleFile>` — 按指定格式解析。
- `parse_file(path)` / `parse_url(url)` / `parse_url_with(url, client)` — 异步 I/O 入口（`http` feature 控制 URL 支持）。

### 5.2 [model/](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/model) — 数据模型中心（v2.0 拆分为子模块）

**职责**: 定义全部核心类型 + `SubtitleFormat` trait 默认实现 + `SubtitleFileBuilder` + `ParseConfig` + `StreamingParser` trait + 帧转换工具。

v2.0 起拆分为 9 个子模块：

| 子模块 | 内容 |
|--------|------|
| `format.rs` | `Format` 枚举、`SubtitleFile` 枚举、`SubtitleFormat` trait impl |
| `subtitle.rs` | `Subtitle`、`TextPart`、`TextFormat` bitflags |
| `trait.rs` | `SubtitleFormat` trait 定义 + 18 个默认方法（编辑/校验/拆分/帧率转换） |
| `types.rs` | `AssData`、`AssStyle`、`Timestamp`、`WritePolicy` |
| `builder.rs` | `SubtitleFileBuilder`、`ParseConfig` |
| `streaming.rs` | `StreamingParser` trait |
| `convert.rs` | `ms_to_frames`/`frames_to_ms`、`parse_ass_color`、`split_text_chunks` |
| `validation.rs` | `ValidationIssue` 枚举 |
| `mod.rs` | re-exports + 通用测试 |

**关键自由函数** (`model::convert`):
- `ms_to_frames(ms, fps) -> u64`
- `frames_to_ms(frames, fps) -> u64`
- `parse_ass_color(str) -> (r, g, b, a)`
- `format_ass_color(r, g, b, a) -> String`

### 5.3 格式模块（13 个）

每个格式模块 (`srt.rs`, `vtt.rs`, ...) 遵循**统一的对外 API 模式**:

| 函数 | 说明 |
|------|------|
| `parse_content(&str) -> AnyResult<...>` | 同步从字符串解析（核心） |
| `parse_bytes(&[u8]) -> AnyResult<...>` | 从字节解析（自动解码） |
| `parse_file(path)` | 异步从文件解析 |
| `parse_url(url)` | 异步从 URL 解析（需 `http`） |
| `to_string(&[Subtitle], ...) -> String` | 序列化为字符串 |
| `generate(&[Subtitle], path, policy)` | 异步写入文件 |
| `write_stream(&[Subtitle], &mut W)` | 异步流式写入 |
| `detect_format(&[u8]) -> Option<Format>` | 格式签名检测 |
| `parse_stream(content) -> impl Iterator` | 流式解析器（部分格式） |

**返回类型差异**:
- 简单格式（SRT/VTT/SBV/LRC/MPL2）: 返回 `Vec<Subtitle>`。
- 富格式（ASS/SAMI/SCC/EBU STL/MicroDVD/SubViewer/TTML）: 返回 `SubtitleFile` 或自定义数据结构，保留 header/styles/fps 等元信息。

**特殊实现**:
- `ass.rs` 同时处理 ASS 和 SSA（共用 `AssData`，仅 `format()` tag 不同）。
- `ttml.rs` 是唯一依赖 `quick-xml` 的模块（XML 解析）。
- `ebu_stl.rs` 是唯一的二进制格式（GSI 1024 字节 + TTI 128 字节块）。
- `scc.rs` 实现 CEA-608 字符集与 SMPTE timecode。

### 5.4 [utils.rs](file:////Users/mankong/volumes/code/subtitle-rs/subtitler/src/utils.rs) — 时间戳工具

**关键函数**:
- `parse_timestamp(ts) -> AnyResult<u64>` — 高速手动解析 `hh:mm:ss[,.]mmm`，失败时回退到正则。支持 SRT/VTT 单/双位小时。
- `parse_timestamps(line)` — 解析 `start --> end [settings]` 行，返回 `Timestamp`。
- `format_timestamp(ms, options)` — 格式化为 SRT (`,`) 或 WebVTT (`.`) 分隔符。
- `pad_left(value, length)` — 零填充。

### 5.5 [config.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/config.rs) — 共享正则常量

仅 2 行：`RE_TIMESTAMP` 和 `RE_TIMESTAMPS` 字符串常量，被 `utils.rs` 编译为 `LazyLock<Regex>`。

### 5.6 [encoding.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/encoding.rs) — 编码处理

**函数**:
- `detect_encoding(&[u8]) -> &'static str` — 检测顺序: BOM(UTF-8/16) → UTF-8 验证 → chardetng 启发式。
- `decode_to_string(&[u8]) -> AnyResult<String>` — 检测 + 解码，支持 UTF-8/UTF-16BE/UTF-16LE 及通过 `encoding_rs` 解码 GBK/Shift_JIS/Big5 等。
- `try_decode_for_detection(&[u8]) -> Option<String>` — 用于格式检测，永不返回 Err。

### 5.7 [error.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/error.rs) — 错误类型

提供两层错误:
- `ParseError`: 高层 API 错误（`UnknownFormat` / `Unsupported(Format)` / `Anyhow` / `Decode` / `Io` / `Http`）。
- `SubtitleError`: 细粒度解析错误（`InvalidTimestamp` / `UnexpectedLine` / `InvalidUtf8` / `Io`）。

通过 `thiserror` 自动实现 `Display` + `From` 转换，可与现有 `AnyResult` 互操作。

### 5.8 [normalize.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/normalize.rs) — 文本规范化

| 函数 | 作用 |
|------|------|
| `normalize_whitespace` | 折叠多空格、去尾空格、限制连续换行 |
| `normalize_quotes` | 智能引号 → ASCII |
| `normalize_punctuation` | 修标点前空格、折叠重复标点、合并省略号 |
| `fix_ocr_errors` | 修正常见 OCR 错误（`rn→m`, `l→1`, `O→0`） |
| `strip_hearing_impaired` | 移除听障标签 `(LAUGHS)` / `[APPLAUSE]` / `♪` / 说话人标签 |
| `optimize_line_breaks` | 在自然边界智能断行 |
| `normalize_text` / `normalize_subtitle` | 组合规范化 |
| `remove_other_language_chars` | 21 语种字符过滤（只滤字母，保留标点/emoji）|
| `filter_language` | 语言码（en/zh/ja/ko/ar/he）薄包装；v2.4.0 起不再误删标点 |
| `merge_short_lines` | 相邻短行合并（≤ max_chars）|
| `remove_all_newlines` | 所有换行替换为空格并折叠 |
| `replace_newlines` | 换行替换为自定义分隔符 |
| `fix_opening_hyphen_spacing` | 对话破折号补空格（`-Hello` → `- Hello`）|
| `normalize_all_caps` | 全大写 cue → 句子大小写（启发式，实验）|
| `remove_text_between` | 删除 open…close 区间（含标记，非贪婪）|

### 5.9 [quality.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/quality.rs) — 质量分析

- `SubtitleQuality`: 单条字幕指标（CPS、WPM、字数、问题列表等）。
- `QualityReport`: 文件级汇总（总数、平均 CPS/WPM、问题总数）。
- `generate_report(subs, max_chars, max_gap, max_cps)` — 生成报告。
- `Translator` trait + `DummyTranslator` — 翻译服务抽象（可对接任何翻译 API）。

### 5.10 [main.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/main.rs) + [cli.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/cli.rs) — CLI

- `cli.rs`: 用 `clap` derive 定义 `Cli` / `Commands` 枚举 / 各子命令的 `*Args` 结构体 / `Format` 枚举（含 `from_ext` 扩展名映射）。
- `main.rs`: `#[tokio::main]` 入口，dispatch 到 10 个命令处理函数：`cmd_parse` / `cmd_convert` / `cmd_validate` / `cmd_edit` / `cmd_info` / `cmd_detect` / `cmd_quality` / `cmd_normalize` / `cmd_shift` / `cmd_pipeline`（v2.0+）。

**辅助函数**:
- `read_input(input)` — 支持 `-` (stdin) / `http(s)://` / 本地路径，返回 `(bytes, ext_hint)`。
- `resolve_format(data, hint)` — hint 优先，否则调用 `detect_format`。
- `resolve_output_format(output, hint)` — hint 优先，否则从扩展名推断。
- `parse_to_file(data, format)` — 异步解析分发；**EBU STL 分支早返回**，跳过 `decode_to_string`（v2.1 修复二进制误解码 bug）。
- `cmd_parse_text(data, format)` — 12 个文本格式的解析 helper（v2.1 重构，避免在两处重复 match）。

### 5.11 [pipeline.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/pipeline.rs) — Pipeline + Builder DSL（v2.0+）

**`SubtitleBuilder`** — 链式 builder 包装 `SubtitleFile`：
```rust
let file = SubtitleBuilder::from(file)
  .sort()
  .shift(500)
  .split_long(42)
  .merge_adjacent(200)
  .build();
```

**`Pipeline`** — 声明式变换管道，支持 JSON 序列化（可从配置文件加载）：
```rust
let pipeline = Pipeline::new()
  .sort()
  .shift(500)
  .split_long(42);
let result = pipeline.apply(file)?;
```

**`PipelineOp` 枚举** 10 个变体：`Sort`、`Shift`、`MergeAdjacent`、`SplitLong`、`TransformFps`、`RemoveOverlaps`、`EnforceMinDuration`、`EnforceMaxDuration`、`AutoExtendCps`、`FilterEmpty`。

CLI 入口：`subtitler pipeline input.srt output.vtt --config ops.json`。

### 5.12 [wasm.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/wasm.rs) — WASM 浏览器绑定（v2.0+）

`#[cfg(target_arch = "wasm32")]` 下编译，暴露 6 个 `#[wasm_bindgen]` 函数：
- `parse_subtitles(content) -> SubtitlerResult`
- `convert_format(content, target_format) -> SubtitlerResult`
- `validate_subtitles(content) -> JsValue`（JSON）
- `detect(content) -> String`
- `get_info(content) -> JsValue`（JSON）
- `normalize_text(content) -> String`

`SubtitlerResult` 结构含 `subtitle_count`/`format`/`output`/`error`/`is_ok`。

浏览器 demo 在 `examples/wasm/`（`index.html` 拖拽式）。**注意**：WASM 函数当前 0 测试覆盖（路线图 2.3 修）。


### 5.13 [shotlist.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/shotlist.rs) — EDL 切点解析（shot-change 批次）

| 项 | 内容 |
|------|------|
| `parse_edl_cuts(bytes, fps)` | 从 CMX3600 EDL 提取排序去重的切点（ms）；取每个事件的 record in/out 时码 |
| `SubtitleFormat::apply_shot_changes` | trim 规则：cue 须在切点前 ≥N 帧 / 后 ≥M 帧结束/开始；跨切保留较长侧；完全落入守卫区的 cue 不动 |
| `PipelineOp::ApplyShotChanges` | serde 化，`edit --shot-changes <edl> --fps 25` |

### 5.14 [guidelines.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/src/guidelines.rs) — 广播机构规范预设（QC 批次）

| 项 | 内容 |
|------|------|
| `Guideline` | 规范参数包：每行字符数 / 行数 / 最短最长时长 / 最小间隙 / CPS；`0` = 该项不检查 |
| `GuidelinePreset` | Netflix（42/2 行/833–7000ms/2 帧/20 CPS）、BBC（37/17 CPS）、TED（42/21 CPS/1–7s）、ARD-ORF-SRF-ZDF（37/15 CPS/1–4s）、Channel4（38/19 CPS）；数值逐条对照各机构官方 Style Guide |
| `validate(subs, guideline)` | 按规范检查（每行字符数按**行**计、间隙检查跳过重叠对）|
| `SubtitleFormat::validate_guideline` | `validate()` 结构性检查 + 规范检查一键组合 |
| `ValidationIssue` 新变体 | `TooShortDuration` / `TooLongDuration` / `TooShortGap` / `LineCountExceeded` |
| CLI | `subtitler validate --guideline netflix\|bbc\|ted\|ard\|channel4`（替代 --max-* 阈值）|
---

### 5.15 可信转换与 QC

`conversion::capabilities` 提供[格式能力表](CAPABILITIES.md)。`convert_with_report` 接收源字节和格式，返回目标字节和[结构化报告](CONVERSION_REPORT.md)。`qc::evaluate` 只读检查逐行字数、时间间隔和切点守卫区，保留原始下标。[对轴基准](SYNC_BASELINE.md)使用六组合成数据。

## 6. 关键类与函数说明

### 6.1 高层入口（最常用）

```rust
// 自动检测格式并解析（最常用）
subtitler::parse_bytes(&data)?           // 同步
subtitler::parse_file("a.srt").await?    // 异步，自动检测
subtitler::parse_url("https://...").await?  // 需 http feature

// 指定格式解析
subtitler::parse_bytes_as(&data, Format::Vtt)?
```

### 6.2 Subtitle 关键方法

| 方法 | 签名 | 说明 |
|------|------|------|
| `new` | `(start, end, &str) -> Self` | 构造 |
| `shift` | `(&mut self, offset_ms: i64)` | 时间偏移，负值钳为 0 |
| `duration_ms` | `() -> u64` | `end - start`（饱和减） |
| `chars_per_second` | `() -> f64` | 用 `plaintext()`，不含标签 |
| `reading_speed_wpm` | `() -> f64` | 字/分钟 |
| `is_empty` | `() -> bool` | 文本是否仅空白 |
| `strip_tags` | `(&mut self)` | 原地移除 HTML/ASS 标签 |
| `plaintext` | `() -> String` | 去标签 + ASS 转义转换，有快速路径 |

### 6.3 SubtitleFormat trait 方法（通过 `&mut SubtitleFile` 调用）

```rust
file.sort();
file.shift_all(500);
file.merge_adjacent(300);
file.split_long(42);
file.remove_overlaps();
file.transform_framerate(23.976, 25.0);
file.validate();
file.validate_extended(42, 5000, 25.0);
file.auto_extend_for_cps(25.0);
file.extract_range(1000, 5000);
file.map(|s| { s.shift(100); });
file.filter(|s| !s.is_empty());
let s: String = file.to_string();                    // 原格式输出
let s: String = file.to_string_with_format(&Format::Vtt); // 转换格式输出
```

### 6.4 SubtitleFileBuilder（流式构建）

```rust
use subtitler::model::{SubtitleFileBuilder, Subtitle, Format};

let file = SubtitleFileBuilder::new(Format::Srt)
  .add_subtitle(Subtitle::new(0, 5000, "Hello"))
  .add_subtitle(Subtitle::new(6000, 10000, "World"))
  .build()
  .unwrap();
```

支持 `with_fps` / `with_header` / `add_style` / `add_styles` / `add_subtitles`。MicroDVD 必须传 `fps`，否则 `build()` 返回 `None`。

### 6.5 流式解析

```rust
use subtitler::model::StreamingParser;

let mut parser = subtitler::srt::parse_stream(content);
while let Some(result) = parser.next() {
  let sub = result?;
  // 处理单条
}
// 或一次性收集
let all = parser.collect_all()?;
```

支持流式解析的格式: SRT、VTT、ASS、MicroDVD、SubViewer、SBV、LRC、SAMI、MPL2、SCC。（TTML / EBU STL 因 XML/二进制结构限制为同步整体解析。）

---

## 7. 依赖关系

### 7.1 运行时依赖

| 依赖 | 版本 | 用途 | 可选 |
|------|------|------|------|
| `anyhow` | 1 | 错误处理（`AnyResult`） | 否 |
| `bitflags` | 2 | `TextFormat` 位标志 | 否 |
| `chardetng` | 1 | 编码启发式检测 | 否 |
| `clap` | 4 | CLI 参数解析（derive） | 否 |
| `encoding_rs` | 0.8 | 多编码解码（GBK/JIS/Big5） | 否 |
| `quick-xml` | 0.42 | TTML XML 解析 | ✅ (ttml) |
| `regex` | 1 | 时间戳/标签/规范化正则 | 否 |
| `reqwest` | 0.13 | HTTP 客户端（rustls） | ✅ (http) |
| `serde` | 1 | 序列化（derive） | 否 |
| `serde_json` | 1 | JSON 输出 | 否 |
| `smallvec` | 1 | `SmallVec<[TextPart; 4]>` | 否 |
| `thiserror` | 2 | 错误类型 derive | 否 |
| `tokio` | 1 | 异步运行时（fs/io-util/rt/macros） | 否 |
| `tracing` | 0.1 | 日志门面 | 否 |
| `tracing-subscriber` | 0.3 | 日志订阅器 | 否 |

### 7.2 开发依赖

| 依赖 | 版本 | 用途 |
|------|------|------|
| `criterion` | 0.8 | 性能基准（`benches/`） |
| `proptest` | 1.5 | 属性测试（`tests/proptest.rs`） |

### 7.3 内部模块依赖图

```
            ┌──────────┐
            │  lib.rs  │ ───── re-exports ──────┐
            └────┬─────┘                        │
                 │ mod                          ▼
   ┌─────────────┼─────────────────────────┐  model types
   │   │   │   │   │   │   │   │   │   │   │
  srt vtt ass ... (13 格式)               error types
   │   │   │                             encoding
   └─┬─┴───┴─── 都依赖 ──→  model  ←──── utils
                                           │
                                          config (共享正则)
```

- **所有格式模块** 都 `use crate::model::{...}` 和 `use crate::utils::{...}`。
- **格式模块之间不互相依赖**（保持独立可裁剪）。
- **CLI 依赖库层** 通过 `use subtitler::{...}`。

---

## 8. Feature Flags

在 [Cargo.toml](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/Cargo.toml#L61-L77) 定义:

```toml
[features]
default = ["cli", "srt", "vtt", "ass", "ssa", "microdvd", "subviewer",
           "ttml", "sbv", "lrc", "sami", "mpl2", "scc", "ebu_stl",
           "dfxp", "itt", "spruce", "whisper", "http"]
```

| Feature | 启用内容 | 额外依赖 |
|---------|----------|----------|
| `cli` | CLI 二进制（`[[bin]] required-features`） | `clap`、`tracing-subscriber` |
| `srt` / `vtt` / `ass` / `ssa` / `microdvd` / `subviewer` / `sbv` / `lrc` / `sami` / `mpl2` / `scc` / `ebu_stl` | 对应格式模块 + `Format`/`SubtitleFile` 变体 | 无 |
| `ttml` | TTML 模块 | `quick-xml` |
| `dfxp` / `whisper` | DFXP / Whisper JSON 模块 | 无（serde 已有） |
| `itt` | iTunes Timed Text（复用 TTML 模块） | 无 |
| `spruce` | Spruce STL 模块 | 无 |
| `http` | `parse_url` / `parse_url_with` | `reqwest` |

**精简编译**:

```toml
[dependencies]
subtitler = { version = "1.4", default-features = false, features = ["srt", "vtt"] }
```

每个 feature 通过 `#[cfg(feature = "xxx")]` 控制模块声明、`Format` 枚举变体、`SubtitleFile` 枚举变体、所有 `match` 分支，确保未启用的格式完全从编译产物中移除。

---

## 9. 构建与运行

### 9.1 环境要求

- Rust 1.86+（Edition 2024）
- 单 crate 仓库，所有 `cargo` 命令在 [subtitler/](file:///Users/mankong/volumes/code/subtitle-rs/subtitler) 目录下执行。

### 9.2 常用命令

```sh
# 构建
cargo build --verbose

# 构建 CLI 二进制（release 优化）
cargo build --release

# 运行测试（全部目标）
cargo test --all-targets

# 格式检查（2 空格缩进，见 rustfmt.toml）
cargo fmt -- --check

# Lint（警告视为错误）
cargo clippy -- -D warnings

# 运行 CLI
cargo run -- parse examples/example.srt
cargo run -- convert examples/example.srt output.vtt

# 运行指定 example（HTTP example 需显式启用 feature）
cargo run --example parse-srt-file
cargo run --example parse-srt-http --features="http"

# 性能基准
cargo bench

# 精简构建（关闭非必需格式）
cargo build --no-default-features --features "srt,vtt"
```

### 9.3 Release Profile

[Cargo.toml](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/Cargo.toml#L79-L84) 配置了体积优化:

```toml
[profile.release]
codegen-units = 1   # 单 CGU，更好优化
lto = true           # 全 LTO
opt-level = "z"      # 体积优先
panic = "abort"      # 不生成 unwind 表
strip = true         # 去 symbol
```

---

## 10. CLI 使用手册

### 10.1 `parse` — 解析并展示

```sh
subtitler parse movie.srt                  # 终端展示
subtitler parse movie.vtt --json           # JSON 输出
subtitler parse https://example.com/a.srt  # 从 URL
cat movie.srt | subtitler parse -          # 从 stdin
subtitler parse data.txt --format srt      # 强制格式
```

### 10.2 `convert` — 格式转换

```sh
subtitler capabilities --json
subtitler convert input.vtt --to srt --dry-run --strict --json
subtitler validate input.srt --qc --guideline netflix --json
```

```sh
subtitler convert input.srt output.vtt                    # 自动检测+推断
subtitler convert input.srt output.ass --from srt --to ass
subtitler convert input.srt output.vtt --shift -500       # 同时偏移
subtitler convert input.srt -                              # 输出到 stdout
```

### 10.3 `validate` — 校验

```sh
subtitler validate movie.srt                              # 基础时序校验
subtitler validate movie.srt --max-chars 42 --max-gap 5000 --max-cps 25
subtitler validate movie.srt --basic                      # 仅时序，不查文本
subtitler validate movie.srt --json
```

退出码: 有问题时返回 `1`。

### 10.4 `edit` — 编辑变换

```sh
subtitler edit input.srt --output output.srt --sort
subtitler edit input.srt --output output.srt --shift 500
subtitler edit input.srt --output output.srt --merge 300
subtitler edit input.srt --output output.srt --split 42
subtitler edit input.srt --output output.vtt --sort --shift -300 --merge 100  # 组合
subtitler edit input.srt --output output.srt --transform-fps 23.976 25.0
```

至少需要一个操作，否则报错。

### 10.5 `info` — 文件统计

```sh
subtitler info movie.srt
```

输出格式、条数、时长范围、平均/最小/最大时长、总字数、最大 CPS、时序问题数。

### 10.6 `detect` — 检测格式

```sh
subtitler detect unknown.sub   # 输出: srt / vtt / ass / ...
```

### 10.7 `quality` — 质量报告

```sh
subtitler quality movie.srt [--json] [--max-chars N] [--max-gap MS] [--max-cps N]
```

### 10.8 `normalize` — 文本规范化

```sh
subtitler normalize input.srt --output out.srt --all       # 全部规范化
subtitler normalize input.srt --output out.srt --strip-hi --fix-ocr --quotes --whitespace
```

### 10.9 `shift` — 时间偏移

```sh
subtitler shift input.srt --output out.srt 500             # 延迟 500ms
subtitler shift input.srt --output out.srt -- -200         # 提前 200ms
```

---

## 11. 库 API 使用指南

### 11.1 解析（推荐高层 API）

```rust
use subtitler::SubtitleFormat; // 必须 import 才能用 subtitles() / validate()

// 自动检测
let data = std::fs::read("subtitle.srt")?;
let file = subtitler::parse_bytes(&data)?;
println!("{} subtitles, format: {:?}", file.subtitles().len(), file.format());
```

### 11.2 按具体格式解析（低层）

```rust
use subtitler::srt;
let subs = srt::parse_content("1\n00:00:01,000 --> 00:00:03,500\nHi\n\n")?;
```

### 11.3 格式转换

```rust
use subtitler::{SubtitleFormat, model::Format};

let file = subtitler::parse_file("input.srt").await?;
let vtt_str = file.to_string_with_format(&Format::Vtt);
std::fs::write("output.vtt", vtt_str)?;
```

### 11.4 生成文件

```rust
use subtitler::model::Subtitle;
use subtitler::srt;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
  let subs = vec![
    Subtitle::new(1000, 3500, "Hello!"),
    Subtitle::new(4000, 6500, "World!"),
  ];
  srt::generate(&subs, "output.srt", None).await?;
  Ok(())
}
```

### 11.5 流式写入（大文件）

```rust
use subtitler::srt;
use tokio::io::AsyncWriteExt;

let mut file = tokio::fs::File::create("out.srt").await?;
srt::write_stream(&subs, &mut file).await?;
file.flush().await?;
```

### 11.6 编辑操作链

```rust
use subtitler::SubtitleFormat;

let mut file = subtitler::parse_file("in.srt").await?;
file.sort();
file.shift_all(-200);
file.merge_adjacent(300);
file.split_long(42);
file.remove_overlaps();
file.auto_extend_for_cps(25.0);
std::fs::write("out.srt", file.to_string())?;
```

---

## 12. Pipeline 与 Builder DSL（v2.0+）

详见 §5.11。核心 API：

```rust
use subtitler::pipeline::{Pipeline, SubtitleBuilder, PipelineOp};

// 链式 Builder
let file = SubtitleBuilder::from(file)
  .sort()
  .shift(500)
  .transform_fps(23.976, 25.0)
  .build();

// 声明式 Pipeline（可序列化）
let pipeline = Pipeline::new().sort().shift(500).split_long(42);
let json = serde_json::to_string_pretty(&pipeline)?;   // 序列化
let parsed: Pipeline = serde_json::from_str(&json)?;   // 反序列化
let result = pipeline.apply(file);
```

CLI 入口：`subtitler pipeline input.srt output.vtt --config ops.json`，配置 JSON 形如：
```json
{"operations":[{"op":"Sort"},{"op":"Shift","offset_ms":500}]}
```

`Pipeline::apply` 串行执行所有 op；每个 op 对应 `SubtitleFormat` trait 的一个方法。

---

## 13. WASM 集成（v2.0+）

库自 v2.0 起编译到 `wasm32-unknown-unknown`。`tokio`/`reqwest` 通过 `cfg(not(target_arch = "wasm32"))` 隔离。`src/wasm.rs` 暴露 6 个 `#[wasm_bindgen]` 函数（详见 §5.12）。

构建：
```bash
wasm-pack build --target web
# 产物在 pkg/，含 .wasm + .js + .d.ts
```

浏览器使用：
```javascript
import init, { parse_subtitles, detect } from './pkg/subtitler.js';
await init();
const result = parse_subtitles(srtContent);
console.log(result.subtitle_count, result.format, result.output);
```

`examples/wasm/` 含 `index.html` 拖拽式 demo。

> ⚠ **当前限制**：WASM 函数 0 测试覆盖，CI 未跑 `wasm-pack test`。路线图 2.3 补齐。

---

## 14. 测试体系

### 14.1 测试分布（v2.15.1 快照）

- **单元测试**: 各 `src/*.rs` 的 `#[cfg(test)] mod tests`（共 368 个）。
- **集成测试**: [tests/](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests) 目录（共 232 个，含 v2.14 conformance fixture）
  - 可信转换和 QC 新增 46 项，分布在 trusted、conversion_evidence、document_conversion、broadcast_conversion、qc_report。
  - [integration.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/integration.rs) — 端到端流程（74 tests）
  - [cross_format_matrix.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/cross_format_matrix.rs) — 跨格式矩阵（23 tests）
  - [pipeline_integration.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/pipeline_integration.rs) — Pipeline + Builder（16 tests，v2.0+）
  - [streaming_tests.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/streaming_tests.rs) — 流式解析（16 tests）
  - [arch_unification.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/arch_unification.rs) — 架构统一性（12 tests）
  - [error_assertions.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/error_assertions.rs) — 错误类型 Display（12 tests）
  - [api_surface.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/api_surface.rs) — API 表面（5 tests）
  - [cleanup_batch.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/cleanup_batch.rs) — 清理批处理（6 tests）
  - [cross_format.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/cross_format.rs) — 跨格式转换（6 tests）
  - [proptest.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/proptest.rs) — 属性测试（6 tests）
  - [ssa_round_trip.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/ssa_round_trip.rs) — SSA v4.00 golden（4 tests，v2.11+）
  - [cli_binary_format.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/tests/cli_binary_format.rs) — CLI 二进制处理（2 tests）
- **总测试数**: **600**（v2.2 时 293 → v2.9 时 488 → v2.10 时 492 → v2.11 时 501 → v2.12 时 519 → v2.13 时 528 → v2.14 时 551 → v2.15 时 597 → v2.15.1 时 600；integration.rs 运行时更多，含参数化）。

### 14.2 运行

```sh
cargo test --verbose           # 全部
cargo test --all-targets       # 含 benches/examples/tests
cargo test --test cross_format # 单个集成测试
cargo test -- --nocapture      # 显示 println! 输出
```

### 14.3 验证门禁（每个改动必须全过）

```bash
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings   # 必须 --all-targets（见 AGENTS.md §3.1）
cargo test --all-targets                     # 测试数不能减少
cargo build --no-default-features --features srt  # 最小构建
cargo build --examples                       # 示例仍工作
```

### 14.4 基准测试

[benches/subtitler_benchmark.rs](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/benches/subtitler_benchmark.rs) 使用 `criterion`，通过 `cargo bench` 运行。覆盖 SRT/VTT/ASS parse + stringify + detect + model ops + regex hotspots + 10k 字幕 throughput。

> ⚠ **当前限制**：benches 不在 CI 跑、缺 9 个格式/streaming/WASM/Pipeline benchmark。路线图 2.3 补齐。

### 14.5 已知测试盲区（路线图 2.3 补）

- ~~WASM 函数（`src/wasm.rs`）零覆盖~~ v2.11 已覆盖（7 个 wasm-bindgen 测试 + CI wasm-test job）。
- ~~SSA round-trip 无~~ v2.11 已补（tests/ssa_round_trip.rs，含 Format: 行差异）。
- chardetng 编码回退路径零测试（Shift_JIS/GBK/Big5/Windows-1252 fixture）。
- 错误路径：`SubtitleError::Xml`/`InvalidFrame` + `ParseError::Http/Io/Decode/Anyhow/Unsupported` 多数未触发。
- ~~proptest 仅 ASCII~~ v2.11 已扩展（Latin-1/组合附加符/CJK/片假名/韩文/RTL/emoji；标签类 `& < >` 仍排除，见策略注释）。

---

## 15. CI 与发布

### 15.1 CI 流程 ([.github/workflows/rust.yml](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/.github/workflows/rust.yml))

4 个并行 job：
1. `fmt` — `cargo fmt -- --check`
2. `clippy` — `cargo clippy --all-targets -- -D warnings`
3. `test` — feature 矩阵（default + `--no-default-features --features srt`）×（`cargo build --verbose` + `cargo test --verbose`）
4. `examples` — `cargo build --examples --verbose`

> ⚠ **当前缺口**（路线图 2.3 补）：
> - 不测 WASM build（`wasm-pack` / `cargo build --target wasm32-unknown-unknown`）。
> - 不测 MSRV（rust-version = 1.86，CI 用 stable）。
> - clippy 只跑 default features，`--no-default-features` 路径的 `#[cfg]` 代码未被 lint。

### 15.2 发布流程 ([.github/workflows/release.yml](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/.github/workflows/release.yml))

使用 **cargo-dist** 自动化，由 git tag 触发:

1. 打 annotated tag（如 `v2.1.0`，**不要用 lightweight tag**）。
2. cargo-dist workflow 构建 release artifact（用 `[profile.dist]` 配置）。
3. 自动创建 GitHub Release（含 `.tar.gz` 二进制）。
4. **crates.io 发布需手动**（详见 AGENTS.md §7.4 网络注意事项）。

### 15.3 版本规范

遵循 [Semantic Versioning](https://semver.org/):

- `patch`（x.y.Z）：bug 修复、文档、零行为变更。
- `minor`（x.Y.0）：新增 API、minor breaking change（配 MIGRATION 说明）。**行为数值变更也算 minor**（如 v2.1 SCC drop-frame 修复让 NTSC 长视频时间码改变）。
- `major`（X.0.0）：重大架构 / 大量新 API 面。

记录于 [CHANGELOG.md](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/CHANGELOG.md)（newest-first）。**完整发布流程见 AGENTS.md §7**。

---

## 16. 路线图

现行路线图（Approved）: [docs/superpowers/specs/2026-12-15-post-2.13-roadmap-design.md](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/docs/superpowers/specs/2026-12-15-post-2.13-roadmap-design.md)。
v2.14 实施计划: [docs/superpowers/plans/2026-12-15-v2.14-depth-and-trust.md](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/docs/superpowers/plans/2026-12-15-v2.14-depth-and-trust.md)。
历史 spec: [2026-10-31 v3 ambition](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/docs/superpowers/specs/2026-10-31-v3-ambition-roadmap-design.md)、[2026-07-18 post-2.0](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/docs/superpowers/specs/2026-07-18-post-2.0-roadmap-design.md)。
gap analysis: [docs/subtitler-vs-editingtools-gap-analysis.md](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/docs/subtitler-vs-editingtools-gap-analysis.md)。

| 版本 | 状态 | 范围 |
|------|------|------|
| **2.0.1** | ✅ 已发布 | hotfix：clippy/CHANGELOG/README/Cargo.toml 文档对齐 |
| **2.1.0** | ✅ 已发布 | 6 项 P1 正确性修复（SCC drop-frame、EBU STL round-trip、UTF-16 BOM、CLI 二进制、split_long、main.rs unwrap）+ dependabot。13 新测试，总 286 |
| **2.2.0** | ✅ 已发布 | API 拉齐：13 格式补 generate/parse_stream/write_stream + TTML write_stream_async + header 保留。7 新测试，总 293 |
| **2.3.0** | ✅ 已发布 | 测试/CI 夯实：WASM 测试、cross-format 矩阵 23 对、proptest 扩展、chardetng fixture、CI WASM/MSRV/clippy-matrix/bench jobs。32 新测试，总 325 |
| **2.4.0** | ✅ 已发布 | gap analysis P1 收编：DFXP + Whisper JSON + 去重 PipelineOp + normalize 4 扩展。15 新测试，总 340 |
| **2.4.1** | ✅ 已发布 | 外部测试修复：SCC 文本解码 P1、DFXP namespace、SubViewer 检测、SBV 两行格式、iTT SMPTE。344 测试 |
| **2.6.x** | ✅ 已发布 | 代码质量优化：error 类型统一 + magic number 常量化 + MSRV 修复 + CI 修正。344 测试 |
| **2.7.0** | ✅ 已发布 | editingtools.io 差距收编：Guideline QC 预设 + min-gap/dedup/DF 时基/roll-up + 21 语种过滤 + normalize 扩展 + 词级合并 + iTT + Spruce STL（17 格式）。64 新测试，总 408 |
| **2.7.1** | ✅ 已发布 | 依赖漏洞刷新：cargo update 82 包（chacha20/rustls/quinn/aws-lc-rs 等）+ yoke-derive 0.8.2 MSRV 钉扎。408 测试 |
| **2.8.0** | ✅ 已发布 | Shot-change 规则：shotlist EDL 解析 + apply_shot_changes 守卫帧 trim + PipelineOp/CLI。9 新测试，总 417 |
| **2.9.0** | ✅ 已发布 | 社区 PR 收编（localcc，#2/#3/#4 → PR #5/#6/#7）：ASS `[Fonts]` 嵌入字体（uuencode 与 Aegisub/libass 逐字节对拍验证）+ StyleProps/TTML `<styling>` + CuePosition/`\pos`/`\an`/TTML layout + VTT 实体转义 + `[Fonts]` 白名单解析 + write_stream 管线一致性 + region id 防碰撞。71 新测试，总 488 |
| **2.14.0** | ✅ 已发布 | 规范深度与证据：VTT document/cue tree、ASS/TTML 文档保真、iTT/DFXP namespace、IMSC 校验扩充、WPT 选定 fixture + conformance CI。总 551 测试 |
| **2.15.0** | ✅ 已发布 | 可信转换与 QC。17 格式能力表、转换损失报告、strict 拒写、只读 QC 与六组对轴基准。总 597 测试 |
| **2.15.1** | ✅ 已发布 | hotfix：自动检测 YouTube 原生两行 SBV（时间戳行 + 文本行）。3 新测试，总 600 测试 |

**下一程：v2.16 广播文本与 profile → v3.0 平台与分发；zero-copy 后移 v3.1。见 `docs/superpowers/specs/2026-12-15-post-2.13-roadmap-design.md`。v2.14 计划见 `docs/superpowers/plans/2026-12-15-v2.14-depth-and-trust.md`。2026-10-31 spec 仅保留 2.11–2.13 历史。**

---

## 17. 设计决策与约定

### 17.1 时间单位

**全库统一使用毫秒 (`u64`)**，不是秒。这是 SRT/VTT 的原生精度，避免浮点误差。帧格式（MicroDVD/MPL2/SCC/EBU STL）通过 `ms_to_frames` / `frames_to_ms` 转换。

### 17.2 同步 vs 异步

- **解析核心是同步的** (`parse_content`) — 不做真实 I/O，零开销。
- **文件 / URL / 流式写入是异步的** (`parse_file` / `parse_url` / `generate` / `write_stream`) — 基于 `tokio`。
- TTML/EBU STL 的流式写入因 `quick-xml` / 二进制结构限制为同步。
- WASM target (`cfg(target_arch = "wasm32")`) 完全无异步 I/O —— `tokio`/`reqwest` 不编译。

### 17.3 写入策略

`generate()` 函数通过 `WritePolicy` 控制行为:
- `Overwrite`（默认）: `OpenOptions::write(true).truncate(true)`
- `RefuseIfExists`: 目标存在则报错
- `Append`: 追加

> ⚠ 默认覆写，不是追加。

### 17.4 编码处理

所有文本格式的 `parse_bytes` 入口都先经 `encoding::decode_to_string`，自动处理 BOM / UTF-16 / GBK / Shift_JIS / Big5 等。

> ⚠ **EBU STL 例外**（v2.1+）：`parse_to_file` / `cmd_parse` 对 EBU STL **跳过** `decode_to_string`，因为它是二进制格式，任意字节会让 chardetng 误判。详见 AGENTS.md §3.9。

### 17.5 富文本提取

SRT/VTT/ASS 解析时会:
1. 把标签内的文本拼接到 `text` 字段（纯文本）。
2. 同时把带样式的片段填入 `text_parts: SmallVec<[TextPart; 4]>`。

调用方可选择用 `text`（简单）或 `text_parts`（保留样式）。

### 17.6 性能优化点

- `LazyLock<Regex>` 全局缓存正则，避免重复编译。
- `parse_timestamp` 优先走手动字节扫描快速路径，正则仅作回退。
- `plaintext()` 检测无 `<`/`{`/`\\` 时直接 clone，跳过正则。
- `SmallVec` 减少 `TextPart` 堆分配。
- `bitflags` 把三个 bool 压成 1 字节。
- `generate()` 内部流式写入，不构造完整字符串。
- v2.1+ UTF-16 解码：跳过 2 字节 BOM 后再 `chunks_exact`，避免无效字符。

### 17.7 SCC drop-frame 时间码（v2.1+）

`src/scc.rs` 实现 SMPTE 12M-1-2014 §3.3 drop-frame 算法：
- 用标称帧率（30，NTSC）做帧计数。
- 每分钟丢 2 帧，每 10 分钟不丢。
- 用真实帧率（29.97）做 ms 转换。

**关键不变量**：`01:00:00;00` (drop) = **正好 3600000ms**（drop-frame 设计目的就是让显示时码与真实时间对齐）。非 drop-frame 的 `01:00:00:00` = 3603604ms（多 108 帧 ≈ 3.6s）。

### 17.8 代码风格

- **2 空格缩进**（[rustfmt.toml](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/rustfmt.toml)），非 Rust 默认 4 空格。
- `cargo clippy --all-targets -D warnings` 必须零警告（**注意 `--all-targets`**，见 AGENTS.md §3.1）。
- 错误优先用 `anyhow::Result`（别名 `AnyResult`），公共 API 边界可用 `thiserror` 类型化错误（`ParseError` / `SubtitleError`）。

### 17.9 CLI 入口

子命令：`parse` / `convert` / `validate` / `edit` / `info` / `detect` / `quality` / `normalize` / `shift` / `pipeline`（v2.0+）。

格式自动检测：**内容签名优先**，扩展名 / URL substring 作 hint。

### 17.10 ASS 嵌入字体与 `[Fonts]` 解析（v2.9+）

- **uuencode 采用 ASS 变体，不是经典 uuencode**：3 字节 → 4 字符、偏移 33、80 字符/行、按最后一组残余字符数推断尾部，**无 per-line 长度前缀**。依据是 Aegisub `libaegisub/ass/uuencode.cpp` 与 libass `ass.c decode_chars` 的一手实现（两者互相印证）；实现经 0..=400 全长度 × 双向 round-trip 逐字节对拍。
- **`[Fonts]` 段内 section 切换用已知头白名单**：libass 的 `process_line` 只在 `[Script Info]` / `[V4 Styles]` / `[V4+ Styles]` / `[Events]` / `[Fonts]`（大小写不敏感）时离开字体状态，其余任何行（含形如 `[...]` 的数据行——uuencode 字母表含 `[` `]`）都算字体数据。通用 `starts_with('[')` 判定会提前截断字体块。

- **SSA/ASS 解析由每段 `Format:` 行驱动（v2.11+）**：`[V4 Styles]` 的 18 字段序与 `[Events]` 的 Marked-first 布局按字段名映射（`TertiaryColour` → outline 槽位；SSA 的 0/1 bold 视为真；Text 允许含逗号——尾部定长字段从分割末尾取）。无 `Format:` 行时回退到 V4+ 固定正则。detect：`V4+ Styles` → Ass，纯 `V4 Styles` → Ssa（无 ssa feature 时为 Ass，与 parse 产物一致）。

- **锚点对轴是分段仿射、非分段常数（v2.12+）**：帧率漂移下常数偏移只能修准锚点起点、端点残差随距离增长；每段最小二乘 `offset(t) = a·t + b`（前缀和 O(1) SSE）让起点与端点同时收敛（验收：40-cue 4% 漂移 ±1ms vs alass 272ms）。`SyncSegment.slope` 以 ms/s 表达，`from_ms` 处 offset = a·from + b。

- **IMSC 1.1 校验是规范依据型检查（v2.13+）**：约束清单从 W3C Recommendation 原文提取（xml:lang 必需、media timebase、帧表达式需 ttp:frameRate、负长度仅 disparity/textShadow、textShadow ≤ 4、rh/rw 方向性），不是臆造规则；实现于 src/imsc.rs，validate --imsc 对 TTML 族文档生效（含 EBU-TT-D）。

### 17.11 TTML 发射一致性（v2.9+）

- `to_string` / `write_stream` / `write_stream_async` 三个入口跑同一条管线（输出过滤、`<styling>`/`<layout>` 发射、去重、定位 cue 去重叠），输出逐字节一致（有回归测试钉住）。`write_stream` 本质是缓冲式（quick-xml Writer 不支持增量），委托 `to_string` 零损失。
- **region `xml:id` 对 style `xml:id` 让位**：region id 是内部生成的，遇到与样式 id 同名（如样式名 `r_top`/`pos1`）时 region 改名加后缀（`r_top_2`），杜绝同文档重复 `xml:id`（非法 XML）。
- **已知漂移（有测试文档化）**：仅对齐的 ASS cue 以固定几何 band region 写出，回读时重建为显式锚点——视觉位置等价，但 `position` 字段等值不保留（x/y 从 None 变 Some）。

---

### 17.12 可信转换（v2.15）

严格模式在打开目标文件前拒绝丢弃、近似与未验证项，允许等价转换。EBU STL 按字节输出。ASS/SSA 转 SRT 跳过注释并按源事件编号报告，VTT 平移保留块顺序。旧字符串 API 保持原语义。

## 附录: 快速链接

- [README.md](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/README.md) — 用户面向文档
- [CHANGELOG.md](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/CHANGELOG.md) — 版本历史（newest-first）
- [MIGRATION.md](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/MIGRATION.md) — 跨版本升级指南（含 2.0→2.1 行为变更）
- [AGENTS.md](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/AGENTS.md) — ★ 开发手册（14 条踩坑 + 发布 runbook + 路线图进度）
- [现行路线图 spec](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/docs/superpowers/specs/2026-12-15-post-2.13-roadmap-design.md)
- [v2.14 实施计划](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/docs/superpowers/plans/2026-12-15-v2.14-depth-and-trust.md)
- [2.1 spec](file:///Users/mankong/volumes/code/subtitle-rs/subtitler/docs/superpowers/specs/2026-07-18-2.1-correctness-debt-design.md)
- [crates.io: subtitler](https://crates.io/crates/subtitler)
- [docs.rs: subtitler](https://docs.rs/subtitler)
- [GitHub: subtitle-rs/subtitler](https://github.com/subtitle-rs/subtitler)
