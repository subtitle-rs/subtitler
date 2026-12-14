use crate::error::SubtitleError;
use crate::model::{Format, Subtitle, SubtitleFile, TextPart};
use crate::types::AnyResult;
use crate::utils::{format_timestamp, parse_timestamps};
use regex::Regex;
#[cfg(feature = "http")]
use reqwest;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use std::borrow::Cow;
use std::sync::LazyLock;
#[cfg(not(target_arch = "wasm32"))]
use tokio::io::AsyncWriteExt;

static RE_VTT_TAG: LazyLock<Regex> = LazyLock::new(|| {
  Regex::new(concat!(
    r"<v(?:\s+\w+)?>|</v>|",
    r"</?(?:b|i|u|c)(?:\.[^>]*)?>"
  ))
  .unwrap()
});

fn escape_cue_text(text: &str) -> Cow<'_, str> {
  if !text.bytes().any(|b| matches!(b, b'&' | b'<' | b'>')) {
    return Cow::Borrowed(text);
  }
  Cow::Owned(
    text
      .replace('&', "&amp;")
      .replace('<', "&lt;")
      .replace('>', "&gt;"),
  )
}

fn unescape_cue_text(text: &str) -> Cow<'_, str> {
  if !text.contains('&') {
    return Cow::Borrowed(text);
  }
  Cow::Owned(
    text
      .replace("&lt;", "<")
      .replace("&gt;", ">")
      .replace("&amp;", "&"),
  )
}

#[derive(Debug, PartialEq)]
enum Phase {
  Header,
  Cue,
  Timestamp,
  Text,
  VttComment,
}

fn extract_text_parts(text: &str) -> (String, SmallVec<[TextPart; 4]>) {
  // Pre-allocate capacity to avoid reallocations
  let mut parts = SmallVec::with_capacity(4); // Most subtitles have <4 styled parts
  let mut plain = String::with_capacity(text.len());
  let mut bold = false;
  let mut italic = false;
  let mut underline = false;
  let mut voice: Option<String> = None;
  let mut last_end = 0;

  let re = &RE_VTT_TAG;

  for caps in re.find_iter(text) {
    let tag = caps.as_str();
    let start = caps.start();
    let end = caps.end();

    if start > last_end {
      let segment = unescape_cue_text(&text[last_end..start]);
      if !segment.is_empty() {
        plain.push_str(&segment);
        if bold || italic || underline || voice.is_some() {
          let mut part = TextPart::new(segment.as_ref(), bold, italic, underline);
          part.voice = voice.clone();
          parts.push(part);
        }
      }
    }

    match tag {
      "</v>" => voice = None,
      "</b>" | "</b.c1>" | "</b.c2>" => bold = false,
      "</i>" | "</i.c1>" | "</i.c2>" => italic = false,
      "</u>" | "</u.c1>" | "</u.c2>" => underline = false,
      "</c>" | "</c.c>" | "</c.c1>" | "</c.c2>" => {}
      _ if tag.starts_with("<v") => {
        // Extract speaker name: <v Alice> → "Alice", <v> → "unknown"
        let inner = &tag[2..tag.len().saturating_sub(1)];
        let name = inner.split_whitespace().next().unwrap_or("unknown");
        voice = Some(name.to_string());
      }
      _ if tag.starts_with("<b") => bold = true,
      _ if tag.starts_with("<i") => italic = true,
      _ if tag.starts_with("<u") => underline = true,
      _ => {}
    }

    last_end = end;
  }

  if last_end < text.len() {
    let segment = unescape_cue_text(&text[last_end..]);
    plain.push_str(&segment);
    if bold || italic || underline || voice.is_some() {
      let mut part = TextPart::new(segment.as_ref(), bold, italic, underline);
      part.voice = voice.clone();
      parts.push(part);
    }
  }

  if parts.is_empty() {
    plain = unescape_cue_text(text).into_owned();
  }

  (plain, parts)
}

