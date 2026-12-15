use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Clone, ValueEnum)]
pub enum Format {
  #[cfg(feature = "srt")]
  Srt,
  #[cfg(feature = "vtt")]
  Vtt,
  #[cfg(feature = "ass")]
  Ass,
  #[cfg(feature = "ssa")]
  Ssa,
  #[cfg(feature = "microdvd")]
  #[value(name = "microdvd")]
  MicroDvd,
  #[cfg(feature = "subviewer")]
  #[value(name = "subviewer")]
  SubViewer,
  #[cfg(feature = "ttml")]
  Ttml,
  #[cfg(feature = "sbv")]
  Sbv,
  #[cfg(feature = "lrc")]
  Lrc,
  #[cfg(feature = "sami")]
  Sami,
  #[cfg(feature = "mpl2")]
  #[value(name = "mpl2")]
  Mpl2,
  #[cfg(feature = "scc")]
  #[value(name = "scc")]
  Scc,
  #[cfg(feature = "ebu_stl")]
  #[value(name = "stl")]
  EbuStl,
  #[cfg(feature = "spruce")]
  #[value(name = "spruce")]
  Spruce,
  #[cfg(feature = "dfxp")]
  #[value(name = "dfxp")]
  Dfxp,
  #[cfg(feature = "itt")]
  #[value(name = "itt")]
  Itt,
  #[cfg(feature = "whisper")]
  #[value(name = "whisper")]
  Whisper,
}

impl Format {
  pub fn from_ext(path: &str) -> Option<Self> {
    let lower = path.to_lowercase();
    #[cfg(feature = "srt")]
    if lower.ends_with(".srt") {
      return Some(Format::Srt);
    }
    #[cfg(feature = "vtt")]
    if lower.ends_with(".vtt") {
      return Some(Format::Vtt);
    }
    #[cfg(feature = "ass")]
    if lower.ends_with(".ass") {
      return Some(Format::Ass);
    }
    #[cfg(feature = "ssa")]
    if lower.ends_with(".ssa") {
      return Some(Format::Ssa);
    }
    #[cfg(feature = "microdvd")]
    if lower.ends_with(".sub") {
      return Some(Format::MicroDvd);
    }
    #[cfg(feature = "ttml")]
    if lower.ends_with(".ttml") || lower.ends_with(".xml") {
      return Some(Format::Ttml);
    }
    #[cfg(feature = "sbv")]
    if lower.ends_with(".sbv") {
      return Some(Format::Sbv);
    }
    #[cfg(feature = "lrc")]
    if lower.ends_with(".lrc") {
      return Some(Format::Lrc);
    }
    #[cfg(feature = "sami")]
    if lower.ends_with(".smi") || lower.ends_with(".sami") {
      return Some(Format::Sami);
    }
    #[cfg(feature = "mpl2")]
    if lower.ends_with(".mpl") {
      return Some(Format::Mpl2);
    }
    #[cfg(feature = "scc")]
    if lower.ends_with(".scc") {
      return Some(Format::Scc);
    }
    #[cfg(feature = "ebu_stl")]
    if lower.ends_with(".stl") {
      return Some(Format::EbuStl);
    }
    #[cfg(feature = "dfxp")]
    if lower.ends_with(".dfxp") {
      return Some(Format::Dfxp);
    }
    #[cfg(feature = "itt")]
    if lower.ends_with(".itt") {
      return Some(Format::Itt);
    }
    #[cfg(feature = "whisper")]
    if lower.ends_with(".json") {
      return Some(Format::Whisper);
    }
    None
  }
}

