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

  /// Parse the raw cue payload into a structured cue-text tree.
  ///
  /// Unlike [`to_subtitle`](Self::to_subtitle), this view keeps the WebVTT
  /// constructs that have no equivalent in the common `Subtitle` model:
  /// class names, language and voice annotations, ruby text, and cue
  /// timestamps.
  pub fn text_tree(&self) -> VttCueText {
    VttCueText::parse(&self.text)
  }
}

/// Structured WebVTT cue text.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct VttCueText {
  pub nodes: Vec<VttNode>,
}

/// A node in the WebVTT cue-text tree.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub enum VttNode {
  Text(String),
  Timestamp { ms: u64 },
  Element(VttElement),
}

/// A WebVTT cue-text span.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct VttElement {
  pub tag: VttTag,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub classes: Vec<String>,
  #[serde(skip_serializing_if = "Option::is_none")]
  pub annotation: Option<String>,
  #[serde(default, skip_serializing_if = "Vec::is_empty")]
  pub children: Vec<VttNode>,
}

/// Known WebVTT cue-text tags plus a preserved unknown tag name.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub enum VttTag {
  Bold,
  Italic,
  Underline,
  Class,
  Ruby,
  RubyText,
  Voice,
  Language,
  Other(String),
}

impl VttTag {
  fn from_name(name: &str) -> Option<Self> {
    match name.to_ascii_lowercase().as_str() {
      "b" => Some(Self::Bold),
      "i" => Some(Self::Italic),
      "u" => Some(Self::Underline),
      "c" => Some(Self::Class),
      "ruby" => Some(Self::Ruby),
      "rt" => Some(Self::RubyText),
      "v" => Some(Self::Voice),
      "lang" => Some(Self::Language),
      _ if !name.is_empty()
        && name
          .chars()
          .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') =>
      {
        Some(Self::Other(name.to_string()))
      }
      _ => None,
    }
  }

  pub fn name(&self) -> &str {
    match self {
      Self::Bold => "b",
      Self::Italic => "i",
      Self::Underline => "u",
      Self::Class => "c",
      Self::Ruby => "ruby",
      Self::RubyText => "rt",
      Self::Voice => "v",
      Self::Language => "lang",
      Self::Other(name) => name,
    }
  }
}

impl VttCueText {
  /// Parse a cue payload into text, timestamp, and element nodes.
  pub fn parse(payload: &str) -> Self {
    let mut pos = 0;
    Self {
      nodes: parse_vtt_nodes(payload, &mut pos, None),
    }
  }

  /// Serialize the tree back to WebVTT cue-text syntax.
  pub fn to_vtt_string(&self) -> String {
    let mut output = String::new();
    write_vtt_nodes(&self.nodes, &mut output);
    output
  }

  /// Return the visible text with entities decoded and tags omitted.
  pub fn to_plain_text(&self) -> String {
    fn walk(nodes: &[VttNode], output: &mut String) {
      for node in nodes {
        match node {
          VttNode::Text(text) => output.push_str(text),
          VttNode::Timestamp { .. } => {}
          VttNode::Element(element) => walk(&element.children, output),
        }
      }
    }
    let mut output = String::new();
    walk(&self.nodes, &mut output);
    output
  }
}

fn push_vtt_text(nodes: &mut Vec<VttNode>, text: &str) {
  if text.is_empty() {
    return;
  }
  if let Some(VttNode::Text(existing)) = nodes.last_mut() {
    existing.push_str(text);
  } else {
    nodes.push(VttNode::Text(text.to_string()));
  }
}

