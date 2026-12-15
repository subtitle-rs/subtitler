//! Byte-preserving output and conservative conversion audits.
#[cfg(any(feature = "ass", feature = "ttml"))]
mod documents;
use crate::{Format, SubtitleFile, SubtitleFormat, parse_bytes_as};
use serde::{Deserialize, Serialize};

/// Shift both common cues and source-specific grouped timestamps.
pub fn shift_for_conversion(file: &mut SubtitleFile, delta: i64) {
  #[cfg(feature = "lrc")]
  crate::lrc::shift_line_times(file, delta);
  for s in file.subtitles_mut() {
    s.start = s.start.saturating_add_signed(delta);
    s.end = s.end.saturating_add_signed(delta);
  }
}

/// Render a target format without transcoding binary STL to text.
pub fn render_bytes(file: &SubtitleFile, to: Format) -> Vec<u8> {
  #[cfg(feature = "ebu_stl")]
  if to == Format::EbuStl {
    return crate::ebu_stl::to_string(file.subtitles());
  }
  file.to_string_with_format(&to).into_bytes()
}

#[derive(Debug, Serialize)]
pub struct Capability {
  pub format: Format,
  pub timing: &'static str,
  /// Selected source features. Absence means no claim.
  pub document_features: &'static [&'static str],
  /// Selected features emitted by the common model writer.
  pub writer_features: &'static [&'static str],
  pub validation: &'static [&'static str],
  pub audit: &'static str,
}
pub fn capabilities() -> Vec<Capability> {
  use Format::*;
  vec![
    #[cfg(feature = "srt")]
    Capability {
      format: Srt,
      writer_features: &["generated_index"],
      validation: &["timing", "guideline"],
      timing: "milliseconds",
      document_features: &["inline_style"],
      audit: "plain cues",
    },
    #[cfg(feature = "vtt")]
    Capability {
      format: Vtt,
      writer_features: &["settings", "generated_identifier"],
      validation: &["timing", "guideline"],
      timing: "milliseconds",
      document_features: &[
        "note",
        "style",
        "region",
        "identifier",
        "ruby",
        "language",
        "voice",
      ],
      audit: "plain cues",
    },
    #[cfg(feature = "ass")]
    Capability {
      format: Ass,
      writer_features: &["style", "actor", "fonts", "metadata"],
      validation: &["timing", "guideline"],
      timing: "centiseconds",
      document_features: &[
        "style", "fonts", "override", "metadata", "karaoke", "position",
      ],
      audit: "conditional",
    },
    #[cfg(feature = "ssa")]
    Capability {
      format: Ssa,
      writer_features: &["ass_compatibility_writer"],
      validation: &["timing", "guideline"],
      timing: "centiseconds",
      document_features: &["style", "metadata"],
      audit: "conditional",
    },
    #[cfg(feature = "microdvd")]
    Capability {
      format: MicroDvd,
      writer_features: &["fps_header"],
      validation: &["timing", "guideline"],
      timing: "frames",
      document_features: &[],
      audit: "conditional",
    },
    #[cfg(feature = "spruce")]
    Capability {
      format: Spruce,
      writer_features: &[],
      validation: &["timing", "guideline"],
      timing: "frames",
      document_features: &[],
      audit: "conditional",
    },
    #[cfg(feature = "subviewer")]
    Capability {
      format: SubViewer,
      writer_features: &["header"],
      validation: &["timing", "guideline"],
      timing: "centiseconds",
      document_features: &["header"],
      audit: "partial",
    },
    #[cfg(feature = "ttml")]
    Capability {
      format: Ttml,
      writer_features: &["style", "position"],
      validation: &["timing", "guideline", "imsc_text_subset"],
      timing: "milliseconds",
      document_features: &["style", "position", "profile", "language"],
      audit: "conditional",
    },
    #[cfg(feature = "sbv")]
    Capability {
      format: Sbv,
      writer_features: &[],
      validation: &["timing", "guideline"],
      timing: "milliseconds",
      document_features: &[],
      audit: "conditional",
    },
    #[cfg(feature = "lrc")]
    Capability {
      format: Lrc,
      writer_features: &["karaoke"],
      validation: &["timing", "guideline"],
      timing: "centiseconds",
      document_features: &["multi_timestamp"],
      audit: "conditional",
    },
    #[cfg(feature = "sami")]
    Capability {
      format: Sami,
      writer_features: &["header", "sync_cues"],
      validation: &["timing", "guideline"],
      timing: "milliseconds",
      document_features: &["header", "class_styles"],
      audit: "conditional",
    },
    #[cfg(feature = "mpl2")]
    Capability {
      format: Mpl2,
      writer_features: &[],
      validation: &["timing", "guideline"],
      timing: "frames",
      document_features: &[],
      audit: "conditional",
    },
    #[cfg(feature = "scc")]
    Capability {
      format: Scc,
      writer_features: &["caption_stream", "drop_frame"],
      validation: &["timing", "guideline"],
      timing: "frames",
      document_features: &[],
      audit: "conditional",
    },
    #[cfg(feature = "ebu_stl")]
    Capability {
      format: EbuStl,
      writer_features: &["binary"],
      validation: &["timing", "guideline"],
      timing: "frames",
      document_features: &[],
      audit: "conditional",
    },
    #[cfg(feature = "dfxp")]
    Capability {
      format: Dfxp,
      writer_features: &["style", "position", "namespace"],
      validation: &["timing", "guideline", "imsc_text_subset"],
      timing: "milliseconds",
      document_features: &["style", "position", "namespace"],
      audit: "conditional",
    },
    #[cfg(feature = "itt")]
    Capability {
      format: Itt,
      writer_features: &["style", "position", "profile"],
      validation: &["timing", "guideline", "imsc_text_subset"],
      timing: "milliseconds",
      document_features: &["style", "position", "profile"],
      audit: "conditional",
    },
    #[cfg(feature = "whisper")]
    Capability {
      format: Whisper,
      writer_features: &["segments"],
      validation: &["timing", "guideline"],
      timing: "milliseconds",
      document_features: &["words"],
      audit: "conditional",
    },
  ]
}
#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ConvertOptions {
  pub strict: bool,
  pub shift: Option<i64>,
  pub from_words: bool,
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Entry {
  pub stage: String,
  pub unit: String,
  pub feature: String,
  pub result: String,
  pub count: usize,
  pub examples: Vec<usize>,
}
/// Counts compare cue text and millisecond endpoints after requested edits.
/// A missing output count indicates that the output could not be parsed.
#[derive(Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Evidence {
  pub input_cues: usize,
  pub output_cues: Option<usize>,
  pub exact_text: usize,
  pub exact_timing: usize,
}
impl Evidence {
  fn identical(n: usize) -> Self {
    Self {
      input_cues: n,
      output_cues: Some(n),
      exact_text: n,
      exact_timing: n,
    }
  }
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Report {
  #[serde(default)]
  pub evidence: Evidence,
  pub schema_version: u8,
  pub from: Format,
  pub to: Format,
  pub complete: bool,
  pub rejected: bool,
  pub shift: Option<i64>,
  pub from_words: bool,
  pub entries: Vec<Entry>,
}
impl Report {
  fn record(&mut self, feature: &str, result: &str, index: usize) {
    if result == "unverified" {
      self.complete = false
    }
    let pos = self
      .entries
      .iter()
      .position(|e| {
        e.feature == feature && e.result == result && (e.unit == "document") == (index == 0)
      })
      .unwrap_or_else(|| {
        self.entries.push(Entry {
          stage: match feature {
            "whitespace"
            | "source_line"
            | "source_markup"
            | "document"
            | "header"
            | "binary_metadata"
            | "note"
            | "region"
            | "override"
            | "line_break"
            | "hard_space"
            | "entities"
            | "voice"
            | "unknown_tag"
            | "ruby"
            | "language"
            | "class"
            | "fonts"
            | "metadata"
            | "words"
            | "style_section"
            | "style_block"
            | "unknown_section"
            | "profile"
            | "source_precision"
            | "segment_metadata"
            | "transcript_metadata"
            | "word_grouping" => "projection",
            "script_info" | "layer" | "margins" | "effect" | "marked" => "projection",
            #[cfg(feature = "srt")]
            "position" if self.from == Format::Srt => "projection",
            #[cfg(feature = "srt")]
            "comment" if self.to == Format::Srt => "projection",
            #[cfg(feature = "vtt")]
            "inline_style" | "inline_timestamp"
              if self.from == Format::Vtt && self.to != self.from =>
            {
              "projection"
            }
            "shift_clipping" | "inline_timestamp" => "edit",
            _ => "output",
          }
          .into(),
          unit: match feature {
            "whitespace" | "source_markup" | "source_line" => "line",
            "style_block" | "note" | "region" => "block",
            "style_section" | "fonts" | "unknown_section" | "script_info" => "section",
            _ if index == 0 => "document",
            _ => "cue",
          }
          .into(),
          feature: feature.into(),
          result: result.into(),
          count: 0,
          examples: vec![],
        });
        self.entries.len() - 1
      });
    let e = &mut self.entries[pos];
    e.count += 1;
    if index != 0 && e.examples.len() < 3 {
      e.examples.push(index)
    }
  }
}
#[derive(Debug)]
pub struct ConversionOutcome {
  pub output: Vec<u8>,
  pub report: Report,
}
#[derive(Debug, thiserror::Error)]
pub enum ConversionError {
  #[error("strict conversion refused")]
  Rejected(Report),
  #[error(transparent)]
  Input(#[from] anyhow::Error),
}

#[cfg(any(
  feature = "microdvd",
  feature = "mpl2",
  feature = "spruce",
  feature = "lrc"
))]
// Compare the entire source with a reconstruction from cues only. Using
// file.to_string() here would replay cached headers and hide projection loss.
fn matches_plain_source(text: &str, file: &SubtitleFile, format: Format) -> bool {
  let subs = file.subtitles();
  let canonical: String = match format {
    #[cfg(feature = "microdvd")]
    Format::MicroDvd => crate::microdvd::to_string(subs, None),
    #[cfg(feature = "mpl2")]
    Format::Mpl2 => crate::mpl2::to_string(subs, None),
    #[cfg(feature = "spruce")]
    Format::Spruce => crate::spruce::to_string(subs, None),
    #[cfg(feature = "lrc")]
    Format::Lrc => crate::lrc::to_string(subs),
    #[allow(unreachable_patterns)]
    _ => return false,
  };
  let lines = text.lines().filter(|line| !line.is_empty());
  #[cfg(feature = "spruce")]
  if format == Format::Spruce && lines.clone().next() != Some("$TapeOffset = FALSE") {
    return lines.eq(canonical.lines().skip(2));
  }
  lines.eq(canonical.lines().filter(|line| !line.is_empty()))
}