/// A lossless-preserving WebVTT document.
///
/// The legacy [`SubtitleFile::Vtt`] view stores only an optional header and
/// parsed cues. This document-level view additionally keeps non-cue blocks
/// (`STYLE`, `REGION`, `NOTE`) and arbitrary cue identifiers so a
/// VTT → `VttDocument` → VTT round trip does not silently drop them.
///
/// Cue text is kept as the original VTT payload here. Use
/// [`VttCue::to_subtitle`] to get the same best-effort styled view as the
/// legacy parser.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct VttDocument {
  /// The first block, including the `WEBVTT` signature and any header lines.
  #[serde(skip_serializing_if = "Option::is_none")]
  pub header: Option<String>,
  /// Raw non-cue blocks in source order.
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub blocks: Vec<VttBlock>,
  /// Cues in source order.
  #[serde(default)]
  pub cues: Vec<VttCue>,
}

/// A raw WebVTT non-cue block.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub enum VttBlock {
  Style(String),
  Region(String),
  Note(String),
}

impl VttBlock {
  pub fn raw(&self) -> &str {
    match self {
      Self::Style(raw) | Self::Region(raw) | Self::Note(raw) => raw,
    }
  }
}

/// A WebVTT cue with its identifier and original payload text retained.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct VttCue {
  #[serde(skip_serializing_if = "Option::is_none")]
  pub id: Option<String>,
  pub start: u64,
  pub end: u64,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub settings: Option<String>,
  /// Original VTT cue payload (entities and tags are not decoded here).
  pub text: String,
}

impl VttCue {
  /// Convert to the common [`Subtitle`] view using the legacy best-effort
  /// text-part extraction. Unknown/advanced VTT constructs stay in `text`
  /// and this conversion does not claim to preserve them.
  pub fn to_subtitle(&self) -> Subtitle {
    let mut subtitle = Subtitle::new(self.start, self.end, &self.text);
    subtitle.index = self.id.as_deref().and_then(|id| id.parse().ok());
    subtitle.settings = self.settings.clone();
    let (plain, parts) = extract_text_parts(&self.text);
    subtitle.text = plain;
    subtitle.text_parts = parts;
    subtitle
  }
}

impl VttDocument {
  /// Return the common header + cues view used by the legacy API.
  pub fn to_subtitle_file(&self) -> SubtitleFile {
    SubtitleFile::Vtt {
      header: self.header.clone(),
      subtitles: self.cues.iter().map(VttCue::to_subtitle).collect(),
    }
  }
}

fn is_vtt_block_keyword(line: &str, keyword: &str) -> bool {
  line == keyword
    || line
      .strip_prefix(keyword)
      .is_some_and(|rest| rest.starts_with(' ') || rest.starts_with('\t'))
}

/// Parse a WebVTT document while retaining STYLE/REGION/NOTE blocks and
/// arbitrary cue identifiers. This is an additive entry point; the legacy
/// [`parse_content`] API keeps its previous behaviour.
pub fn parse_document(content: &str) -> AnyResult<VttDocument> {
  let content = content.strip_prefix('\u{FEFF}').unwrap_or(content);
  let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
  let raw_blocks: Vec<&str> = normalized
    .split("\n\n")
    .map(|block| block.trim_matches('\n'))
    .filter(|block| !block.trim().is_empty())
    .collect();

  let Some((first, rest)) = raw_blocks.split_first() else {
    return Err(
      SubtitleError::InvalidFormat {
        format: Format::Vtt,
        reason: "missing WEBVTT header".to_string(),
      }
      .into(),
    );
  };
  if !first.trim_start().starts_with("WEBVTT") {
    return Err(
      SubtitleError::InvalidFormat {
        format: Format::Vtt,
        reason: "missing WEBVTT header".to_string(),
      }
      .into(),
    );
  }

  let mut document = VttDocument {
    header: Some((*first).to_string()),
    blocks: Vec::new(),
    cues: Vec::new(),
  };

  for raw in rest {
    let mut lines = raw.lines();
    let Some(first_line) = lines.next() else {
      continue;
    };
    let first_line = first_line.trim_end();

    if is_vtt_block_keyword(first_line, "STYLE") {
      document.blocks.push(VttBlock::Style((*raw).to_string()));
      continue;
    }
    if is_vtt_block_keyword(first_line, "REGION") {
      document.blocks.push(VttBlock::Region((*raw).to_string()));
      continue;
    }
    if is_vtt_block_keyword(first_line, "NOTE") {
      document.blocks.push(VttBlock::Note((*raw).to_string()));
      continue;
    }

    let (id, timing_line, text_lines): (Option<&str>, &str, Vec<&str>) =
      if first_line.contains("-->") {
        (None, first_line, lines.collect())
      } else {
        let Some(timing_line) = lines.next() else {
          return Err(
            SubtitleError::UnexpectedLine {
              format: Format::Vtt,
              row: 0,
              expected: "timestamp",
              got: raw.to_string(),
            }
            .into(),
          );
        };
        if !timing_line.contains("-->") {
          return Err(
            SubtitleError::UnexpectedLine {
              format: Format::Vtt,
              row: 0,
              expected: "timestamp",
              got: timing_line.to_string(),
            }
            .into(),
          );
        }
        (Some(first_line), timing_line.trim_end(), lines.collect())
      };

    let timestamp = parse_timestamps(timing_line.trim(), Format::Vtt)?;
    document.cues.push(VttCue {
      id: id.map(ToString::to_string),
      start: timestamp.start,
      end: timestamp.end,
      settings: timestamp.settings,
      text: text_lines.join("\n"),
    });
  }

  Ok(document)
}