pub(crate) fn decode_vtt_entities(raw: &str) -> String {
  if !raw.contains('&') {
    return raw.to_string();
  }
  let mut output = String::with_capacity(raw.len());
  let mut rest = raw;
  while let Some(index) = rest.find('&') {
    output.push_str(&rest[..index]);
    let after = &rest[index..];
    let decoded = after.find(';').and_then(|semi| {
      let entity = &after[1..semi];
      let ch = match entity {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "nbsp" => Some('\u{00A0}'),
        "lrm" => Some('\u{200E}'),
        "rlm" => Some('\u{200F}'),
        _ if entity.starts_with("#x") || entity.starts_with("#X") => {
          u32::from_str_radix(&entity[2..], 16)
            .ok()
            .and_then(char::from_u32)
        }
        _ if entity.starts_with('#') => entity[1..].parse::<u32>().ok().and_then(char::from_u32),
        _ => None,
      };
      ch.map(|ch| (ch, semi + 1))
    });
    if let Some((ch, consumed)) = decoded {
      output.push(ch);
      rest = &after[consumed..];
    } else {
      output.push('&');
      rest = &after[1..];
    }
  }
  output.push_str(rest);
  output
}

fn is_vtt_timestamp_token(token: &str) -> bool {
  !token.is_empty()
    && token
      .bytes()
      .all(|b| b.is_ascii_digit() || b == b':' || b == b'.')
    && token.contains(':')
}

fn parse_vtt_start_tag(token: &str) -> Option<(VttTag, Vec<String>, Option<String>)> {
  let mut parts = token.splitn(2, char::is_whitespace);
  let head = parts.next().unwrap_or_default();
  let mut name_parts = head.split('.');
  let name = name_parts.next().unwrap_or_default();
  let tag = VttTag::from_name(name)?;
  let classes = name_parts
    .filter(|class| !class.is_empty())
    .map(decode_vtt_entities)
    .collect();
  let annotation = parts
    .next()
    .map(str::trim)
    .filter(|annotation| !annotation.is_empty())
    .map(decode_vtt_entities);
  Some((tag, classes, annotation))
}

fn parse_vtt_nodes(payload: &str, pos: &mut usize, end_tag: Option<&str>) -> Vec<VttNode> {
  let mut nodes = Vec::new();
  while *pos < payload.len() {
    let Some(relative) = payload[*pos..].find('<') else {
      push_vtt_text(&mut nodes, &decode_vtt_entities(&payload[*pos..]));
      *pos = payload.len();
      break;
    };
    if relative > 0 {
      push_vtt_text(
        &mut nodes,
        &decode_vtt_entities(&payload[*pos..*pos + relative]),
      );
      *pos += relative;
    }

    let Some(relative_end) = payload[*pos + 1..].find('>') else {
      push_vtt_text(&mut nodes, &decode_vtt_entities(&payload[*pos..]));
      *pos = payload.len();
      break;
    };
    let end = *pos + 1 + relative_end;
    let inside = &payload[*pos + 1..end];

    if let Some(closing) = inside.strip_prefix('/') {
      *pos = end + 1;
      let close_name = closing.trim().split('.').next().unwrap_or_default();
      if end_tag.is_some_and(|expected| expected.eq_ignore_ascii_case(close_name)) {
        break;
      }
      continue;
    }

    if is_vtt_timestamp_token(inside) {
      if let Ok(ms) = crate::utils::parse_timestamp(inside, Format::Vtt) {
        nodes.push(VttNode::Timestamp { ms });
        *pos = end + 1;
        continue;
      }
    }

    if let Some((tag, classes, annotation)) = parse_vtt_start_tag(inside) {
      *pos = end + 1;
      let children = parse_vtt_nodes(payload, pos, Some(tag.name()));
      nodes.push(VttNode::Element(VttElement {
        tag,
        classes,
        annotation,
        children,
      }));
      continue;
    }

    // A `<` that does not start a valid cue-text tag is literal text.
    push_vtt_text(&mut nodes, "<");
    *pos += 1;
  }
  nodes
}