/// 集中维护的 CLI ↔ 库格式枚举转换，避免 main.rs 出现两份冗余的 match。
impl From<&subtitler::model::Format> for Format {
  fn from(f: &subtitler::model::Format) -> Self {
    use subtitler::model::Format as M;
    match f {
      #[cfg(feature = "srt")]
      M::Srt => Format::Srt,
      #[cfg(feature = "vtt")]
      M::Vtt => Format::Vtt,
      #[cfg(feature = "ass")]
      M::Ass => Format::Ass,
      #[cfg(feature = "ssa")]
      M::Ssa => Format::Ssa,
      #[cfg(feature = "microdvd")]
      M::MicroDvd => Format::MicroDvd,
      #[cfg(feature = "subviewer")]
      M::SubViewer => Format::SubViewer,
      #[cfg(feature = "ttml")]
      M::Ttml => Format::Ttml,
      #[cfg(feature = "sbv")]
      M::Sbv => Format::Sbv,
      #[cfg(feature = "lrc")]
      M::Lrc => Format::Lrc,
      #[cfg(feature = "sami")]
      M::Sami => Format::Sami,
      #[cfg(feature = "mpl2")]
      M::Mpl2 => Format::Mpl2,
      #[cfg(feature = "scc")]
      M::Scc => Format::Scc,
      #[cfg(feature = "ebu_stl")]
      M::EbuStl => Format::EbuStl,
      #[cfg(feature = "spruce")]
      M::Spruce => Format::Spruce,
      #[cfg(feature = "dfxp")]
      M::Dfxp => Format::Dfxp,
      #[cfg(feature = "itt")]
      M::Itt => Format::Itt,
      #[cfg(feature = "whisper")]
      M::Whisper => Format::Whisper,
    }
  }
}

impl From<&Format> for subtitler::model::Format {
  fn from(f: &Format) -> Self {
    use subtitler::model::Format as M;
    match f {
      #[cfg(feature = "srt")]
      Format::Srt => M::Srt,
      #[cfg(feature = "vtt")]
      Format::Vtt => M::Vtt,
      #[cfg(feature = "ass")]
      Format::Ass => M::Ass,
      #[cfg(feature = "ssa")]
      Format::Ssa => M::Ssa,
      #[cfg(feature = "microdvd")]
      Format::MicroDvd => M::MicroDvd,
      #[cfg(feature = "subviewer")]
      Format::SubViewer => M::SubViewer,
      #[cfg(feature = "ttml")]
      Format::Ttml => M::Ttml,
      #[cfg(feature = "sbv")]
      Format::Sbv => M::Sbv,
      #[cfg(feature = "lrc")]
      Format::Lrc => M::Lrc,
      #[cfg(feature = "sami")]
      Format::Sami => M::Sami,
      #[cfg(feature = "mpl2")]
      Format::Mpl2 => M::Mpl2,
      #[cfg(feature = "scc")]
      Format::Scc => M::Scc,
      #[cfg(feature = "ebu_stl")]
      Format::EbuStl => M::EbuStl,
      #[cfg(feature = "spruce")]
      Format::Spruce => M::Spruce,
      #[cfg(feature = "dfxp")]
      Format::Dfxp => M::Dfxp,
      #[cfg(feature = "itt")]
      Format::Itt => M::Itt,
      #[cfg(feature = "whisper")]
      Format::Whisper => M::Whisper,
    }
  }
}

impl std::fmt::Display for Format {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      #[cfg(feature = "srt")]
      Format::Srt => write!(f, "srt"),
      #[cfg(feature = "vtt")]
      Format::Vtt => write!(f, "vtt"),
      #[cfg(feature = "ass")]
      Format::Ass => write!(f, "ass"),
      #[cfg(feature = "ssa")]
      Format::Ssa => write!(f, "ssa"),
      #[cfg(feature = "microdvd")]
      Format::MicroDvd => write!(f, "microdvd"),
      #[cfg(feature = "subviewer")]
      Format::SubViewer => write!(f, "subviewer"),
      #[cfg(feature = "ttml")]
      Format::Ttml => write!(f, "ttml"),
      #[cfg(feature = "sbv")]
      Format::Sbv => write!(f, "sbv"),
      #[cfg(feature = "lrc")]
      Format::Lrc => write!(f, "lrc"),
      #[cfg(feature = "sami")]
      Format::Sami => write!(f, "sami"),
      #[cfg(feature = "mpl2")]
      Format::Mpl2 => write!(f, "MPL2"),
      #[cfg(feature = "scc")]
      Format::Scc => write!(f, "SCC"),
      #[cfg(feature = "ebu_stl")]
      Format::EbuStl => write!(f, "EBU STL"),
      #[cfg(feature = "spruce")]
      Format::Spruce => write!(f, "Spruce STL"),
      #[cfg(feature = "dfxp")]
      Format::Dfxp => write!(f, "DFXP"),
      #[cfg(feature = "itt")]
      Format::Itt => write!(f, "iTT"),
      #[cfg(feature = "whisper")]
      Format::Whisper => write!(f, "Whisper JSON"),
    }
  }
}