/// Serialize a [`VttDocument`] back to WebVTT text, preserving its blocks,
/// identifiers, original cue settings, and payload text.
pub fn to_string_document(document: &VttDocument) -> String {
  let mut parts: Vec<String> = Vec::with_capacity(document.blocks.len() + document.cues.len() + 1);
  parts.push(
    document
      .header
      .clone()
      .unwrap_or_else(|| "WEBVTT".to_string()),
  );
  parts.extend(document.blocks.iter().map(|block| block.raw().to_string()));
  for cue in &document.cues {
    let mut cue_text = String::new();
    if let Some(id) = &cue.id {
      cue_text.push_str(id);
      cue_text.push('\n');
    }
    cue_text.push_str(&format!(
      "{} --> {}",
      format_timestamp(cue.start, "WebVTT"),
      format_timestamp(cue.end, "WebVTT")
    ));
    if let Some(settings) = &cue.settings {
      cue_text.push(' ');
      cue_text.push_str(settings);
    }
    cue_text.push('\n');
    cue_text.push_str(&cue.text);
    parts.push(cue_text);
  }
  let mut output = parts.join("\n\n");
  if !output.ends_with('\n') {
    output.push('\n');
  }
  output
}

fn parse(content: &str) -> Result<(Option<String>, Vec<Subtitle>), SubtitleError> {
  let estimated_subs = (content.len() / 200).max(16);
  let mut subtitles: Vec<Subtitle> = Vec::with_capacity(estimated_subs);
  let mut current_subtitle: Option<Subtitle> = None;
  let mut phase = Phase::Header;
  let mut header_lines: Vec<&str> = Vec::new();
  let mut header: Option<String> = None;

  for (row_idx, line) in content.lines().enumerate() {
    let row = row_idx + 1;
    let mut trimmed = line.trim();
    if row == 1 && trimmed.starts_with('\u{FEFF}') {
      trimmed = trimmed.trim_start_matches('\u{FEFF}');
    }

    if trimmed.is_empty() {
      if let Some(mut sub) = current_subtitle.take() {
        let (plain, parts) = extract_text_parts(&sub.text);
        sub.text = plain;
        sub.text_parts = parts;
        subtitles.push(sub);
      }
      if phase == Phase::Header && !header_lines.is_empty() {
        header = Some(header_lines.join("\n"));
        header_lines.clear();
      }
      phase = Phase::Cue;
      continue;
    }

    match phase {
      Phase::Header => {
        header_lines.push(trimmed);
      }
      Phase::VttComment => {
        // Inside a NOTE block — skip all content until blank line (handled above)
      }
      Phase::Cue => {
        if trimmed.starts_with("WEBVTT") {
        } else if trimmed.starts_with("NOTE")
          || is_vtt_block_keyword(trimmed, "STYLE")
          || is_vtt_block_keyword(trimmed, "REGION")
        {
          phase = Phase::VttComment;
        } else if trimmed.contains("-->") {
          let timestamp = parse_timestamps(trimmed, Format::Vtt)?;
          let mut subtitle = Subtitle::new(timestamp.start, timestamp.end, "");
          subtitle.settings = timestamp.settings;
          current_subtitle = Some(subtitle);
          phase = Phase::Text;
        } else {
          let index = trimmed.parse::<usize>().ok();
          let mut subtitle = Subtitle::new(0, 0, "");
          subtitle.index = index;
          current_subtitle = Some(subtitle);
          phase = Phase::Timestamp;
        }
      }
      Phase::Timestamp => {
        if let Some(sub) = &mut current_subtitle {
          if trimmed.contains("-->") {
            let timestamp = parse_timestamps(trimmed, Format::Vtt)?;
            sub.start = timestamp.start;
            sub.end = timestamp.end;
            sub.settings = timestamp.settings;
            phase = Phase::Text;
          } else {
            return Err(SubtitleError::UnexpectedLine {
              format: Format::Vtt,
              row,
              expected: "timestamp",
              got: trimmed.to_string(),
            });
          }
        }
      }
      Phase::Text => {
        if let Some(sub) = &mut current_subtitle {
          if !sub.text.is_empty() {
            sub.text.push('\n');
          }
          sub.text.push_str(trimmed);
        }
      }
    }
  }

  if let Some(mut sub) = current_subtitle {
    let (plain, parts) = extract_text_parts(&sub.text);
    sub.text = plain;
    sub.text_parts = parts;
    subtitles.push(sub);
  }

  // Finalize header if still in header phase and has content
  if header.is_none() && !header_lines.is_empty() {
    header = Some(header_lines.join("\n"));
  }

  Ok((header, subtitles))
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn parse_file(path: impl AsRef<std::path::Path>) -> AnyResult<SubtitleFile> {
  let text = tokio::fs::read_to_string(path).await?;
  parse_content(&text)
}

pub fn parse_bytes(data: &[u8]) -> AnyResult<SubtitleFile> {
  let text = crate::encoding::decode_to_string(data)?;
  parse_content(&text)
}

pub fn parse_bytes_full(data: &[u8]) -> AnyResult<(Option<String>, Vec<Subtitle>)> {
  let text = crate::encoding::decode_to_string(data)?;
  Ok(parse(&text)?)
}

#[cfg(feature = "http")]
pub async fn parse_url(url: &str) -> AnyResult<SubtitleFile> {
  let response = reqwest::get(url).await?;
  let content = response.text().await?;
  parse_content(&content)
}

pub fn parse_content(content: &str) -> AnyResult<SubtitleFile> {
  let (header, subtitles) = parse(content)?;
  Ok(SubtitleFile::Vtt { header, subtitles })
}

pub fn parse_content_full(content: &str) -> AnyResult<(Option<String>, Vec<Subtitle>)> {
  Ok(parse(content)?)
}

pub fn detect_format(data: &[u8]) -> Option<crate::model::Format> {
  if let Some(text) = crate::encoding::try_decode_for_detection(data) {
    if text.trim().starts_with("WEBVTT") {
      return Some(crate::model::Format::Vtt);
    }
  }
  None
}

pub fn to_string(subtitles: &[Subtitle], header: Option<&str>) -> String {
  let mut content = if let Some(h) = header {
    format!("{}\n\n", h)
  } else {
    String::from("WEBVTT\n\n")
  };
  for (i, subtitle) in subtitles.iter().enumerate() {
    let position = i + 1;
    content.push_str(&position.to_string());
    content.push('\n');
    let mut timestamp = format!(
      "{} --> {}",
      format_timestamp(subtitle.start, "WebVTT"),
      format_timestamp(subtitle.end, "WebVTT")
    );
    if let Some(ref settings) = subtitle.settings {
      timestamp = format!("{} {}", timestamp, settings);
    }
    content.push_str(&timestamp);
    content.push('\n');
    content.push_str(&escape_cue_text(&subtitle.text));
    if i != subtitles.len() - 1 {
      content.push('\n');
      content.push('\n');
    }
  }
  if !subtitles.is_empty() {
    content.push('\n');
  }
  content
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn generate(
  subtitles: &[Subtitle],
  file_path: impl AsRef<std::path::Path>,
  policy: Option<crate::model::WritePolicy>,
) -> AnyResult<String> {
  let content = to_string(subtitles, None);
  let path = file_path.as_ref();
  crate::io::write_with_policy(path, content.as_bytes(), policy).await?;
  Ok(path.to_string_lossy().into_owned())
}

/// Write subtitles to an async writer streamingly (no full-string allocation).
#[cfg(not(target_arch = "wasm32"))]
pub async fn write_stream<W: tokio::io::AsyncWrite + Unpin>(
  subtitles: &[Subtitle],
  header: Option<&str>,
  writer: &mut W,
) -> Result<(), SubtitleError> {
  // Write WEBVTT header
  match header {
    Some(h) => {
      writer.write_all(h.as_bytes()).await?;
      writer.write_all(b"\n\n").await?;
    }
    None => {
      writer.write_all(b"WEBVTT\n\n").await?;
    }
  }

  for (i, sub) in subtitles.iter().enumerate() {
    let index = sub.index.unwrap_or(i + 1);
    let start = format_timestamp(sub.start, "WebVTT");
    let end = format_timestamp(sub.end, "WebVTT");

    writer.write_all(format!("{}\n", index).as_bytes()).await?;
    writer
      .write_all(format!("{} --> {}\n", start, end).as_bytes())
      .await?;
    writer
      .write_all(escape_cue_text(&sub.text).as_bytes())
      .await?;
    writer.write_all(b"\n\n").await?;
  }
  writer.flush().await?;
  Ok(())
}

/// Streaming VTT parser. Processes content incrementally, yielding subtitles
/// one at a time without allocating a Vec.
pub fn parse_stream<'a>(content: &'a str) -> VttStream<'a> {
  VttStream::new(content)
}