#[cfg(feature = "whisper")]
fn inspect_whisper(text: &str, r: &mut Report) -> anyhow::Result<()> {
  let json: serde_json::Value = serde_json::from_str(text)?;
  let root = json
    .as_object()
    .ok_or_else(|| anyhow::anyhow!("expected Whisper object"))?;
  for key in root.keys() {
    match key.as_str() {
      "segments" if !r.from_words => (),
      "language" => r.record("language", "unverified", 0),
      "words" => r.record("words", "unverified", 0),
      _ => r.record("transcript_metadata", "unverified", 0),
    }
  }
  if r.from_words {
    r.record("word_grouping", "unverified", 0);
    return Ok(());
  }
  if let Some(segments) = json["segments"].as_array() {
    for (i, segment) in segments.iter().enumerate() {
      if let Some(fields) = segment.as_object() {
        if fields.contains_key("words") {
          r.record("words", "unverified", i + 1)
        }
        if fields
          .keys()
          .any(|k| !matches!(k.as_str(), "start" | "end" | "text" | "words"))
        {
          r.record("segment_metadata", "unverified", i + 1)
        }
      }
      if ["start", "end"].iter().any(|&key| {
        let seconds = segment[key].as_f64().unwrap_or(-1.);
        seconds < 0.
          || seconds * 1000. >= u64::MAX as f64
          || (seconds * 1000.).round() / 1000. != seconds
      }) {
        r.record("source_precision", "approximated", i + 1)
      }
    }
  }
  Ok(())
}