/// Broadcaster guideline presets for `validate --guideline`.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum GuidelinePreset {
  #[value(name = "netflix")]
  Netflix,
  #[value(name = "bbc")]
  Bbc,
  #[value(name = "ted")]
  Ted,
  #[value(name = "ard")]
  ArdOrfSrfZdf,
  #[value(name = "channel4")]
  Channel4,
}

impl From<&GuidelinePreset> for subtitler::guidelines::GuidelinePreset {
  fn from(p: &GuidelinePreset) -> Self {
    match p {
      GuidelinePreset::Netflix => subtitler::guidelines::GuidelinePreset::Netflix,
      GuidelinePreset::Bbc => subtitler::guidelines::GuidelinePreset::Bbc,
      GuidelinePreset::Ted => subtitler::guidelines::GuidelinePreset::Ted,
      GuidelinePreset::ArdOrfSrfZdf => subtitler::guidelines::GuidelinePreset::ArdOrfSrfZdf,
      GuidelinePreset::Channel4 => subtitler::guidelines::GuidelinePreset::Channel4,
    }
  }
}

/// Languages for `normalize --filter-language`.
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Language {
  English,
  Spanish,
  French,
  German,
  Italian,
  Polish,
  Portuguese,
  Finnish,
  Norwegian,
  Swedish,
  Danish,
  Turkish,
  Vietnamese,
  Ukrainian,
  Russian,
  Hebrew,
  Arabic,
  Thai,
  Japanese,
  Korean,
  Chinese,
}

impl From<&Language> for subtitler::normalize::Language {
  fn from(l: &Language) -> Self {
    use Language::*;
    match l {
      English => subtitler::normalize::Language::English,
      Spanish => subtitler::normalize::Language::Spanish,
      French => subtitler::normalize::Language::French,
      German => subtitler::normalize::Language::German,
      Italian => subtitler::normalize::Language::Italian,
      Polish => subtitler::normalize::Language::Polish,
      Portuguese => subtitler::normalize::Language::Portuguese,
      Finnish => subtitler::normalize::Language::Finnish,
      Norwegian => subtitler::normalize::Language::Norwegian,
      Swedish => subtitler::normalize::Language::Swedish,
      Danish => subtitler::normalize::Language::Danish,
      Turkish => subtitler::normalize::Language::Turkish,
      Vietnamese => subtitler::normalize::Language::Vietnamese,
      Ukrainian => subtitler::normalize::Language::Ukrainian,
      Russian => subtitler::normalize::Language::Russian,
      Hebrew => subtitler::normalize::Language::Hebrew,
      Arabic => subtitler::normalize::Language::Arabic,
      Thai => subtitler::normalize::Language::Thai,
      Japanese => subtitler::normalize::Language::Japanese,
      Korean => subtitler::normalize::Language::Korean,
      Chinese => subtitler::normalize::Language::Chinese,
    }
  }
}

/// A CLI tool for parsing, converting, validating, and editing subtitles.
#[derive(Parser)]
#[command(name = "subtitler")]
#[command(
  about = "Subtitle toolkit: parse, convert, validate, edit, and analyze subtitles across 17 formats."
)]
#[command(version)]
pub struct Cli {
  #[command(subcommand)]
  pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
  /// List compiled format capabilities
  Capabilities {
    #[arg(long)]
    json: bool,
    #[arg(long)]
    format: Option<Format>,
  },
  /// Parse and display subtitles
  Parse(ParseArgs),

  /// Convert subtitles between formats
  Convert(ConvertArgs),

  /// Validate subtitles for timing and text issues
  Validate(ValidateArgs),

  /// Edit subtitles: sort, shift, merge, split
  Edit(EditArgs),

  /// Process subtitles through a pipeline of operations (JSON config)
  Pipeline(PipelineArgs),

  /// Show subtitle file statistics
  Info(InfoArgs),

  /// Detect subtitle format
  Detect(DetectArgs),

  /// Generate a quality report (JSON or human-readable)
  Quality(QualityArgs),

  /// Synchronize against a reference subtitle file (anchor-based)
  Sync(SyncArgs),

  /// Normalize subtitle text (OCR fix, hearing-impaired removal, whitespace)
  Normalize(NormalizeArgs),

  /// Shift all timestamps by a fixed offset
  Shift(ShiftArgs),
}