#[derive(Debug)]
pub struct VttStream<'a> {
  lines: std::str::Lines<'a>,
  phase: Phase,
  current_subtitle: Option<Subtitle>,
  row: usize,
  header_lines: Vec<&'a str>,
  in_note: bool,
}

impl<'a> VttStream<'a> {
  fn new(content: &'a str) -> Self {
    VttStream {
      lines: content.lines(),
      phase: Phase::Header,
      current_subtitle: None,
      row: 0,
      header_lines: Vec::new(),
      in_note: false,
    }
  }

  pub fn header(&self) -> Option<String> {
    if self.header_lines.is_empty() {
      None
    } else {
      Some(self.header_lines.join("\n"))
    }
  }
}

impl<'a> Iterator for VttStream<'a> {
  type Item = AnyResult<Subtitle>;

  fn next(&mut self) -> Option<Self::Item> {
    for line in self.lines.by_ref() {
      self.row += 1;
      let trimmed = line.trim();

      if self.row == 1 && !trimmed.is_empty() && trimmed.starts_with('\u{FEFF}') {
        continue;
      }

      if trimmed.is_empty() {
        if let Some(mut sub) = self.current_subtitle.take() {
          let (plain, parts) = extract_text_parts(&sub.text);
          sub.text = plain;
          sub.text_parts = parts;
          self.phase = Phase::Cue;
          return Some(Ok(sub));
        }
        if self.phase == Phase::Header && !self.header_lines.is_empty() {
          self.phase = Phase::Cue;
        }
        self.phase = Phase::Cue;
        self.in_note = false;
        continue;
      }

      match self.phase {
        Phase::Header => {
          self.header_lines.push(trimmed);
        }
        Phase::VttComment => {}
        Phase::Cue => {
          if trimmed.starts_with("WEBVTT") {
            self.phase = Phase::Cue;
          } else if trimmed.starts_with("NOTE")
            || is_vtt_block_keyword(trimmed, "STYLE")
            || is_vtt_block_keyword(trimmed, "REGION")
          {
            self.phase = Phase::VttComment;
            self.in_note = true;
          } else if trimmed.contains("-->") {
            match parse_timestamps(trimmed, Format::Vtt) {
              Ok(timestamp) => {
                let mut subtitle = Subtitle::new(timestamp.start, timestamp.end, "");
                subtitle.settings = timestamp.settings;
                self.current_subtitle = Some(subtitle);
                self.phase = Phase::Text;
              }
              Err(e) => return Some(Err(e.into())),
            }
          } else {
            let index = trimmed.parse::<usize>().ok();
            let mut subtitle = Subtitle::new(0, 0, "");
            subtitle.index = index;
            self.current_subtitle = Some(subtitle);
            self.phase = Phase::Timestamp;
          }
        }
        Phase::Timestamp => {
          if let Some(sub) = &mut self.current_subtitle {
            if trimmed.contains("-->") {
              match parse_timestamps(trimmed, Format::Vtt) {
                Ok(timestamp) => {
                  sub.start = timestamp.start;
                  sub.end = timestamp.end;
                  sub.settings = timestamp.settings;
                  self.phase = Phase::Text;
                }
                Err(e) => return Some(Err(e.into())),
              }
            }
          }
        }
        Phase::Text => {
          if let Some(sub) = &mut self.current_subtitle {
            if !sub.text.is_empty() {
              sub.text.push('\n');
            }
            sub.text.push_str(trimmed);
          }
        }
      }
    }

    if let Some(mut sub) = self.current_subtitle.take() {
      let (plain, parts) = extract_text_parts(&sub.text);
      sub.text = plain;
      sub.text_parts = parts;
      return Some(Ok(sub));
    }

    None
  }
}