fn inspect_source(input: &[u8], _file: &SubtitleFile, r: &mut Report) -> anyhow::Result<()> {
  #[cfg(feature = "ebu_stl")]
  if r.from == Format::EbuStl {
    #[allow(irrefutable_let_patterns)]
    if let SubtitleFile::EbuStl(data) = _file {
      if data.gsi != crate::ebu_stl::GsiBlock::default() {
        r.record("gsi_metadata", "dropped", 0)
      }
      if data.tti_blocks.len() != data.subtitles.len() {
        r.record("tti_extension_blocks", "dropped", 0)
      }
      for (i, (block, cue)) in data.tti_blocks.iter().zip(&data.subtitles).enumerate() {
        if block.vertical_position != 20 {
          r.record("vertical_position", "dropped", i + 1)
        }
        if block.justification != 0 {
          r.record("justification", "dropped", i + 1)
        }
        if block.comment_flag {
          r.record("comment_flag", "dropped", i + 1)
        }
        if block.text != cue.text {
          r.record("text", "approximated", i + 1)
        }
      }
    }
    return Ok(());
  }
  let text = crate::encoding::decode_to_string(input).map_err(anyhow::Error::from)?;
  #[cfg(feature = "srt")]
  if r.from == Format::Srt {
    let mut in_body = false;
    let mut cue = 0;
    for (i, line) in text.lines().enumerate() {
      let trimmed = line.trim();
      if trimmed.is_empty() {
        in_body = false;
        continue;
      }
      if !in_body {
        if let Some((_, end)) = trimmed.split_once(" --> ") {
          cue += 1;
          in_body = true;
          // The ordinary reader only models the clock part of the end field.
          if let Some((_, suffix)) = end.split_once(char::is_whitespace) {
            let mut coords = false;
            let mut unknown = false;
            for token in suffix.split_whitespace() {
              match token.split_once(':') {
                Some(("X1" | "X2" | "Y1" | "Y2", _)) => coords = true,
                _ => unknown = true,
              }
            }
            if coords {
              r.record("position", "dropped", cue);
            }
            if unknown {
              r.record("source_line", "unverified", i + 1);
            }
          }
        } else if trimmed.parse::<usize>().is_err() {
          r.record("source_line", "unverified", i + 1);
        }
      }
      if trimmed != line {
        r.record("whitespace", "unverified", i + 1)
      }
      if line.contains(['<', '{']) {
        r.record("source_markup", "unverified", i + 1)
      }
    }
    return Ok(());
  }
  #[cfg(feature = "whisper")]
  if r.from == Format::Whisper {
    return inspect_whisper(&text, r);
  }
  #[cfg(any(
    feature = "microdvd",
    feature = "mpl2",
    feature = "spruce",
    feature = "lrc"
  ))]
  if matches_plain_source(&text, _file, r.from) {
    return Ok(());
  }
  #[cfg(feature = "subviewer")]
  if r.from == Format::SubViewer {
    if r.to != Format::SubViewer
      && matches!(
        _file,
        SubtitleFile::SubViewer {
          header: Some(_),
          ..
        }
      )
    {
      r.record("header", "dropped", 0)
    }
    let canonical = crate::subviewer::to_string(_file.subtitles(), None);
    let source_lines: Vec<_> = text
      .lines()
      .skip_while(|line| !(line.contains(':') && line.contains(',')))
      .filter(|line| !line.trim().is_empty())
      .collect();
    let canonical_lines: Vec<_> = canonical
      .lines()
      .skip_while(|line| !(line.contains(':') && line.contains(',')))
      .filter(|line| !line.trim().is_empty())
      .collect();
    if source_lines != canonical_lines {
      r.record("document", "unverified", 0)
    }
    let original = crate::subviewer::parse_content(&text)?;
    if original
      .subtitles()
      .iter()
      .zip(_file.subtitles())
      .any(|(a, b)| (a.start, a.end) != (b.start, b.end))
    {
      r.record("source_precision", "approximated", 0)
    }
    return Ok(());
  }
  #[cfg(feature = "sami")]
  if r.from == Format::Sami {
    #[allow(irrefutable_let_patterns)]
    if let SubtitleFile::Sami(data) = _file {
      let original = crate::sami::SamiData::parse(&text)?;
      if !original.styles.is_empty() {
        r.record("class_styles", "unverified", 0)
      }
      static CLASS_ATTRIBUTE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)<[^>]*\sclass\s*=").expect("static SAMI class pattern")
      });
      if CLASS_ATTRIBUTE.is_match(&text) {
        r.record("class_assignment", "unverified", 0)
      }
      if original.header.is_some() {
        r.record("header", "unverified", 0)
      }
      let paragraph_markup =
        regex::Regex::new(r"(?is)<P\b[^>]*>(.*?)</P>").expect("static SAMI paragraph pattern");
      let paragraphs: Vec<_> = paragraph_markup.captures_iter(&text).collect();
      if paragraphs
        .iter()
        .any(|capture| capture[1].contains(['<', '&']))
      {
        r.record("markup", "unverified", 0)
      }
      if paragraphs
        .iter()
        .filter(|capture| !capture[1].trim().is_empty())
        .count()
        > data.subtitles.len()
      {
        r.record("multiple_paragraphs", "unverified", 0)
      }
      return Ok(());
    }
  }
  #[cfg(feature = "scc")]
  if r.from == Format::Scc {
    let _parsed = crate::scc::SccData::parse(&text)?;
    if text
      .lines()
      .any(|line| line.contains("9420") || line.contains("942c"))
    {
      r.record("control_codes", "unverified", 0)
    }
    if text.lines().any(|line| line.contains("Scenarist_SCC")) {
      r.record("header", "dropped", 0)
    }
    return Ok(());
  }
  r.record("document", "unverified", 0);
  #[cfg(any(feature = "ass", feature = "ttml"))]
  let result = match r.to {
    #[cfg(feature = "srt")]
    Format::Srt => "dropped",
    #[cfg(feature = "vtt")]
    Format::Vtt => "dropped",
    #[allow(unreachable_patterns)]
    _ => "unverified",
  };
  #[cfg(feature = "ass")]
  if match r.from {
    Format::Ass => true,
    #[cfg(feature = "ssa")]
    Format::Ssa => true,
    #[allow(unreachable_patterns)]
    _ => false,
  } {
    let doc = crate::ass::AssDocument::parse(&text);
    let mut event_index = 0;
    for (i, section) in doc.sections.iter().enumerate() {
      let key = match section.name.to_ascii_lowercase().as_str() {
        "fonts" => "fonts",
        "script info" => {
          if section.lines.iter().any(|line| {
            let lower = line.to_ascii_lowercase();
            !(line.trim().is_empty()
              || lower.starts_with("title: <untitled>")
              || lower.starts_with("scripttype: v4.00+")
              || lower.starts_with("playresx: 384")
              || lower.starts_with("playresy: 288")
              || lower.starts_with("wrapstyle: 0"))
          }) {
            "script_info"
          } else {
            continue;
          }
        }
        "v4 styles" | "v4+ styles" => {
          let default_only = section
            .lines
            .iter()
            .filter_map(|line| line.trim().strip_prefix("Style:"))
            .all(|line| line.trim().starts_with("Default,"));
          if default_only && r.to == r.from {
            continue;
          }
          "style_section"
        }
        "events" => {
          documents::inspect_events(&section.lines, &mut event_index, r);
          continue;
        }
        _ => "unknown_section",
      };
      if key == "fonts" && section.lines.iter().all(|line| line.trim().is_empty()) {
        continue;
      }
      r.record(
        key,
        if key == "style_section" && r.from == r.to {
          "approximated"
        } else {
          result
        },
        i + 1,
      )
    }
  }
  #[cfg(feature = "ttml")]
  if match r.from {
    Format::Ttml => true,
    #[cfg(feature = "itt")]
    Format::Itt => true,
    #[cfg(feature = "dfxp")]
    Format::Dfxp => true,
    #[allow(unreachable_patterns)]
    _ => false,
  } {
    let doc = crate::ttml::TtmlDocument::parse(&text)?;
    for (key, _) in doc.root_attributes {
      match key.as_str() {
        "xml:lang" if r.from != r.to => r.record("language", result, 0),
        k if k.ends_with("profile") && r.from != r.to => r.record("profile", result, 0),
        _ => (),
      }
    }
    if doc.header.is_some() {
      let header = doc.header.as_deref().unwrap_or_default();
      if r.from != r.to || !header.starts_with("<styling") || header.contains("<metadata") {
        r.record("metadata", result, 0)
      }
    }
  }
  drop(text);
  Ok(())
}