/// Parse a subtitle file or URL and display its contents.
#[derive(clap::Args)]
pub struct ParseArgs {
  /// Input file path (use "-" for stdin) or URL
  pub input: String,

  /// Force input format (auto-detected by default)
  #[arg(short, long)]
  pub format: Option<Format>,

  /// Output as JSON
  #[arg(short, long)]
  pub json: bool,
}

/// Convert between subtitle formats.
#[derive(clap::Args)]
pub struct ConvertArgs {
  /// Audit conversion in memory without writing subtitles. Use --to if omitting output.
  #[arg(long)]
  pub dry_run: bool,
  /// Report conversion losses to stderr
  #[arg(long)]
  pub report: bool,
  /// Refuse lossy or unverified conversions
  #[arg(long)]
  pub strict: bool,
  /// Print the conversion report as JSON to stdout
  #[arg(long)]
  pub json: bool,
  /// Source file path (use "-" for stdin) or URL
  pub input: String,

  /// Destination file path (use "-" for stdout)
  #[arg(required_unless_present = "dry_run")]
  pub output: Option<String>,

  /// Source format (auto-detect if not specified)
  #[arg(short, long)]
  pub from: Option<Format>,

  /// Target format (inferred from output extension if not specified)
  #[arg(short, long)]
  pub to: Option<Format>,

  /// FPS for frame-based timecode conversion
  #[arg(long)]
  pub fps: Option<f64>,

  /// Shift all timestamps by milliseconds (positive = delay, negative = advance)
  #[arg(long, allow_hyphen_values = true)]
  pub shift: Option<i64>,

  /// For Whisper JSON input: build cues from the word-level timestamps
  /// instead of the segments (merge word-by-word transcript into subtitle)
  #[arg(long)]
  pub from_words: bool,
}

/// Validate subtitle timing and text quality.
#[derive(clap::Args)]
pub struct ValidateArgs {
  /// Unified quality report with optional gap and cut checks
  #[arg(long,conflicts_with_all=["basic","imsc"])]
  pub qc: bool,
  #[arg(long, requires = "qc")]
  pub min_gap: Option<u64>,
  /// EDL shot list (default 25 fps and two frames on each side)
  #[arg(long, requires = "qc")]
  pub shot_changes: Option<String>,
  #[arg(long, requires = "shot_changes")]
  pub shot_fps: Option<f64>,
  #[arg(long, requires = "shot_changes")]
  pub before_frames: Option<u64>,
  #[arg(long, requires = "shot_changes")]
  pub after_frames: Option<u64>,

  /// Input file path or URL
  pub input: String,

  /// Maximum characters per subtitle line
  #[arg(long)]
  pub max_chars: Option<usize>,

  /// Maximum gap between subtitles in milliseconds
  #[arg(long)]
  pub max_gap: Option<u64>,

  /// Maximum characters per second
  #[arg(long)]
  pub max_cps: Option<f64>,

  /// Validate against a broadcaster guideline preset (replaces the
  /// --max-chars/--max-gap/--max-cps thresholds with the preset's
  /// published rule set, incl. duration bounds and minimum gap)
  #[arg(long, value_enum)]
  pub guideline: Option<GuidelinePreset>,

  /// Validate against the W3C IMSC 1.1 text-profile constraints
  /// (TTML/DFXP/iTT documents; replaces the timing/text checks)
  #[arg(long)]
  pub imsc: bool,

  /// Only show basic timing validation (no text checks)
  #[arg(long)]
  pub basic: bool,

  /// Output as JSON
  #[arg(short, long)]
  pub json: bool,
}

/// Edit subtitle timing and structure.
#[derive(clap::Args)]
pub struct EditArgs {
  /// Input file path or URL
  pub input: String,

  /// Output file path (required)
  #[arg(short, long)]
  pub output: String,

  /// Sort subtitles by start time
  #[arg(long)]
  pub sort: bool,

  /// Shift all timestamps by milliseconds (positive = delay, negative = advance)
  #[arg(long, allow_hyphen_values = true)]
  pub shift: Option<i64>,

  /// Merge adjacent subtitles (gap threshold in ms)
  #[arg(long)]
  pub merge: Option<u64>,

  /// Split long subtitles at word boundaries (max chars)
  #[arg(long)]
  pub split: Option<usize>,

  /// Transform framerate: FROM_FPS TO_FPS (e.g., "23.976 25.0")
  #[arg(long, value_names = &["FROM_FPS", "TO_FPS"], number_of_values = 2)]
  pub transform_fps: Option<Vec<f64>>,