impl<'a> crate::model::StreamingParser for VttStream<'a> {}

#[cfg(test)]
mod tests {
  use super::*;
  use crate::model::{Subtitle, SubtitleFormat};
  #[allow(dead_code)]
  fn make_subtitle(index: Option<usize>, start: u64, end: u64, text: &str) -> Subtitle {
    Subtitle {
      index,
      start,
      end,
      text: text.to_string(),
      settings: None,
      text_parts: SmallVec::new(),
      style: None,
      actor: None,
      is_comment: false,
      style_props: None,
      position: None,
    }
  }

  #[test]
  fn test_parse_basic_vtt() {
    let content = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500\nHello!\n\n2\n00:00:04.000 --> 00:00:06.500\nWorld!\n\n";
    let result = parse_content(content).unwrap();
    assert_eq!(result.subtitles().len(), 2);
    assert_eq!(
      result.subtitles()[0],
      make_subtitle(Some(1), 1000, 3500, "Hello!")
    );
    assert_eq!(
      result.subtitles()[1],
      make_subtitle(Some(2), 4000, 6500, "World!")
    );
  }

  #[test]
  fn test_parse_multiline_text() {
    let content = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500\nLine one\nLine two\n\n";
    let result = parse_content(content).unwrap();
    assert_eq!(result.subtitles().len(), 1);
    assert_eq!(result.subtitles()[0].text, "Line one\nLine two");
  }