#[cfg(feature = "vtt")]
fn project_vtt(doc: &crate::vtt::VttDocument, r: &mut Report) -> SubtitleFile {
  use crate::vtt::{VttBlock, VttNode, VttTag};
  #[cfg(feature = "srt")]
  let to_srt = r.to == Format::Srt;
  #[cfg(not(feature = "srt"))]
  let to_srt = false;
  let mut file = doc.to_subtitle_file();
  if doc.header.as_deref().is_some_and(|h| h.trim() != "WEBVTT") {
    r.record("header", "dropped", 0)
  }
  for (i, b) in doc.blocks.iter().enumerate() {
    r.record(
      match b {
        VttBlock::Note(_) => "note",
        VttBlock::Style(_) => "style_block",
        VttBlock::Region(_) => "region",
      },
      "dropped",
      i + 1,
    );
  }
  for (i, (c, cue)) in doc.cues.iter().zip(file.subtitles_mut()).enumerate() {
    if c
      .id
      .as_ref()
      .is_some_and(|id| id != &(i + 1).to_string() || !to_srt)
    {
      r.record("identifier", "dropped", i + 1)
    }
    // Read visible text and losses from the same tree. The legacy cue
    // projection leaves some tags and numeric references in the text.
    let tree = c.text_tree();
    let mut stack: Vec<_> = tree.nodes.iter().rev().collect();
    let mut keys = std::collections::BTreeSet::new();
    let mut visible = String::new();
    while let Some(node) = stack.pop() {
      let key = match node {
        VttNode::Text(text) => {
          if to_srt {
            visible.push_str(text);
          }
          continue;
        }
        VttNode::Timestamp { .. } => "inline_timestamp",
        VttNode::Element(el) => {
          if !el.classes.is_empty() {
            keys.insert("class");
          }
          // Only the ruby base belongs in plain dialogue.
          if el.tag != VttTag::RubyText {
            stack.extend(el.children.iter().rev());
          }
          match el.tag {
            VttTag::Ruby | VttTag::RubyText => "ruby",
            VttTag::Language => "language",
            VttTag::Voice => "voice",
            VttTag::Class => "class",
            VttTag::Other(_) => "unknown_tag",
            _ if to_srt => "inline_style",
            _ => continue,
          }
        }
      };
      keys.insert(key);
    }
    if to_srt {
      if c.text.contains('&') && crate::vtt::decode_vtt_entities(&c.text) != c.text {
        r.record("entities", "converted", i + 1);
      }
      if keys.is_empty() && c.text.contains('<') && visible != cue.text {
        r.record("markup", "unverified", i + 1);
      }
      cue.text = visible;
      cue.text_parts.clear();
    }
    for key in keys {
      let result = if to_srt && key != "unknown_tag" {
        "dropped"
      } else {
        "unverified"
      };
      r.record(key, result, i + 1);
    }
  }
  file
}