  /// Snap all timestamps to whole frames of FPS (e.g. after fps conversion)
  #[arg(long)]
  pub snap_to_frames: Option<f64>,

  /// Anchor-based timeline stretch: t' = anchor + (t − anchor) × scale
  /// (scale > 1 slows the timeline down)
  #[arg(long)]
  pub stretch: Option<f64>,

  /// Stretch anchor in ms (default 0)
  #[arg(long)]
  pub stretch_anchor: Option<u64>,

  /// Snap cue boundaries within TOLERANCE ms of an EDL shot cut exactly
  /// onto the cut (requires --shot-changes)
  #[arg(long)]
  pub snap_tolerance: Option<u64>,

  /// Split cues longer than this many ms into equal pieces (text
  /// distributed at word boundaries, nothing truncated)
  #[arg(long)]
  pub split_overlong: Option<u64>,

  /// Retime between timebase interpretations, FROM/TO each one of
  /// 23.976, 24, 25, 29.97, 29.97df, 59.94df (repairs drop-frame files
  /// parsed as non-drop and vice versa)
  #[arg(long, value_names = &["FROM", "TO"], number_of_values = 2)]
  pub reinterpret_timebase: Option<Vec<String>>,

  /// Convert roll-up captions to progressive cues (new lines only)
  #[arg(long)]
  pub convert_rollup: bool,

  /// CMX3600 EDL file (or URL/-) with shot changes; cues get trimmed to
  /// respect the cuts (Netflix-style rules, see --before-frames/--after-frames)
  #[arg(long)]
  pub shot_changes: Option<String>,

  /// Frames a cue must end before a shot change (with --shot-changes;
  /// Netflix-style default: 2)
  #[arg(long, default_value = "2")]
  pub before_frames: u64,

  /// Frames a cue must start after a shot change (with --shot-changes;
  /// Netflix-style default: 12)
  #[arg(long, default_value = "12")]
  pub after_frames: u64,

  /// FPS for --shot-changes EDL timecodes and guard frames (default 25)
  #[arg(long)]
  pub fps: Option<f64>,

  /// Force input format (auto-detect if not specified)
  #[arg(short, long)]
  pub from: Option<Format>,

  /// Target format (inferred from output extension if not specified)
  #[arg(short, long)]
  pub to: Option<Format>,
}

/// Show statistics about a subtitle file.
#[derive(clap::Args)]
pub struct InfoArgs {
  /// Input file path or URL
  pub input: String,
}

/// Detect the format of a subtitle file.
#[derive(clap::Args)]
pub struct DetectArgs {
  /// File path or URL
  pub input: String,
}

/// Generate a quality report.
#[derive(clap::Args)]
pub struct QualityArgs {
  /// Input file path or URL
  pub input: String,

  /// Maximum characters per subtitle line
  #[arg(long, default_value = "42")]
  pub max_chars: usize,

  /// Maximum gap between subtitles in milliseconds
  #[arg(long, default_value = "5000")]
  pub max_gap: u64,

  /// Maximum characters per second
  #[arg(long, default_value = "25.0")]
  pub max_cps: f64,

  /// Output as JSON
  #[arg(short, long)]
  pub json: bool,
}

/// Normalize subtitle text.
#[derive(clap::Args)]
pub struct NormalizeArgs {
  /// Input file path or URL
  pub input: String,

  /// Output file path (use "-" for stdout)
  #[arg(short, long)]
  pub output: String,

  /// Remove hearing-impaired tags ([LAUGHS], (APPLAUSE), ♪, etc.)
  #[arg(long)]
  pub strip_hi: bool,

  /// Fix common OCR errors (0→o, l→1, O→0)
  #[arg(long)]
  pub fix_ocr: bool,

  /// Normalize quotes (smart quotes → ASCII)
  #[arg(long)]
  pub quotes: bool,

  /// Normalize whitespace (collapse multiple spaces, trim)
  #[arg(long)]
  pub whitespace: bool,

  /// Apply all normalizations (equivalent to --strip-hi --fix-ocr --quotes --whitespace)
  #[arg(long)]
  pub all: bool,

  /// Remove letters that do not occur in the selected language (digits,
  /// punctuation, symbols and emoji are kept; combine with
  /// --second-language to keep two languages)
  #[arg(long, value_enum)]
  pub filter_language: Option<Language>,