  #[test]
  fn test_parse_with_settings() {
    let content = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500 align:start\nHello!\n\n";
    let result = parse_content(content).unwrap();
    assert_eq!(result.subtitles().len(), 1);
    assert_eq!(
      result.subtitles()[0].settings,
      Some("align:start".to_string())
    );
  }

  #[test]
  fn test_parse_no_cue_id() {
    let content = "WEBVTT\n\n00:00:01.000 --> 00:00:03.500\nNo cue id\n\n";
    let result = parse_content(content).unwrap();
    assert_eq!(result.subtitles().len(), 1);
    assert_eq!(result.subtitles()[0].text, "No cue id");
    assert_eq!(result.subtitles()[0].index, None);
  }

  #[test]
  fn test_parse_document_preserves_blocks_and_identifiers() {
    let content = "WEBVTT - test\nKind: captions\n\nSTYLE\n::cue { color: lime }\n\nREGION\nid:r1\nwidth:40%\n\nNOTE keep me\n\nintro-1\n00:00:01.000 --> 00:00:03.500 line:0 position:20% align:start\n<v Alice>Hello &amp; <b>bye</b></v>\n";
    let document = parse_document(content).unwrap();
    assert_eq!(document.blocks.len(), 3);
    assert!(matches!(&document.blocks[0], VttBlock::Style(raw) if raw.contains("::cue")));
    assert!(matches!(&document.blocks[1], VttBlock::Region(raw) if raw.contains("id:r1")));
    assert!(matches!(&document.blocks[2], VttBlock::Note(raw) if raw.contains("keep me")));
    assert_eq!(document.cues.len(), 1);
    assert_eq!(document.cues[0].id.as_deref(), Some("intro-1"));
    assert_eq!(
      document.cues[0].settings.as_deref(),
      Some("line:0 position:20% align:start")
    );
    assert_eq!(document.cues[0].text, "<v Alice>Hello &amp; <b>bye</b></v>");
    assert_eq!(to_string_document(&document), content);
  }