fn write_vtt_nodes(nodes: &[VttNode], output: &mut String) {
  for node in nodes {
    match node {
      VttNode::Text(text) => output.push_str(&escape_cue_text(text)),
      VttNode::Timestamp { ms } => {
        output.push('<');
        output.push_str(&format_timestamp(*ms, "WebVTT"));
        output.push('>');
      }
      VttNode::Element(element) => {
        output.push('<');
        output.push_str(element.tag.name());
        for class in &element.classes {
          output.push('.');
          output.push_str(class);
        }
        if let Some(annotation) = &element.annotation {
          output.push(' ');
          output.push_str(&escape_cue_text(annotation));
        }
        output.push('>');
        write_vtt_nodes(&element.children, output);
        output.push_str("</");
        output.push_str(element.tag.name());
        output.push('>');
      }
    }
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
  Ok(parse_ordered(content)?.0)
}

/// Keep block positions outside the public document so existing struct
/// literals remain compatible. Each position counts preceding cues.
pub(crate) fn parse_ordered(content: &str) -> AnyResult<(VttDocument, Vec<usize>)> {
  let mut positions = Vec::new();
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
    let Some(first_line_raw) = lines.next() else {
      continue;
    };
    let first_line = first_line_raw.trim_end();

    let block = if is_vtt_block_keyword(first_line, "STYLE") {
      Some(VttBlock::Style((*raw).to_string()))
    } else if is_vtt_block_keyword(first_line, "REGION") {
      Some(VttBlock::Region((*raw).to_string()))
    } else if is_vtt_block_keyword(first_line, "NOTE") {
      Some(VttBlock::Note((*raw).to_string()))
    } else {
      None
    };
    if let Some(block) = block {
      positions.push(document.cues.len());
      document.blocks.push(block);
      continue;
    }

    let first_line_is_timing =
      first_line.contains("-->") && parse_timestamps(first_line.trim(), Format::Vtt).is_ok();
    let (id, timing_line, text_lines): (Option<&str>, &str, Vec<&str>) = if first_line_is_timing {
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
      (
        Some(first_line_raw),
        timing_line.trim_end(),
        lines.collect(),
      )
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

  Ok((document, positions))
}

/// Serialize a [`VttDocument`] back to WebVTT text, preserving its blocks,
/// identifiers, original cue settings, and payload text.
pub fn to_string_document(document: &VttDocument) -> String {
  render_ordered(document, &[])
}

pub(crate) fn render_ordered(document: &VttDocument, positions: &[usize]) -> String {
  let mut parts: Vec<String> = Vec::with_capacity(document.blocks.len() + document.cues.len() + 1);
  parts.push(
    document
      .header
      .clone()
      .unwrap_or_else(|| "WEBVTT".to_string()),
  );
  let mut blocks = document.blocks.iter().enumerate().peekable();
  for (i, cue) in document.cues.iter().enumerate() {
    while let Some((_, block)) =
      blocks.next_if(|(j, _)| positions.get(*j).copied().unwrap_or(0) == i)
    {
      parts.push(block.raw().to_owned());
    }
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
  parts.extend(blocks.map(|(_, block)| block.raw().to_owned()));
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
        } else if trimmed.contains("-->") && parse_timestamps(trimmed, Format::Vtt).is_ok() {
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
          } else if trimmed.contains("-->") && parse_timestamps(trimmed, Format::Vtt).is_ok() {
            let timestamp =
              parse_timestamps(trimmed, Format::Vtt).expect("timing line was validated above");
            let mut subtitle = Subtitle::new(timestamp.start, timestamp.end, "");
            subtitle.settings = timestamp.settings;
            self.current_subtitle = Some(subtitle);
            self.phase = Phase::Text;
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
  fn test_document_preserves_whitespace_and_arrow_like_identifiers() {
    // Adapted from WPT webvtt/parsing/file-parsing/support/ids.test
    // (BSD-3-Clause; identifiers and timing cases only).
    let content = "WEBVTT\n\n leading space\n00:00:00.000 --> 00:00:01.000\ntext0\n\ntrailing space \n00:00:00.000 --> 00:00:01.000\ntext1\n\n-->\n00:00:00.000 --> 00:00:01.000\ntext2\n\nfoo-->\n00:00:00.000 --> 00:00:01.000\ntext3\n";
    let document = parse_document(content).unwrap();
    let ids: Vec<Option<&str>> = document.cues.iter().map(|cue| cue.id.as_deref()).collect();
    assert_eq!(
      ids,
      [
        Some(" leading space"),
        Some("trailing space "),
        Some("-->"),
        Some("foo-->")
      ]
    );
    assert_eq!(to_string_document(&document), content);
  }

  #[test]
  fn test_legacy_parser_accepts_arrow_like_first_line_as_identifier() {
    // Adapted from the first six cue blocks in WPT
    // webvtt/parsing/file-parsing/support/arrows.test (BSD-3-Clause).
    let content = "WEBVTT\n\n-->\n00:00:00.000 --> 00:00:01.000\ntext0\n\nfoo-->\n00:00:00.000 --> 00:00:01.000\ntext1\n";
    let file = parse_content(content).unwrap();
    assert_eq!(file.subtitles().len(), 2);
    assert_eq!(file.subtitles()[0].text, "text0");
    assert_eq!(file.subtitles()[1].text, "text1");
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
  fn test_cue_text_tree_preserves_rich_vtt_constructs() {
    let payload = "<c.red.bg_blue>Hello</c> <v Alice>Hi</v> <lang en>English</lang> <ruby>漢<rt>kan</rt></ruby>";
    let tree = VttCueText::parse(payload);
    assert_eq!(tree.to_vtt_string(), payload);
    assert_eq!(tree.to_plain_text(), "Hello Hi English 漢kan");

    let first = tree.nodes.first().expect("first node");
    let VttNode::Element(class_element) = first else {
      panic!("first node should be an element");
    };
    assert_eq!(class_element.tag, VttTag::Class);
    assert_eq!(class_element.classes, ["red", "bg_blue"]);
    assert_eq!(class_element.children, [VttNode::Text("Hello".to_string())]);

    let voice = tree
      .nodes
      .iter()
      .find_map(|node| match node {
        VttNode::Element(element) if element.tag == VttTag::Voice => Some(element),
        _ => None,
      })
      .expect("voice span");
    assert_eq!(voice.annotation.as_deref(), Some("Alice"));

    let language = tree
      .nodes
      .iter()
      .find_map(|node| match node {
        VttNode::Element(element) if element.tag == VttTag::Language => Some(element),
        _ => None,
      })
      .expect("language span");
    assert_eq!(language.annotation.as_deref(), Some("en"));

    let ruby = tree
      .nodes
      .iter()
      .find_map(|node| match node {
        VttNode::Element(element) if element.tag == VttTag::Ruby => Some(element),
        _ => None,
      })
      .expect("ruby span");
    assert!(matches!(
      ruby.children.get(1),
      Some(VttNode::Element(rt)) if rt.tag == VttTag::RubyText
    ));
  }

  #[test]
  fn test_cue_text_tree_decodes_entities_and_timestamps() {
    let payload = "A &amp; B <00:00:01.500> <c>Hi</c>";
    let tree = VttCueText::parse(payload);
    assert!(matches!(
      tree.nodes.first(),
      Some(VttNode::Text(text)) if text == "A & B "
    ));
    assert!(matches!(
      tree.nodes.get(1),
      Some(VttNode::Timestamp { ms: 1500 })
    ));
    assert_eq!(tree.to_vtt_string(), payload);
    assert_eq!(tree.to_plain_text(), "A & B  Hi");

    let cue = VttCue {
      id: None,
      start: 0,
      end: 1_000,
      settings: None,
      text: payload.to_string(),
    };
    assert_eq!(cue.text_tree(), tree);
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