  /// Optional second language kept by --filter-language
  #[arg(long, value_enum)]
  pub second_language: Option<Language>,

  /// Merge consecutive lines when they fit within MAX characters
  /// (per line, paragraph breaks are preserved)
  #[arg(long)]
  pub merge_short_lines: Option<usize>,

  /// Replace all line breaks with spaces (single line per cue)
  #[arg(long)]
  pub remove_linebreaks: bool,

  /// Replace line breaks with the | symbol
  #[arg(long)]
  pub linebreaks_to_pipe: bool,

  /// Ensure dialogue dashes at line starts are followed by a space
  /// ("-Hello" -> "- Hello")
  #[arg(long)]
  pub fix_hyphens: bool,

  /// Convert ALL-CAPS cues to sentence case (experimental heuristic)
  #[arg(long)]
  pub fix_caps: bool,

  /// Remove every OPEN...CLOSE span (inclusive), e.g. --remove-between '[' ']'
  #[arg(long, value_names = &["OPEN", "CLOSE"], number_of_values = 2)]
  pub remove_between: Option<Vec<String>>,

  /// Repair malformed inline tags: collapse whitespace inside
  /// <i>/<b>/<u>, close unclosed tags, drop orphan closers
  #[arg(long)]
  pub fix_tags: bool,

  /// Transliterate Cyrillic letters to Latin (ISO 9-style)
  #[arg(long)]
  pub translit_cyr: bool,

  /// Force input format (auto-detected by default)
  #[arg(short, long)]
  pub format: Option<Format>,
}

/// Shift all timestamps by a fixed offset.
#[derive(clap::Args)]
pub struct ShiftArgs {
  /// Input file path or URL
  pub input: String,

  /// Output file path (use "-" for stdout)
  #[arg(short, long)]
  pub output: String,

  /// Offset in milliseconds (positive = delay, negative = advance)
  #[arg(allow_hyphen_values = true)]
  pub offset: i64,

  /// Force input format (auto-detected by default)
  #[arg(short, long)]
  pub format: Option<Format>,
}

/// Synchronize a subtitle file against a reference version of the same
/// content (anchor-based, text + time only).
#[derive(clap::Args)]
pub struct SyncArgs {
  /// The mis-timed subtitle file
  pub input: String,

  /// Reference subtitle file with correct timing (any format)
  #[arg(short, long)]
  pub reference: String,

  /// Output file path (use "-" for stdout; default: overwrite the input)
  #[arg(short, long)]
  pub output: Option<String>,

  /// Print the sync report as JSON instead of human-readable text
  #[arg(long)]
  pub json: bool,

  /// Search window around each cue's own start (ms)
  #[arg(long)]
  pub max_offset: Option<u64>,

  /// Minimum text similarity for anchors (0..1)
  #[arg(long)]
  pub min_score: Option<f64>,

  /// Cost of one extra offset segment (ms²); higher = prefer a single
  /// constant shift
  #[arg(long)]
  pub split_penalty: Option<f64>,

  /// Force input format (auto-detected by default)
  #[arg(short, long)]
  pub format: Option<Format>,

  /// Output format (default: the input's format, except Whisper JSON
  /// inputs default to SRT)
  #[arg(long)]
  pub to: Option<Format>,
}

/// Process subtitles through a pipeline of operations defined in a JSON config file.
///
/// Example pipeline.json:
/// ```json
/// {
///   "operations": [
///     {"op": "Sort"},
///     {"op": "Shift", "offset_ms": 500},
///     {"op": "SplitLong", "max_chars": 42},
///     {"op": "FilterEmpty"}
///   ]
/// }
/// ```
///
/// Usage:
///   subtitler pipeline input.srt output.vtt --config pipeline.json
///   subtitler pipeline input.srt output.srt --config pipeline.json --to srt
#[derive(clap::Args)]
pub struct PipelineArgs {
  /// Input file path or URL
  pub input: String,

  /// Output file path (use "-" for stdout)
  pub output: String,

  /// JSON config file defining pipeline operations
  #[arg(short, long)]
  pub config: String,

  /// Target format (inferred from output extension if not specified)
  #[arg(short, long)]
  pub to: Option<Format>,

  /// Force input format (auto-detect if not specified)
  #[arg(short, long)]
  pub from: Option<Format>,
}