  #[test]
  fn test_legacy_parser_skips_style_and_region_blocks() {
    let content = "WEBVTT\n\nSTYLE\n::cue { color: lime }\n\nREGION\nid:r1\nwidth:40%\n\n00:00:01.000 --> 00:00:02.000\nHello\n";
    let file = parse_content(content).unwrap();
    assert_eq!(file.subtitles().len(), 1);
    assert_eq!(file.subtitles()[0].text, "Hello");
  }

  #[test]
  fn test_parse_document_round_trip_normalizes_crlf() {
    let content =
      "WEBVTT\r\n\r\nNOTE hi\r\n\r\ncue-7\r\n00:00:01.000 --> 00:00:02.000\r\nOne\r\nTwo\r\n";
    let document = parse_document(content).unwrap();
    let round_tripped = to_string_document(&document);
    assert!(round_tripped.contains("NOTE hi\n\ncue-7\n"));
    assert_eq!(parse_document(&round_tripped).unwrap(), document);
  }

  #[test]
  fn test_document_cue_converts_to_legacy_subtitle_view() {
    let document =
      parse_document("WEBVTT\n\n42\n00:00:01.000 --> 00:00:02.000\n<v Alice>Hi</v>\n").unwrap();
    let file = document.to_subtitle_file();
    let subtitle = &file.subtitles()[0];
    assert_eq!(subtitle.index, Some(42));
    assert_eq!(subtitle.text, "Hi");
    assert_eq!(subtitle.text_parts[0].voice.as_deref(), Some("Alice"));
  }

  #[test]
  fn test_parse_document_rejects_missing_header() {
    let error = parse_document("00:00:01.000 --> 00:00:02.000\nHi\n").unwrap_err();
    assert!(error.to_string().contains("missing WEBVTT header"));
  }

  #[test]
  fn test_parse_start_at_zero() {
    let content = "WEBVTT\n\n1\n00:00:00.000 --> 00:00:03.500\nFrom zero\n\n";
    let result = parse_content(content).unwrap();
    assert_eq!(result.subtitles().len(), 1);
    assert_eq!(result.subtitles()[0].start, 0);
  }

  #[cfg(not(target_arch = "wasm32"))]
  #[tokio::test]
  async fn test_round_trip() {
    let original = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500\nHello\n\n2\n00:00:04.000 --> 00:00:06.500\nWorld\n\n";
    let subtitles = parse_content(original).unwrap();
    let path = "test_round_trip_vtt.vtt";
    generate(subtitles.subtitles(), path, None).await.unwrap();
    let parsed_back = parse_file(path).await.unwrap();
    let _ = std::fs::remove_file(path);
    assert_eq!(subtitles.subtitles(), parsed_back.subtitles());
  }

  #[test]
  fn test_parse_with_metadata_header() {
    let content =
      "WEBVTT\nKind: captions\nLanguage: en\n\n1\n00:00:01.000 --> 00:00:03.500\nHello\n\n";
    let result = parse_content(content).unwrap();
    assert_eq!(result.subtitles().len(), 1);
    assert_eq!(result.subtitles()[0].text, "Hello");
  }

  #[test]
  fn test_parse_missing_timestamp_error() {
    let content = "WEBVTT\n\n1\nnot a timestamp\n\n";
    let result = parse_content(content);
    assert!(result.is_err());
  }