fn finish(
  output: Vec<u8>,
  mut r: Report,
  strict: bool,
) -> Result<ConversionOutcome, ConversionError> {
  r.entries
    .sort_by(|a, b| (&a.feature, &a.result).cmp(&(&b.feature, &b.result)));
  if strict && r.entries.iter().any(|e| e.result != "converted") {
    r.rejected = true;
    return Err(ConversionError::Rejected(r));
  }
  Ok(ConversionOutcome { output, report: r })
}

/// Compare emitted bytes after re-parsing. Unknown document projections fail closed.
pub fn convert_with_report(
  input: &[u8],
  from: Format,
  to: Format,
  opts: &ConvertOptions,
) -> Result<ConversionOutcome, ConversionError> {
  let mut r = Report {
    schema_version: 1,
    evidence: Evidence::default(),
    from,
    to,
    complete: true,
    rejected: false,
    entries: vec![],
    shift: opts.shift,
    from_words: opts.from_words,
  };
  #[cfg(feature = "vtt")]
  let document = if from == Format::Vtt && !opts.from_words {
    let text = crate::encoding::decode_to_string(input).map_err(anyhow::Error::from)?;
    let (mut doc, positions) = crate::vtt::parse_ordered(&text)?;
    if to == from {
      r.evidence = Evidence::identical(doc.cues.len());
      let delta = opts.shift.unwrap_or_default();
      if delta == 0 {
        return finish(input.to_vec(), r, opts.strict);
      }
      for (i, c) in doc.cues.iter_mut().enumerate() {
        if c.start.checked_add_signed(delta).is_none() || c.end.checked_add_signed(delta).is_none()
        {
          r.record("shift_clipping", "approximated", i + 1)
        }
        c.start = c.start.saturating_add_signed(delta);
        c.end = c.end.saturating_add_signed(delta);
        if c
          .text
          .as_bytes()
          .windows(2)
          .any(|w| w[0] == b'<' && w[1].is_ascii_digit())
        {
          r.record("inline_timestamp", "unverified", i + 1)
        }
      }
      let output = crate::vtt::render_ordered(&doc, &positions);
      let (reparsed, order) = crate::vtt::parse_ordered(&output)?;
      if reparsed != doc || positions != order {
        r.evidence.output_cues = Some(reparsed.cues.len());
        r.evidence.exact_text = 0;
        r.evidence.exact_timing = 0;
        r.record("document", "unverified", 0)
      }
      return finish(output.into_bytes(), r, opts.strict);
    }
    Some(project_vtt(&doc, &mut r))
  } else {
    None
  };
  #[cfg(not(feature = "vtt"))]
  let document: Option<SubtitleFile> = None;
  #[cfg(feature = "sbv")]
  let document = if from == Format::Sbv
    && !opts.from_words
    && (to != from || opts.shift.unwrap_or_default() != 0)
  {
    let text = crate::encoding::decode_to_string(input).map_err(anyhow::Error::from)?;
    Some(crate::sbv::parse_with_review(
      &text,
      Some(&mut |line| r.record("source_line", "unverified", line)),
    )?)
  } else {
    document
  };
  let projected = document.is_some();
  let mut file = if let Some(file) = document {
    file
  } else if opts.from_words {
    #[cfg(feature = "whisper")]
    if from == Format::Whisper {
      crate::whisper::parse_content_as_words(
        &crate::encoding::decode_to_string(input).map_err(anyhow::Error::from)?,
        &Default::default(),
      )?
    } else {
      return Err(anyhow::anyhow!("expected Whisper input").into());
    }
    #[cfg(not(feature = "whisper"))]
    return Err(anyhow::anyhow!("Whisper disabled").into());
  } else {
    parse_bytes_as(input, from).map_err(anyhow::Error::from)?
  };
  r.evidence.input_cues = file.subtitles().len();
  if from == to && !opts.from_words && opts.shift.unwrap_or_default() == 0 {
    r.evidence = Evidence::identical(file.subtitles().len());
    return Ok(ConversionOutcome {
      output: input.to_vec(),
      report: r,
    });
  }

  if file.subtitles().is_empty() {
    r.record("empty_input", "unverified", 0)
  }
  if let Some(delta) = opts.shift {
    for (i, s) in file.subtitles().iter().enumerate() {
      if s.start.checked_add_signed(delta).is_none() || s.end.checked_add_signed(delta).is_none() {
        r.record("shift_clipping", "approximated", i + 1)
      }
    }
  }
  #[cfg(any(feature = "ass", feature = "ttml"))]
  let preserved = if !opts.from_words && !file.subtitles().is_empty() {
    documents::render(
      input,
      from,
      to,
      file.subtitles(),
      opts.shift.unwrap_or_default(),
    )
  } else {
    None
  };
  #[cfg(not(any(feature = "ass", feature = "ttml")))]
  let preserved: Option<Vec<u8>> = None;
  let retained = preserved.is_some();
  if !projected && !retained {
    inspect_source(input, &file, &mut r)?;
  }
  if let Some(delta) = opts.shift {
    shift_for_conversion(&mut file, delta);
  }
  #[cfg(feature = "ssa")]
  if to == Format::Ssa && !retained {
    r.record("ssa_ass_dialect", "approximated", 0)
  }
  #[cfg(all(feature = "ass", feature = "srt"))]
  let source_indices = documents::project_ass_srt(&mut file, &mut r);
  #[cfg(not(all(feature = "ass", feature = "srt")))]
  let source_indices: Option<Vec<usize>> = None;
  let output = match preserved {
    Some(bytes) => bytes,
    None => render_bytes(&file, to),
  };
  if let Ok(decoded) = parse_bytes_as(&output, to) {
    let actual = decoded.subtitles();
    r.evidence.output_cues = Some(actual.len());
    if actual.len() != file.subtitles().len() {
      // A dropped middle cue invalidates ordinal correspondence for all
      // following cues. Do not invent changes by zipping misaligned lists.
      r.record("cue_count", "unverified", 0);
      return finish(output, r, opts.strict);
    }
    for (ordinal, (a, b)) in file.subtitles().iter().zip(actual).enumerate() {
      let i = source_indices
        .as_ref()
        .map_or(ordinal, |indices| indices[ordinal]);
      r.evidence.exact_text += usize::from(a.text == b.text);
      r.evidence.exact_timing += usize::from((a.start, a.end) == (b.start, b.end));
      if (a.start, a.end) != (b.start, b.end) {
        r.record("timing", "approximated", i + 1)
      }
      if a.text != b.text {
        r.record(
          "text",
          if b.text.is_empty() {
            "dropped"
          } else {
            "approximated"
          },
          i + 1,
        )
      }
      if !retained && a.text.contains(['<', '{']) {
        r.record("markup", "unverified", i + 1)
      }
      macro_rules! check {
        ($field:ident) => {
          if a.$field.is_some() && a.$field != b.$field {
            r.record(
              stringify!($field),
              if b.$field.is_none() {
                "dropped"
              } else {
                "approximated"
              },
              i + 1,
            )
          }
        };
      }
      if !projected && a.index.is_some_and(|n| n != i + 1) && a.index != b.index {
        r.record("identifier", "dropped", i + 1)
      }
      check!(settings);
      check!(style);
      check!(style_props);
      if let Some(source) = &a.style_props {
        let target = b.style_props.as_ref();
        for (feature, original, actual) in [
          (
            "font_family",
            source.font_family.as_ref(),
            target.and_then(|s| s.font_family.as_ref()),
          ),
          (
            "font_size",
            source.font_size.as_ref(),
            target.and_then(|s| s.font_size.as_ref()),
          ),
          (
            "color",
            source.color.as_ref(),
            target.and_then(|s| s.color.as_ref()),
          ),
        ] {
          if original.is_some() && original != actual {
            r.record(
              feature,
              if actual.is_some() {
                "approximated"
              } else {
                "dropped"
              },
              i + 1,
            )
          }
        }
        for (feature, lost) in [
          ("bold", source.bold && !target.is_some_and(|s| s.bold)),
          ("italic", source.italic && !target.is_some_and(|s| s.italic)),
          (
            "underline",
            source.underline && !target.is_some_and(|s| s.underline),
          ),
        ] {
          if lost {
            r.record(feature, "dropped", i + 1)
          }
        }
      }
      check!(position);
      check!(actor);
      if a.is_comment != b.is_comment {
        r.record("comment", "approximated", i + 1)
      }
      if !a.text_parts.is_empty() && a.text_parts != b.text_parts {
        if a.text_parts.iter().any(|p| p.karaoke.is_some())
          && !b.text_parts.iter().any(|p| p.karaoke.is_some())
        {
          r.record("karaoke", "dropped", i + 1)
        }
        if a
          .text_parts
          .iter()
          .any(|p| p.bold() || p.italic() || p.underline() || p.color.is_some())
          && !b
            .text_parts
            .iter()
            .any(|p| p.bold() || p.italic() || p.underline() || p.color.is_some())
        {
          r.record("inline_style", "dropped", i + 1)
        }
        r.record("text_parts", "unverified", i + 1)
      }
    }
  } else {
    r.record("output_parse", "unverified", 0)
  }
  finish(output, r, opts.strict)
}