  #[test]
  fn test_parse_bold_tag() {
    let content = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500\n<b>bold</b>\n\n";
    let result = parse_content(content).unwrap();
    assert!(result.subtitles()[0].text_parts[0].bold());
  }

  #[test]
  fn test_parse_voice_tag() {
    let content = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500\n<v Alice>Hello</v>\n\n";
    let result = parse_content(content).unwrap();
    assert_eq!(result.subtitles()[0].text, "Hello");
    assert_eq!(result.subtitles()[0].text_parts.len(), 1);
    assert!(result.subtitles()[0].text_parts[0].voice.is_some());
  }

  #[test]
  fn test_parse_bytes() {
    let data = b"WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500\nHello\n\n";
    let result = parse_bytes(data.as_ref()).unwrap();
    assert_eq!(result.subtitles().len(), 1);
    assert_eq!(result.subtitles()[0].text, "Hello");
  }
  #[cfg(feature = "vtt")]
  #[test]
  fn test_detect_format() {
    let data = b"WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500\nHello\n\n";
    assert_eq!(detect_format(data), Some(crate::model::Format::Vtt));
  }

  #[test]
  fn test_parse_note_block() {
    // NOTE blocks must be skipped, and subtitles after them must still parse
    let content = "WEBVTT\n\nNOTE\nThis is a comment\nspanning multiple lines\n\n1\n00:00:01.000 --> 00:00:03.500\nAfter note\n\n";
    let result = parse_content(content).unwrap();
    assert_eq!(
      result.subtitles().len(),
      1,
      "subtitle after NOTE block was lost"
    );
    assert_eq!(result.subtitles()[0].text, "After note");
  }

  #[test]
  fn test_parse_voice_speaker_name() {
    let content = "WEBVTT\n\n1\n00:00:01.000 --> 00:00:03.500\n<v Alice>Hello</v>\n\n";
    let result = parse_content(content).unwrap();
    assert_eq!(
      result.subtitles()[0].text_parts[0].voice,
      Some("Alice".to_string())
    );
  }

  #[test]
  fn test_parse_bytes_full_preserves_header() {
    let data =
      b"WEBVTT\nKind: captions\nLanguage: en\n\n1\n00:00:01.000 --> 00:00:03.500\nHello\n\n";
    let (header, subs) = parse_bytes_full(data.as_ref()).unwrap();
    assert!(header.as_deref().unwrap().contains("Kind: captions"));
    assert_eq!(subs.len(), 1);
  }

  #[test]
  fn test_roundtrip_escapes_tag_like_text() {
    // Found by proptest: literal "<u>一" previously reparsed as "一".
    let sub = Subtitle::new(0, 1000, "<u>一 & <b>");
    let s = to_string(std::slice::from_ref(&sub), None);
    assert!(s.contains("&lt;u&gt;一 &amp; &lt;b&gt;"), "got: {}", s);
    let parsed = parse_content(&s).unwrap();
    assert_eq!(parsed.subtitles()[0].text, "<u>一 & <b>");
  }

  #[test]
  fn test_parse_unescapes_entities() {
    let content =
      "WEBVTT\n\n1\n00:00:00.000 --> 00:00:01.000\n&lt;i&gt;not italic&lt;/i&gt; &amp; more\n\n";
    let parsed = parse_content(content).unwrap();
    let sub = &parsed.subtitles()[0];
    assert_eq!(sub.text, "<i>not italic</i> & more");
    assert!(sub.text_parts.is_empty());
  }

  #[test]
  fn test_real_tags_still_parse_alongside_entities() {
    let content = "WEBVTT\n\n1\n00:00:00.000 --> 00:00:01.000\n<i>real</i> &lt;fake&gt;\n\n";
    let parsed = parse_content(content).unwrap();
    let sub = &parsed.subtitles()[0];
    assert_eq!(sub.text, "real <fake>");
    assert_eq!(sub.text_parts.len(), 1);
    assert!(sub.text_parts[0].italic());
    assert_eq!(sub.text_parts[0].text, "real");
  }
}
