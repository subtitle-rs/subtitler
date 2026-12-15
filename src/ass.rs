use crate::error::SubtitleError;
use crate::model::convert::{MS_PER_HOUR, MS_PER_MINUTE, MS_PER_SECOND};
use crate::model::{
  AssData, AssFont, AssStyle, CuePosition, Format, HorizontalAlign, StyleProps, Subtitle,
  SubtitleFile, VerticalAlign,
};
use crate::types::AnyResult;
use regex::Regex;
use std::collections::HashMap;
use std::sync::LazyLock;
#[cfg(not(target_arch = "wasm32"))]
use tokio::io::AsyncWriteExt;

static RE_DIALOGUE: LazyLock<Regex> = LazyLock::new(|| {
  Regex::new(r"^(?:Dialogue|Comment):\s*(?:\d+,)?(\d+):(\d+):(\d+)[,.](\d+),(\d+):(\d+):(\d+)[,.](\d+),(?:([^,]*),)?(?:([^,]*),)?(?:(-?\d+),)?(?:(-?\d+),)?(?:(-?\d+),)?(?:([^,]*),)?(?:(\{.*\})?,)?(.+)$").unwrap()
});

static RE_STYLE: LazyLock<Regex> = LazyLock::new(|| {
  Regex::new(r"^Style:\s*([^,]*),([^,]*),(\d+),([^,]*),([^,]*),([^,]*),([^,]*),(-?\d+),(-?\d+),(-?\d+),(-?\d+),(-?[\d.]+),(-?[\d.]+),(-?[\d.]+),(-?[\d.]+),(\d+),(-?[\d.]+),(-?[\d.]+),(\d+),(\d+),(\d+),(\d+),(\d+)").unwrap()
});

static RE_INFO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^([^:]+):\s*(.*)").unwrap());

static RE_ASS_TAG_INLINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{([^}]*)\}").unwrap());

/// SubStation Alpha's uuencode-like binary encoding
mod uuencode {
  const CHARS_PER_LINE: usize = 80;

  fn decode_char(b: u8) -> Option<u8> {
    b.checked_sub(33).filter(|&v| v < 64)
  }

  pub fn decode(lines: &[String]) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    let mut src = [0u8; 4];
    let mut len = 0;
    for line in lines {
      for &b in line.as_bytes() {
        if b == 0 || b == b'\n' || b == b'\r' {
          continue;
        }
        src[len] = decode_char(b)?;
        len += 1;
        if len == 4 {
          data.push((src[0] << 2) | (src[1] >> 4));
          data.push(((src[1] & 0x0F) << 4) | (src[2] >> 2));
          data.push(((src[2] & 0x03) << 6) | src[3]);
          len = 0;
        }
      }
    }
    if len > 1 {
      data.push((src[0] << 2) | (src[1] >> 4));
    }
    if len > 2 {
      data.push(((src[1] & 0x0F) << 4) | (src[2] >> 2));
    }
    // len == 1 is stray padding; no byte is recoverable.
    Some(data)
  }

  pub fn encode(data: &[u8]) -> String {
    let mut out = String::new();
    let mut written = 0usize;
    for pos in (0..data.len()).step_by(3) {
      let rem = data.len() - pos;
      let b0 = data[pos];
      let b1 = data.get(pos + 1).copied().unwrap_or(0);
      let b2 = data.get(pos + 2).copied().unwrap_or(0);
      let dst = [
        b0 >> 2,
        ((b0 & 0x03) << 4) | (b1 >> 4),
        ((b1 & 0x0F) << 2) | (b2 >> 6),
        b2 & 0x3F,
      ];
      for &v in dst.iter().take((rem + 1).min(4)) {
        out.push((v + 33) as char);
        written += 1;
        if written == CHARS_PER_LINE && pos + 3 < data.len() {
          written = 0;
          out.push('\n');
        }
      }
    }
    out
  }

  #[cfg(test)]
  mod tests {
    use super::*;

    #[test]
    fn test_decode_known_vector() {
      let lines = vec!["!\"#A".to_string(), "BC".to_string()];
      assert_eq!(decode(&lines).unwrap(), vec![0, 16, 160, 134]);
    }

    #[test]
    fn test_decode_ignores_cr_lf_and_nul() {
      // Aegisub-style "\r\n" line breaks and NUL padding are skipped.
      let lines = vec!["!\"#\r".to_string(), "\nA\x00".to_string()];
      assert_eq!(decode(&lines).unwrap(), vec![0, 16, 160]);
    }

    #[test]
    fn test_round_trip_two_byte_tail_uses_three_chars() {
      let data = vec![0xAB, 0xCD];
      let lines: Vec<String> = encode(&data).lines().map(str::to_string).collect();
      assert_eq!(lines, vec!["K]U".to_string()]);
      assert_eq!(decode(&lines).unwrap(), data);
    }

    #[test]
    fn test_decode_rejects_out_of_range_char() {
      let lines = vec!["! !".to_string()]; // space (32) is below '!'
      assert_eq!(decode(&lines), None);
    }

    #[test]
    fn test_decode_accepts_backtick() {
      // '`' (96) encodes value 63 — the top of the range.
      let lines = vec!["```".to_string()];
      assert_eq!(decode(&lines).unwrap(), vec![255, 255]);
    }

    #[test]
    fn test_round_trip_odd_length_across_line_wrap() {
      let data: Vec<u8> = (0..=255u8).cycle().take(997).collect();
      let encoded = encode(&data);
      let lines: Vec<String> = encoded.lines().map(str::to_string).collect();
      assert!(lines[..lines.len() - 1].iter().all(|l| l.len() == 80));
      assert!(lines.last().unwrap().len() < 80);
      assert_eq!(decode(&lines).unwrap(), data);
    }

    #[test]
    fn test_round_trip_single_byte_uses_two_char_tail() {
      let data = vec![0xAB];
      let lines: Vec<String> = encode(&data).lines().map(str::to_string).collect();
      assert_eq!(lines.len(), 1);
      assert_eq!(lines[0].len(), 2);
      assert_eq!(decode(&lines).unwrap(), data);
    }

    #[test]
    fn test_round_trip_empty() {
      assert_eq!(encode(&[]), "");
      assert_eq!(decode(&[]).unwrap(), Vec::<u8>::new());
    }
  }
}

pub fn detect_format(data: &[u8]) -> Option<crate::model::Format> {
  if let Some(text) = crate::encoding::try_decode_for_detection(data) {
    if text.contains("[Script Info]") {
      // V4+ styles → ASS (Advanced SSA); plain V4 styles → SSA v4.00.
      // Check + first: an SSA file does not contain "V4+ Styles", but
      // reading the two branches in the wrong order misclassifies it.
      if text.contains("V4+ Styles") {
        return Some(crate::model::Format::Ass);
      }
      if text.contains("V4 Styles") {
        // `Format::Ssa` only exists with the ssa feature; without it SSA
        // content parses through the ass module as Format::Ass, matching
        // what parse_content constructs.
        #[cfg(feature = "ssa")]
        {
          return Some(crate::model::Format::Ssa);
        }
        #[cfg(not(feature = "ssa"))]
        {
          return Some(crate::model::Format::Ass);
        }
      }
      // [Script Info] without a styles section: fall back to SSA, the
      // original SubStation Alpha format (pre-existing behavior).
      #[cfg(feature = "ssa")]
      {
        return Some(crate::model::Format::Ssa);
      }
      #[cfg(not(feature = "ssa"))]
      {
        return Some(crate::model::Format::Ass);
      }
    }
  }
  None
}

fn parse_ass_time(h: &str, m: &str, s: &str, ms: &str) -> Result<u64, SubtitleError> {
  let hours: u64 = h.parse().map_err(|_| SubtitleError::InvalidTimestamp {
    format: Format::Ass,
    value: h.to_string(),
  })?;
  let minutes: u64 = m.parse().map_err(|_| SubtitleError::InvalidTimestamp {
    format: Format::Ass,
    value: m.to_string(),
  })?;
  let seconds: u64 = s.parse().map_err(|_| SubtitleError::InvalidTimestamp {
    format: Format::Ass,
    value: s.to_string(),
  })?;
  let centiseconds: u64 = ms.parse().map_err(|_| SubtitleError::InvalidTimestamp {
    format: Format::Ass,
    value: ms.to_string(),
  })?;
  Ok(hours * MS_PER_HOUR + minutes * MS_PER_MINUTE + seconds * MS_PER_SECOND + centiseconds * 10)
}

/// Normalize a `Format:` field list (lowercased, trimmed names).
fn split_format_fields(rest: &str) -> Vec<String> {
  rest.split(',').map(|s| s.trim().to_lowercase()).collect()
}

/// Parse a `Style:` line. With a section field map (from the `Format:`
/// line) fields are mapped by name — SSA `[V4 Styles]` uses an 18-field
/// order where `TertiaryColour` fills the outline slot — otherwise the
/// ASS V4+ order is assumed via the fixed regex.
fn parse_ass_style_line(line: &str, fields: Option<&[String]>) -> Option<AssStyle> {
  if let Some(fields) = fields {
    let payload = line.strip_prefix("Style:")?.trim();
    return style_from_fields(fields, payload);
  }
  let caps = RE_STYLE.captures(line)?;
  Some(AssStyle {
    name: caps[1].to_string(),
    fontname: caps[2].to_string(),
    fontsize: caps[3].parse().unwrap_or(48),
    primary_color: caps[4].to_string(),
    secondary_color: caps[5].to_string(),
    outline_color: caps[6].to_string(),
    back_color: caps[7].to_string(),
    bold: caps[8].parse::<i32>().unwrap_or(0) < 0,
    italic: caps[9].parse::<i32>().unwrap_or(0) < 0,
    underline: caps[10].parse::<i32>().unwrap_or(0) < 0,
    strikeout: caps[11].parse::<i32>().unwrap_or(0) < 0,
    scale_x: caps[12].parse().unwrap_or(100.0),
    scale_y: caps[13].parse().unwrap_or(100.0),
    spacing: caps[14].parse().unwrap_or(0.0),
    angle: caps[15].parse().unwrap_or(0.0),
    border_style: caps[16].parse().unwrap_or(1),
    outline: caps[17].parse().unwrap_or(2.0),
    shadow: caps[18].parse().unwrap_or(2.0),
    alignment: caps[19].parse().unwrap_or(2),
    margin_l: caps[20].parse().unwrap_or(10),
    margin_r: caps[21].parse().unwrap_or(10),
    margin_v: caps[22].parse().unwrap_or(10),
    encoding: caps[23].parse().unwrap_or(1),
  })
}

/// Build a style from a `Format:` field map + comma-split values. SSA's
/// bold/italic use 0/1 (ASS uses -1/0), so any non-zero counts as on.
fn style_from_fields(fields: &[String], payload: &str) -> Option<AssStyle> {
  let values: Vec<&str> = payload.split(',').map(str::trim).collect();
  let get = |field: &str| -> Option<&str> {
    let idx = fields.iter().position(|f| f == field)?;
    values.get(idx).copied().filter(|v| !v.is_empty())
  };
  let flag = |field: &str| get(field).and_then(|v| v.parse::<i32>().ok()).unwrap_or(0) != 0;
  let num = |field: &str, default: i64| {
    get(field)
      .and_then(|v| v.parse::<i64>().ok())
      .unwrap_or(default)
  };
  let fnum = |field: &str, default: f64| {
    get(field)
      .and_then(|v| v.parse::<f64>().ok())
      .unwrap_or(default)
  };
  Some(AssStyle {
    name: get("name")?.to_string(),
    fontname: get("fontname")?.to_string(),
    fontsize: get("fontsize").and_then(|v| v.parse().ok()).unwrap_or(48),
    primary_color: get("primarycolour").unwrap_or("").to_string(),
    secondary_color: get("secondarycolour").unwrap_or("").to_string(),
    // SSA names the outline slot `TertiaryColour`; ASS calls it OutlineColour.
    outline_color: get("outlinecolour")
      .or_else(|| get("tertiarycolour"))
      .unwrap_or("")
      .to_string(),
    back_color: get("backcolour").unwrap_or("").to_string(),
    bold: flag("bold"),
    italic: flag("italic"),
    underline: flag("underline"),
    strikeout: flag("strikeout"),
    scale_x: fnum("scalex", 100.0),
    scale_y: fnum("scaley", 100.0),
    spacing: fnum("spacing", 0.0),
    angle: fnum("angle", 0.0),
    border_style: num("borderstyle", 1) as u32,
    outline: fnum("outline", 2.0),
    shadow: fnum("shadow", 2.0),
    alignment: num("alignment", 2) as u32,
    margin_l: num("marginl", 10) as i32,
    margin_r: num("marginr", 10) as i32,
    margin_v: num("marginv", 10) as i32,
    encoding: num("encoding", 1) as i32,
  })
}

/// Parse an `H:MM:SS.cc` timestamp (also accepts `H:MM:SS,cc`).
pub(crate) fn parse_ass_time_str(tc: &str) -> Option<u64> {
  let mut parts = tc.trim().split(':');
  let h = parts.next()?;
  let m = parts.next()?;
  let rest = parts.next()?;
  let mut sec = rest.split(['.', ',']);
  let s = sec.next()?;
  let cs = sec.next().unwrap_or("0");
  if parts.next().is_some() {
    return None;
  }
  parse_ass_time(h, m, s, cs).ok()
}

/// Parse a `Dialogue:`/`Comment:` line. With a section field map the
/// fields are mapped by name — SSA puts `Text` third after a `Marked`
/// column and has no `Style` field — otherwise the ASS V4+ order is
/// assumed via the fixed regex. Text may contain commas: fields listed
/// after `Text` in the map are taken from the end of the split.
fn parse_ass_dialogue(line: &str, fields: Option<&[String]>) -> Option<Subtitle> {
  if let Some(fields) = fields {
    let payload = line
      .strip_prefix("Dialogue:")
      .or_else(|| line.strip_prefix("Comment:"))?
      .trim();
    let is_comment = line.trim().to_lowercase().starts_with("comment:");
    return dialogue_from_fields(fields, payload, is_comment);
  }
  let caps = RE_DIALOGUE.captures(line)?;
  let start = parse_ass_time(&caps[1], &caps[2], &caps[3], &caps[4]).ok()?;
  let end = parse_ass_time(&caps[5], &caps[6], &caps[7], &caps[8]).ok()?;

  let style = caps.get(9).and_then(|m| {
    let s = m.as_str().trim();
    if s.is_empty() {
      None
    } else {
      Some(s.to_string())
    }
  });
  let actor = caps.get(10).and_then(|m| {
    let s = m.as_str().trim();
    if s.is_empty() {
      None
    } else {
      Some(s.to_string())
    }
  });
  let text = caps.get(16).map_or("", |m| m.as_str());

  // Check if this is a comment line:
  // 1. Line starts with "Comment:" (case-insensitive)
  // 2. OR Effect field (capture group 14) contains "Comment"
  let is_comment = line.trim().to_lowercase().starts_with("comment:")
    || caps.get(14).is_some_and(|m| m.as_str().contains("Comment"));

  let mut subtitle = Subtitle::new(start, end, text);
  subtitle.style = style;
  subtitle.actor = actor;
  subtitle.is_comment = is_comment;
  subtitle.text_parts = parse_ass_tags(text).into_iter().collect();
  Some(subtitle)
}

/// Build a subtitle from a `Format:` field map + comma-split values.
fn dialogue_from_fields(fields: &[String], payload: &str, is_comment: bool) -> Option<Subtitle> {
  let values: Vec<&str> = payload.split(',').map(str::trim).collect();
  let idx = |field: &str| fields.iter().position(|f| f == field);
  let ti = idx("text")?;
  let si = idx("start")?;
  let ei = idx("end")?;
  if values.len() <= ti || values.len() <= si || values.len() <= ei {
    return None;
  }
  // Fields after `Text` are fixed-count trailing columns (Name, margins,
  // Effect in SSA): take them from the end so Text may contain commas.
  let trailing = fields.len() - ti - 1;
  if values.len() < fields.len() {
    return None;
  }
  let start = parse_ass_time_str(values[si])?;
  let end = parse_ass_time_str(values[ei])?;
  let text = values[ti..values.len() - trailing].join(",");
  let style = idx("style")
    .and_then(|i| values.get(i).copied())
    .and_then(|s| {
      let s = s.trim();
      if s.is_empty() {
        None
      } else {
        Some(s.to_string())
      }
    });
  let actor = idx("name")
    .and_then(|i| values.get(i).copied())
    .and_then(|s| {
      let s = s.trim();
      if s.is_empty() {
        None
      } else {
        Some(s.to_string())
      }
    });
  let effect_comment = idx("effect")
    .and_then(|i| values.get(i).copied())
    .is_some_and(|v| v.to_lowercase().contains("comment"));
  let mut subtitle = Subtitle::new(start, end, &text);
  subtitle.style = style;
  subtitle.actor = actor;
  subtitle.is_comment = is_comment || effect_comment;
  subtitle.text_parts = parse_ass_tags(&text).into_iter().collect();
  Some(subtitle)
}

/// Scan ASS override tags for layout info: the first `\pos(x,y)` or
/// `\move(x1,y1,…)` (collapsed to its start point — animation is not
/// modeled) gives pixel coordinates, the first `\anN` gives a numpad
/// alignment override. Tags inside `\t(...)` transforms are ignored,
/// matching `parse_ass_tags`.
fn scan_ass_layout(text: &str) -> (Option<(f64, f64)>, Option<u32>) {
  let mut pos = None;
  let mut an = None;
  let mut in_transform = false;

  for caps in RE_ASS_TAG_INLINE.captures_iter(text) {
    for tag in caps[1].split('\\') {
      let tag = tag.trim();
      if in_transform {
        if tag.contains(')') {
          in_transform = false;
        }
        continue;
      }
      if let Some(rest) = tag.strip_prefix("t(") {
        in_transform = !rest.contains(')');
        continue;
      }
      if pos.is_none() {
        let args = tag
          .strip_prefix("pos(")
          .or_else(|| tag.strip_prefix("move("));
        if let Some(args) = args {
          let mut nums = args
            .trim_end_matches(')')
            .split(',')
            .filter_map(|n| n.trim().parse::<f64>().ok());
          if let (Some(x), Some(y)) = (nums.next(), nums.next()) {
            pos = Some((x, y));
          }
          continue;
        }
      }
      let an_candidate = tag
        .strip_prefix("an")
        .and_then(|d| d.parse::<u32>().ok())
        .filter(|n| (1..=9).contains(n));
      if an.is_none() && an_candidate.is_some() {
        an = an_candidate;
      }
    }
  }
  (pos, an)
}

fn ass_alignment_to_align(an: u32) -> (HorizontalAlign, VerticalAlign) {
  let h = match an {
    1 | 4 | 7 => HorizontalAlign::Left,
    3 | 6 | 9 => HorizontalAlign::Right,
    _ => HorizontalAlign::Center,
  };
  let v = match an {
    7..=9 => VerticalAlign::Top,
    4..=6 => VerticalAlign::Center,
    _ => VerticalAlign::Bottom,
  };
  (h, v)
}

fn round2(v: f64) -> f64 {
  (v * 100.0).round() / 100.0
}

pub fn parse_content(content: &str) -> AnyResult<SubtitleFile> {
  let mut info = HashMap::new();
  let estimated_subs = (content.len() / 300).max(32);
  let mut styles = Vec::new();
  let mut subtitles: Vec<Subtitle> = Vec::with_capacity(estimated_subs);
  let mut fonts = Vec::new();
  let mut font_name: Option<String> = None;
  let mut font_lines: Vec<String> = Vec::new();

  let mut flush_font = |font_name: &mut Option<String>, font_lines: &mut Vec<String>| {
    if let Some(name) = font_name.take() {
      if let Some(data) = uuencode::decode(font_lines) {
        fonts.push(AssFont { name, data });
      }
      font_lines.clear();
    }
  };

  let mut section = Section::None;
  // Per-section `Format:` field maps (SSA files declare different field
  // orders than ASS: `[V4 Styles]` style lines are 18 fields, dialogue
  // lines put `Text` third after a `Marked` column).
  let mut style_fields: Option<Vec<String>> = None;
  let mut event_fields: Option<Vec<String>> = None;

  for line in content.lines() {
    let trimmed = line.trim();
    if trimmed.is_empty() {
      continue;
    }

    if trimmed.starts_with('[') && trimmed.ends_with(']') {
      let section_name = &trimmed[1..trimmed.len() - 1].to_lowercase();
      let known = known_section(section_name);
      // libass compat (ass.c process_line): while inside [Fonts], an
      // unknown "[...]" line is font data, not a section header — the
      // uuencode alphabet includes `[` and `]`, so encoded payload can
      // produce such lines. Only the known section names end the block.
      if section == Section::Fonts && known.is_none() {
        if font_name.is_some() {
          font_lines.push(trimmed.to_string());
        }
        continue;
      }

      flush_font(&mut font_name, &mut font_lines);
      style_fields = None;
      event_fields = None;

      section = known.unwrap_or(Section::Other);
      continue;
    }

    // `Format:` lines declare the field order for the section that
    // follows (SSA and ASS use different orders — see the field maps).
    if section == Section::Events && trimmed.starts_with("Format:") {
      event_fields = Some(split_format_fields(
        trimmed.strip_prefix("Format:").unwrap(),
      ));
      continue;
    }

    match section {
      Section::Info => {
        if let Some(caps) = RE_INFO.captures(trimmed) {
          info.insert(caps[1].to_string(), caps[2].trim().to_string());
        }
      }
      Section::Styles => {
        if let Some(rest) = trimmed.strip_prefix("Format:") {
          style_fields = Some(split_format_fields(rest));
          continue;
        }
        if let Some(style) = parse_ass_style_line(trimmed, style_fields.as_deref()) {
          styles.push(style);
        }
      }
      Section::Events => {
        if let Some(subtitle) = parse_ass_dialogue(trimmed, event_fields.as_deref()) {
          subtitles.push(subtitle);
        }
      }
      Section::Fonts => {
        if let Some(name) = trimmed.strip_prefix("fontname:") {
          flush_font(&mut font_name, &mut font_lines);
          font_name = Some(name.trim().to_string());
        } else if font_name.is_some() {
          font_lines.push(trimmed.to_string());
        }
      }
      Section::Other => {}
      Section::None => {}
    }
  }

  flush_font(&mut font_name, &mut font_lines);

  // PlayRes defaults per the ASS spec (384x288) when [Script Info] omits them;
  // \pos coordinates are converted to % of the play resolution.
  let play_res_x = info
    .get("PlayResX")
    .and_then(|v| v.trim().parse::<f64>().ok())
    .filter(|v| *v > 0.0)
    .unwrap_or(384.0);
  let play_res_y = info
    .get("PlayResY")
    .and_then(|v| v.trim().parse::<f64>().ok())
    .filter(|v| *v > 0.0)
    .unwrap_or(288.0);

  let style_map: HashMap<&str, &AssStyle> = styles.iter().map(|s| (s.name.as_str(), s)).collect();
  for sub in &mut subtitles {
    let style = sub.style.as_deref().and_then(|name| style_map.get(name));
    if let Some(style) = style {
      sub.style_props = Some(StyleProps {
        font_family: Some(style.fontname.clone()),
        font_size: Some(format!("{}px", style.fontsize)),
        color: ass_color_to_ttml(&style.primary_color),
        bold: style.bold,
        italic: style.italic,
        underline: style.underline,
      });
    }

    let (pos, an) = scan_ass_layout(&sub.text);
    let alignment = an.or(style.map(|s| s.alignment));
    if pos.is_some() || alignment.is_some() {
      let (h_align, v_align) = ass_alignment_to_align(alignment.unwrap_or(2));
      let (x, y) = match pos {
        Some((px, py)) => (
          Some(round2(px / play_res_x * 100.0)),
          Some(round2(py / play_res_y * 100.0)),
        ),
        None => (None, None),
      };
      sub.position = Some(CuePosition {
        x,
        y,
        h_align,
        v_align,
      });
    }
  }

  Ok(SubtitleFile::Ass(AssData {
    info,
    styles,
    fonts,
    subtitles,
  }))
}

pub fn parse_bytes(data: &[u8]) -> AnyResult<SubtitleFile> {
  let text = crate::encoding::decode_to_string(data)?;
  parse_content(&text)
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn parse_file(path: impl AsRef<std::path::Path>) -> AnyResult<SubtitleFile> {
  let text = tokio::fs::read_to_string(path).await?;
  parse_content(&text)
}

#[cfg(feature = "http")]
pub async fn parse_url(url: &str) -> AnyResult<SubtitleFile> {
  let response = reqwest::get(url).await?;
  let content = response.text().await?;
  parse_content(&content)
}

/// Section-preserving ASS/SSA document.
///
/// This additive view keeps every source line, including unknown sections,
/// comments, attachments, and raw override tags, so ASS/SSA → document →
/// ASS/SSA does not silently drop data that the common `Subtitle` model
/// cannot represent. Use [`to_subtitle_file`](Self::to_subtitle_file) for
/// the legacy normalized view.
///
/// Line endings are normalized to `\n`; all other source lines are kept as
/// written.
#[derive(Debug, Clone, PartialEq)]
pub struct AssDocument {
  /// Lines before the first section header.
  pub preamble: Vec<String>,
  /// Sections in source order, with their raw body lines.
  pub sections: Vec<AssSection>,
}

/// One raw `[Section]` in an [`AssDocument`].
#[derive(Debug, Clone, PartialEq)]
pub struct AssSection {
  pub name: String,
  pub lines: Vec<String>,
}

impl AssDocument {
  /// Split ASS/SSA source into preserved sections without normalizing body
  /// content. Unknown bracket lines inside `[Fonts]` stay font payload (the
  /// same libass-compatible rule the legacy parser uses).
  pub fn parse(content: &str) -> Self {
    let content = content.strip_prefix('\u{feff}').unwrap_or(content);
    let normalized = content.replace("\r\n", "\n").replace('\r', "\n");
    let mut document = Self {
      preamble: Vec::new(),
      sections: Vec::new(),
    };
    let mut current: Option<AssSection> = None;

    for line in normalized.lines() {
      if let Some(name) = ass_section_heading(line) {
        let in_fonts = current
          .as_ref()
          .is_some_and(|section| section.name.eq_ignore_ascii_case("fonts"));
        if !in_fonts || known_section(&name.to_ascii_lowercase()).is_some() {
          if let Some(section) = current.take() {
            document.sections.push(section);
          }
          current = Some(AssSection {
            name,
            lines: Vec::new(),
          });
          continue;
        }
      }

      if let Some(section) = current.as_mut() {
        section.lines.push(line.to_string());
      } else {
        document.preamble.push(line.to_string());
      }
    }

    if let Some(section) = current {
      document.sections.push(section);
    }
    document
  }

  /// Find the first section with the given name (case-insensitive).
  pub fn section(&self, name: &str) -> Option<&AssSection> {
    self
      .sections
      .iter()
      .find(|section| section.name.eq_ignore_ascii_case(name))
  }

  /// Find the first section with the given name for in-place editing.
  pub fn section_mut(&mut self, name: &str) -> Option<&mut AssSection> {
    self
      .sections
      .iter_mut()
      .find(|section| section.name.eq_ignore_ascii_case(name))
  }

  /// Return the common parsed view. Fields unsupported by `SubtitleFile` stay
  /// available through this document's raw sections.
  pub fn to_subtitle_file(&self) -> AnyResult<SubtitleFile> {
    parse_content(&self.to_string())
  }
}

fn ass_section_heading(line: &str) -> Option<String> {
  let trimmed = line.trim();
  if trimmed.len() >= 3 && trimmed.starts_with('[') && trimmed.ends_with(']') {
    Some(trimmed[1..trimmed.len() - 1].to_string())
  } else {
    None
  }
}

impl std::fmt::Display for AssDocument {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    for line in &self.preamble {
      writeln!(f, "{line}")?;
    }
    for section in &self.sections {
      writeln!(f, "[{}]", section.name)?;
      for line in &section.lines {
        writeln!(f, "{line}")?;
      }
    }
    Ok(())
  }
}

#[derive(PartialEq)]
enum Section {
  None,
  Info,
  Styles,
  Events,
  Fonts,
  Other,
}

/// Sections the parser recognizes as headers. Mirrors libass's fixed
/// header list (`[Script Info]`, `[V4 Styles]`, `[V4+ Styles]`,
/// `[Events]`, `[Fonts]`, case-insensitive); anything else is content.
fn known_section(name: &str) -> Option<Section> {
  match name {
    "script info" => Some(Section::Info),
    "v4+ styles" | "v4 styles" => Some(Section::Styles),
    "events" => Some(Section::Events),
    "fonts" => Some(Section::Fonts),
    _ => None,
  }
}

fn format_ass_color(color: &str) -> String {
  if color.is_empty() {
    "&H00FFFFFF".to_string()
  } else {
    color.to_string()
  }
}

/// "&HAABBGGRR" (or SSA's "&HBBGGRR") → "#RRGGBB".
/// Alpha is dropped: TTML1 tts:color has no alpha channel.
fn ass_color_to_ttml(color: &str) -> Option<String> {
  let hex = color
    .strip_prefix("&H")
    .or_else(|| color.strip_prefix("&h"))?;
  if hex.len() != 8 && hex.len() != 6 {
    return None;
  }
  let n = u32::from_str_radix(hex, 16).ok()?;
  Some(format!(
    "#{:02X}{:02X}{:02X}",
    n & 0xFF,
    (n >> 8) & 0xFF,
    (n >> 16) & 0xFF
  ))
}

/// Write subtitles to a file in ASS format.
///
/// `policy` controls overwrite behavior (None = default Overwrite).
/// Uses an empty `[Script Info]` and a single default style — for
/// custom info/styles, call `to_string` directly and write the result
/// with `tokio::fs::write`.
///
/// This also serves SSA output: ASS and SSA share the same body
/// syntax; the only difference is the `ScriptType` line in
/// `[Script Info]`, which `to_string` handles.
#[cfg(not(target_arch = "wasm32"))]
pub async fn generate(
  subtitles: &[Subtitle],
  file_path: impl AsRef<std::path::Path>,
  policy: Option<crate::model::WritePolicy>,
) -> AnyResult<String> {
  let content = to_string(
    &HashMap::new(),
    &[AssStyle::default_style()],
    subtitles,
    &[],
  );
  let path = file_path.as_ref();
  crate::io::write_with_policy(path, content.as_bytes(), policy).await?;
  Ok(path.to_string_lossy().into_owned())
}

pub fn to_string(
  info: &HashMap<String, String>,
  styles: &[AssStyle],
  subtitles: &[Subtitle],
  fonts: &[AssFont],
) -> String {
  let mut buf = String::new();

  buf.push_str("[Script Info]\n");
  if info.is_empty() {
    buf.push_str("Title: <untitled>\n");
    buf.push_str("ScriptType: v4.00+\n");
    buf.push_str("PlayResX: 384\n");
    buf.push_str("PlayResY: 288\n");
    buf.push_str("WrapStyle: 0\n");
  } else {
    for (key, value) in info {
      buf.push_str(&format!("{}: {}\n", key, value));
    }
  }
  buf.push('\n');

  buf.push_str("[V4+ Styles]\n");
  buf.push_str("Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n");
  for style in styles {
    buf.push_str(&format!(
      "Style: {},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
      style.name,
      style.fontname,
      style.fontsize,
      format_ass_color(&style.primary_color),
      format_ass_color(&style.secondary_color),
      format_ass_color(&style.outline_color),
      format_ass_color(&style.back_color),
      if style.bold { -1 } else { 0 },
      if style.italic { -1 } else { 0 },
      if style.underline { -1 } else { 0 },
      if style.strikeout { -1 } else { 0 },
      style.scale_x,
      style.scale_y,
      style.spacing,
      style.angle,
      style.border_style,
      style.outline,
      style.shadow,
      style.alignment,
      style.margin_l,
      style.margin_r,
      style.margin_v,
      style.encoding,
    ));
  }
  buf.push('\n');

  buf.push_str("[Events]\n");
  buf.push_str("Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
  for sub in subtitles {
    let start = format_ass_timestamp(sub.start);
    let end = format_ass_timestamp(sub.end);
    let style = sub.style.as_deref().unwrap_or("Default");
    let actor = sub.actor.as_deref().unwrap_or("");
    let margin_l = 0;
    let margin_r = 0;
    let margin_v = 0;
    let effect = "";
    let layer = 0;
    let line_type = if sub.is_comment {
      "Comment"
    } else {
      "Dialogue"
    };
    buf.push_str(&format!(
      "{}: {},{},{},{},{},{},{},{},{},{}\n",
      line_type, layer, start, end, style, actor, margin_l, margin_r, margin_v, effect, sub.text
    ));
  }

  if !fonts.is_empty() {
    buf.push_str("[Fonts]\n");
    for font in fonts {
      buf.push_str(&format!("fontname: {}\n", font.name));
      buf.push_str(&uuencode::encode(&font.data));
      buf.push('\n');
    }
    buf.push('\n');
  }

  buf
}

/// `\b`/`\i`/`\u` argument: empty means on, an integer means on, iff > 0
/// (`\b700` is a bold weight). Non-numeric arguments (`ord3.6` from
/// `\bord`, `lur5` from `\blur`, …) are ignored.
fn parse_toggle(arg: &str, flag: &mut bool) {
  if arg.is_empty() {
    *flag = true;
  } else if let Ok(n) = arg.parse::<u32>() {
    *flag = n > 0;
  }
}

fn normalize_ass_color(arg: &str) -> Option<String> {
  let c = arg.trim_end_matches('&');
  let raw = if c.starts_with(['H', 'h']) {
    format!("&{c}")
  } else {
    format!("&H{c}")
  };
  ass_color_to_ttml(&raw)
}

/// Parse a `\alpha&HXX&`-style argument (alpha byte, hex) into u8.
fn parse_ass_alpha(arg: &str) -> Option<u8> {
  let h = arg.trim_end_matches('&').trim_start_matches(['H', 'h']);
  u8::from_str_radix(h, 16).ok()
}

/// Parse ASS override tags into styled `TextPart`s.
pub fn parse_ass_tags(text: &str) -> Vec<crate::model::TextPart> {
  let mut parts = Vec::new();
  let mut bold = false;
  let mut italic = false;
  let mut underline = false;
  let mut color: Option<String> = None;
  // Primary alpha (\alpha/\1a) and shadow channel (\4c/\4a): used to
  // promote the shadow color when the primary is invisible.
  let mut alpha: Option<u8> = None;
  let mut shadow_color: Option<String> = None;
  let mut shadow_alpha: Option<u8> = None;
  // \pN (N>=1): following text is vector drawing commands, not visible text.
  let mut drawing = false;
  // Inside \t(...): inner tags are animated, don't apply them as state.
  let mut in_transform = false;
  let mut saw_drawing = false;
  // Pending \k/\kf/\ko timing: applies to the next text segment.
  let mut pending_karaoke: Option<crate::model::KaraokeSpan> = None;
  let mut current = String::new();

  let effective_color = |color: &Option<String>,
                         alpha: Option<u8>,
                         shadow_color: &Option<String>,
                         shadow_alpha: Option<u8>|
   -> Option<String> {
    const INVISIBLE: u8 = 0xF0;
    if alpha.is_some_and(|a| a >= INVISIBLE) && shadow_alpha.is_none_or(|a| a < INVISIBLE) {
      if let Some(sc) = shadow_color {
        return Some(sc.clone());
      }
    }
    color.clone()
  };

  let re = &RE_ASS_TAG_INLINE;
  let mut last_end = 0usize;

  for caps in re.captures_iter(text) {
    let m = caps.get(0).unwrap();
    let tag_start = m.start();
    let tag_end = m.end();

    if tag_start > last_end && !drawing {
      let segment = &text[last_end..tag_start];
      let cleaned = segment
        .replace("\\N", "\n")
        .replace("\\n", "\n")
        .replace("\\h", " ");
      current.push_str(&cleaned);
    }

    if !current.is_empty() {
      let mut part =
        crate::model::TextPart::new(std::mem::take(&mut current), bold, italic, underline);
      part.color = effective_color(&color, alpha, &shadow_color, shadow_alpha);
      part.karaoke = pending_karaoke.take();
      parts.push(part);
    }

    let tag_content = &caps[1];
    for tag in tag_content.split('\\') {
      let tag = tag.trim();
      if in_transform {
        if tag.contains(')') {
          in_transform = false;
        }
        continue;
      }

      match tag {
        "r" => {
          bold = false;
          italic = false;
          underline = false;
          color = None;
          alpha = None;
          shadow_color = None;
          shadow_alpha = None;
        }
        "b" => bold = true,
        "i" => italic = true,
        "u" => underline = true,
        // \t(...) transform; may be self-contained (\t(500,\bord1) splits
        // into "t(500," and "bord1)").
        t if t.starts_with("t(") => in_transform = !t[2..].contains(')'),
        // \r<StyleName>: reset to the named style's defaults.
        t if t.starts_with('r') && t[1..].starts_with(char::is_alphabetic) => {
          bold = false;
          italic = false;
          underline = false;
          color = None;
          alpha = None;
          shadow_color = None;
          shadow_alpha = None;
        }
        // \b0/\b1/\b<weight>, \i0/\i1, \u0/\u1; non-numeric arguments
        // (\bord, \blur, \iclip, …) are ignored.
        t if t.starts_with('b') => parse_toggle(&t[1..], &mut bold),
        t if t.starts_with('i') => parse_toggle(&t[1..], &mut italic),
        t if t.starts_with('u') => parse_toggle(&t[1..], &mut underline),
        // \k<cs> / \kf<cs> / \ko<cs>: karaoke timing for the next
        // syllable (centiseconds).
        t if t.starts_with('k') => {
          let rest = &t[1..];
          let (kind, num) = if let Some(d) = rest.strip_prefix('f') {
            (crate::model::KaraokeKind::Kf, d)
          } else if let Some(d) = rest.strip_prefix('o') {
            (crate::model::KaraokeKind::Ko, d)
          } else {
            (crate::model::KaraokeKind::K, rest)
          };
          if let Ok(cs) = num.trim_end_matches('&').parse::<u32>() {
            pending_karaoke = Some(crate::model::KaraokeSpan {
              kind,
              duration_cs: cs,
            });
          }
        }
        // \c&HBBGGRR& / \1c&HBBGGRR& → primary text color.
        t if t.starts_with("c&") || t.starts_with("1c&") => {
          let c = t.strip_prefix("1c&").unwrap_or(&t[2..]);
          color = normalize_ass_color(c);
        }
        // \4c&HBBGGRR&: shadow color — tracked for promotion when the
        // primary channel is invisible (see effective_color).
        t if t.starts_with("4c&") => shadow_color = normalize_ass_color(&t[3..]),
        // \alpha&HXX& / \1a&HXX&: primary alpha; \4a&HXX&: shadow alpha.
        t if t.starts_with("alpha&") => alpha = parse_ass_alpha(&t[6..]),
        t if t.starts_with("1a&") => alpha = parse_ass_alpha(&t[3..]),
        t if t.starts_with("4a&") => shadow_alpha = parse_ass_alpha(&t[3..]),
        // \pN toggles drawing mode; \pos(/\pbo) fails the int parse.
        t if t.starts_with('p') => {
          if let Ok(n) = t[1..].parse::<u32>() {
            drawing = n >= 1;
            saw_drawing |= drawing;
          }
        }
        _ => {}
      }
    }

    last_end = tag_end;
  }

  if last_end < text.len() && !drawing {
    let segment = &text[last_end..];
    let cleaned = segment
      .replace("\\N", "\n")
      .replace("\\n", "\n")
      .replace("\\h", " ");
    current.push_str(&cleaned);
  }

  if !current.is_empty() {
    let mut part = crate::model::TextPart::new(current, bold, italic, underline);
    part.color = effective_color(&color, alpha, &shadow_color, shadow_alpha);
    part.karaoke = pending_karaoke.take();
    parts.push(part);
  }

  if parts.is_empty() && (saw_drawing || re.is_match(text)) {
    parts.push(crate::model::TextPart::plain(""));
  }

  parts
}

pub fn ass_to_plaintext(text: &str) -> String {
  let stripped = RE_ASS_TAG_INLINE.replace_all(text, "");
  stripped
    .replace("\\N", "\n")
    .replace("\\n", "\n")
    .replace("\\h", " ")
    .to_string()
}

pub(crate) fn format_ass_timestamp(ms: u64) -> String {
  let total_seconds = ms / 1000;
  let centiseconds = (ms % 1000) / 10;
  let hours = total_seconds / 3600;
  let minutes = (total_seconds % 3600) / 60;
  let seconds = total_seconds % 60;
  format!(
    "{}:{:02}:{:02}.{:02}",
    hours, minutes, seconds, centiseconds
  )
}

/// Write ASS/SSA subtitles to an async writer streamingly.
#[cfg(not(target_arch = "wasm32"))]
pub async fn write_stream<W: tokio::io::AsyncWrite + Unpin>(
  info: &HashMap<String, String>,
  styles: &[AssStyle],
  subtitles: &[Subtitle],
  fonts: &[AssFont],
  writer: &mut W,
) -> AnyResult<()> {
  // Write [Script Info]
  writer.write_all(b"[Script Info]\n").await?;
  if info.is_empty() {
    writer.write_all(b"Title: <untitled>\n").await?;
    writer.write_all(b"ScriptType: v4.00+\n").await?;
    writer.write_all(b"PlayResX: 384\n").await?;
    writer.write_all(b"PlayResY: 288\n").await?;
    writer.write_all(b"WrapStyle: 0\n").await?;
  } else {
    for (key, value) in info {
      writer
        .write_all(format!("{}: {}\n", key, value).as_bytes())
        .await?;
    }
  }
  writer.write_all(b"\n").await?;

  // Write [V4+ Styles]
  writer.write_all(b"[V4+ Styles]\n").await?;
  writer.write_all(b"Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\n").await?;
  for style in styles {
    let line = format!(
      "Style: {},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}\n",
      style.name,
      style.fontname,
      style.fontsize,
      format_ass_color(&style.primary_color),
      format_ass_color(&style.secondary_color),
      format_ass_color(&style.outline_color),
      format_ass_color(&style.back_color),
      if style.bold { -1 } else { 0 },
      if style.italic { -1 } else { 0 },
      if style.underline { -1 } else { 0 },
      if style.strikeout { -1 } else { 0 },
      style.scale_x,
      style.scale_y,
      style.spacing,
      style.angle,
      style.border_style,
      style.outline,
      style.shadow,
      style.alignment,
      style.margin_l,
      style.margin_r,
      style.margin_v,
      style.encoding,
    );
    writer.write_all(line.as_bytes()).await?;
  }
  writer.write_all(b"\n").await?;

  if !fonts.is_empty() {
    writer.write_all(b"[Fonts]\n").await?;
    for font in fonts {
      writer
        .write_all(format!("fontname: {}\n", font.name).as_bytes())
        .await?;
      writer
        .write_all(uuencode::encode(&font.data).as_bytes())
        .await?;
      writer.write_all(b"\n").await?;
    }
    writer.write_all(b"\n").await?;
  }

  // Write [Events]
  writer.write_all(b"[Events]\n").await?;
  writer
    .write_all(b"Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n")
    .await?;
  for sub in subtitles {
    let start = format_ass_timestamp(sub.start);
    let end = format_ass_timestamp(sub.end);
    let style = sub.style.as_deref().unwrap_or("Default");
    let actor = sub.actor.as_deref().unwrap_or("");
    let layer = 0;
    let line_type = if sub.is_comment {
      "Comment"
    } else {
      "Dialogue"
    };
    let line = format!(
      "{}: {},{},{},{},{},0,0,0,,{}\n",
      line_type, layer, start, end, style, actor, sub.text
    );
    writer.write_all(line.as_bytes()).await?;
  }

  writer.flush().await?;
  Ok(())
}

#[cfg(test)]
mod tests {
  #![allow(irrefutable_let_patterns)]
  use super::*;
  use crate::model::SubtitleFormat;

  #[test]
  fn test_parse_basic_ass() {
    let content = "[Script Info]\nTitle: Test\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: ...\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,Hello!\n";
    let result = parse_content(content).unwrap();
    let subs = result.subtitles();
    assert_eq!(subs.len(), 1);
    assert_eq!(subs[0].start, 1000);
    assert_eq!(subs[0].end, 3500);
    assert_eq!(subs[0].text, "Hello!");
    assert_eq!(subs[0].style.as_deref(), Some("Default"));
  }

  #[test]
  fn test_parse_ass_multiple_cues() {
    let content = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: ...\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,Line 1\nDialogue: 0,0:00:04.00,0:00:06.50,Default,,0,0,0,,Line 2\n";
    let result = parse_content(content).unwrap();
    assert_eq!(result.subtitles().len(), 2);
    assert_eq!(result.subtitles()[0].text, "Line 1");
    assert_eq!(result.subtitles()[1].text, "Line 2");
  }

  #[test]
  fn test_ass_round_trip() {
    let content = "[Script Info]\nTitle: Round Trip\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,Hello\nDialogue: 0,0:00:04.00,0:00:06.50,Default,,0,0,0,,World\n";

    let parsed = parse_content(content).unwrap();
    let regenerated = parsed.to_string();

    let reparsed = parse_content(&regenerated).unwrap();

    assert_eq!(reparsed.subtitles().len(), 2);
    assert_eq!(reparsed.subtitles()[0].start, 1000);
    assert_eq!(reparsed.subtitles()[0].text, "Hello");
    assert_eq!(reparsed.subtitles()[1].start, 4000);
    assert_eq!(reparsed.subtitles()[1].text, "World");
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_detect_format_ass() {
    let data = b"[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\n";
    assert_eq!(detect_format(data), Some(crate::model::Format::Ass));
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_parse_style_float_outline_shadow() {
    let content = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: OP,FOT-Rowdy Std EB,66,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,3.9,0,8,30,30,69,1\nStyle: Default,LTFinnegan Medium,72,&H00FFFFFF,&H00FFFFFF,&H00000000,&HA0000000,0,0,0,0,100,100,0.5,0.5,1,3.6,1.5,2,200,200,60,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.50,OP,,0,0,0,,Hello\n";
    let result = parse_content(content).unwrap();
    let SubtitleFile::Ass(ass) = &result else {
      panic!("expected ASS file");
    };
    assert_eq!(ass.styles.len(), 2);
    assert_eq!(ass.styles[0].name, "OP");
    assert_eq!(ass.styles[0].outline, 3.9);
    assert_eq!(ass.styles[1].spacing, 0.5);
    assert_eq!(ass.styles[1].shadow, 1.5);

    // The dialogue's style_props must resolve against the parsed style.
    let sub = &result.subtitles()[0];
    let props = sub.style_props.as_ref().expect("style_props missing");
    assert_eq!(props.font_family.as_deref(), Some("FOT-Rowdy Std EB"));
    assert_eq!(props.font_size.as_deref(), Some("66px"));
    assert_eq!(props.color.as_deref(), Some("#FFFFFF"));
  }

  #[test]
  fn test_ass_to_string_preserves_styles() {
    let content = "[Script Info]\nTitle: Test\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\nStyle: Custom,Arial,36,&H0000FFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.50,Custom,,0,0,0,,Custom Style Text\n";
    let parsed = parse_content(content).unwrap();
    let output = parsed.to_string();
    assert!(output.contains("Style: Custom,"));
  }

  #[test]
  fn test_parse_bytes() {
    let data = b"[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: ...\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,Hello\n";
    let result = parse_bytes(data.as_ref()).unwrap();
    assert_eq!(result.subtitles().len(), 1);
    assert_eq!(result.subtitles()[0].text, "Hello");
  }

  #[cfg(not(target_arch = "wasm32"))]
  #[tokio::test]
  async fn test_parse_file() {
    let content = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: ...\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,,FromFile\n";
    let path = "test_ass_parse_file.ass";
    std::fs::write(path, content).unwrap();
    let result = parse_file(path).await.unwrap();
    let _ = std::fs::remove_file(path);
    assert_eq!(result.subtitles()[0].text, "FromFile");
  }

  #[test]
  fn test_is_comment_uses_effect() {
    // Parsing a line with Comment in the Effect column (group 14, not 15)
    let content = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,48,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:03.50,Default,,0,0,0,Comment,Visible text\n";
    let parsed = parse_content(content).unwrap();
    assert!(parsed.subtitles()[0].is_comment);
    // Text must be "Visible text" even though "Comment" appears in the Effect column
    assert_eq!(parsed.subtitles()[0].text, "Visible text");
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_parse_fonts_section() {
    let content = "[Script Info]\nScriptType: v4.00+\n\n[Fonts]\nfontname: tiny.ttf\n!\"#\nABC\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hi\n";
    let SubtitleFile::Ass(data) = parse_content(content).unwrap() else {
      panic!("expected ASS");
    };
    assert_eq!(data.fonts.len(), 1);
    assert_eq!(data.fonts[0].name, "tiny.ttf");
    assert_eq!(data.fonts[0].data, vec![0, 16, 160, 134]);
    assert_eq!(data.subtitles.len(), 1);
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_parse_fonts_multiple_and_odd_byte_tail() {
    // Second font exercises the 2-char group encoding a single byte (0xAB).
    let content = "[Script Info]\nScriptType: v4.00+\n\n[Fonts]\nfontname: a.ttf\n!\"#\nABC\nfontname: b.ttf\nKQ\n\n[Events]\n";
    let SubtitleFile::Ass(data) = parse_content(content).unwrap() else {
      panic!("expected ASS");
    };
    assert_eq!(data.fonts.len(), 2);
    assert_eq!(data.fonts[0].name, "a.ttf");
    assert_eq!(data.fonts[0].data, vec![0, 16, 160, 134]);
    assert_eq!(data.fonts[1].name, "b.ttf");
    assert_eq!(data.fonts[1].data, vec![0xAB]);
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_parse_fonts_bracket_shaped_payload_line_is_data() {
    // Regression: the uuencode alphabet includes `[` (91) and `]` (93),
    // so an encoded line can start with `[` and end with `]`. Data
    // [232, 0, 60] encodes to exactly "[!!]" (vector verified in Python);
    // libass treats such a line as font data, not a section header.
    let content = "[Script Info]\nScriptType: v4.00+\n\n[Fonts]\nfontname: tricky.ttf\n[!!]\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hi\n";
    let SubtitleFile::Ass(data) = parse_content(content).unwrap() else {
      panic!("expected ASS");
    };
    assert_eq!(data.fonts.len(), 1);
    assert_eq!(data.fonts[0].name, "tricky.ttf");
    assert_eq!(data.fonts[0].data, vec![232, 0, 60]);
    // The following section still parses normally.
    assert_eq!(data.subtitles.len(), 1);
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_parse_fonts_round_trip_through_own_encoder() {
    // Any payload the writer emits (including bracket-shaped lines) must
    // survive a full write → parse round trip.
    let data = vec![232u8, 0, 60, 0, 16, 130, 24, 0xAB, 0xCD];
    let encoded = uuencode::encode(&data);
    let content = format!(
      "[Script Info]\nScriptType: v4.00+\n\n[Fonts]\nfontname: r.ttf\n{encoded}\n\n[Events]\n"
    );
    let SubtitleFile::Ass(parsed) = parse_content(&content).unwrap() else {
      panic!("expected ASS");
    };
    assert_eq!(parsed.fonts[0].data, data);
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_parse_fonts_skips_malformed_payload() {
    let content =
      "[Script Info]\nScriptType: v4.00+\n\n[Fonts]\nfontname: bad.ttf\n! !#\n\n[Events]\n";
    let SubtitleFile::Ass(data) = parse_content(content).unwrap() else {
      panic!("expected ASS");
    };
    assert!(data.fonts.is_empty());
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_fonts_round_trip_via_to_string() {
    // Odd length on purpose: crosses the 80-char wrap and ends on a 2-char group.
    let data: Vec<u8> = (0..=255u8).cycle().take(997).collect();
    let fonts = vec![AssFont {
      name: "big.ttf".into(),
      data: data.clone(),
    }];
    let out = to_string(&HashMap::new(), &[], &[], &fonts);
    assert!(out.contains("[Fonts]\nfontname: big.ttf\n"));
    let SubtitleFile::Ass(parsed) = parse_content(&out).unwrap() else {
      panic!("expected ASS");
    };
    assert_eq!(parsed.fonts.len(), 1);
    assert_eq!(parsed.fonts[0].data, data);
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_parse_fills_style_props() {
    let content = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Custom,Arial,36,&H00463827,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Custom,,0,0,0,,Styled\nDialogue: 0,0:00:03.00,0:00:04.00,Missing,,0,0,0,,No such style\n";
    let SubtitleFile::Ass(data) = parse_content(content).unwrap() else {
      panic!("expected ASS");
    };
    let props = data.subtitles[0].style_props.as_ref().unwrap();
    assert_eq!(props.font_family.as_deref(), Some("Arial"));
    assert_eq!(props.font_size.as_deref(), Some("36px"));
    assert_eq!(props.color.as_deref(), Some("#273846"));
    assert!(props.bold);
    assert!(!props.italic);
    // Unknown style name: no props resolved.
    assert!(data.subtitles[1].style_props.is_none());
  }

  #[cfg(feature = "ttml")]
  #[test]
  fn test_ass_to_ttml_conversion_emits_font_family() {
    let content = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Custom,Arial,36,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Custom,,0,0,0,,Styled\n";
    let file = parse_content(content).unwrap();
    let out = file.to_string_with_format(&Format::Ttml);
    assert!(out.contains("tts:fontFamily=\"Arial\""), "got: {}", out);
    assert!(out.contains("style=\"Custom\""), "got: {}", out);
  }
  #[cfg(feature = "ass")]
  #[allow(dead_code)]
  fn parse_positioned(content: &str) -> Vec<Subtitle> {
    let SubtitleFile::Ass(data) = parse_content(content).unwrap() else {
      panic!("expected ASS");
    };
    data.subtitles
  }

  const ASS_HEADER: &str = "[Script Info]\nScriptType: v4.00+\nPlayResX: 384\nPlayResY: 288\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\nStyle: TopRight,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,9,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n";
  #[cfg(feature = "ass")]
  #[test]
  fn test_position_from_style_alignment() {
    // Style alignment 2 (bottom-center): band position, no coordinates.
    let subs = parse_positioned(&format!(
      "{ASS_HEADER}Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,Hi\n"
    ));
    let pos = subs[0].position.as_ref().unwrap();
    assert_eq!(pos.x, None);
    assert_eq!(pos.y, None);
    assert_eq!(pos.h_align, HorizontalAlign::Center);
    assert_eq!(pos.v_align, VerticalAlign::Bottom);
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_position_style_alignment_9() {
    // Alignment 9 → top-right.
    let subs = parse_positioned(&format!(
      "{ASS_HEADER}Dialogue: 0,0:00:01.00,0:00:02.00,TopRight,,0,0,0,,Hi\n"
    ));
    let pos = subs[0].position.as_ref().unwrap();
    assert_eq!(pos.h_align, HorizontalAlign::Right);
    assert_eq!(pos.v_align, VerticalAlign::Top);
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_position_an_overrides_style() {
    let subs = parse_positioned(&format!(
      "{ASS_HEADER}Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{{\\an8}}Top\n"
    ));
    let pos = subs[0].position.as_ref().unwrap();
    assert_eq!(pos.h_align, HorizontalAlign::Center);
    assert_eq!(pos.v_align, VerticalAlign::Top);
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_position_pos_converts_via_playres() {
    // \pos(192,144) on PlayRes 384x288 → 50%, 50% (verified with python3).
    let subs = parse_positioned(&format!(
      "{ASS_HEADER}Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{{\\pos(192,144)}}Mid\n"
    ));
    let pos = subs[0].position.as_ref().unwrap();
    assert_eq!(pos.x, Some(50.0));
    assert_eq!(pos.y, Some(50.0));
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_position_move_uses_start_point() {
    // \move(96,48,…) start point → 25%, 16.67 (rounded 2dp; verified with python3).
    let subs = parse_positioned(&format!(
      "{ASS_HEADER}Dialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{{\\move(96,48,192,144)\\an7}}Go\n"
    ));
    let pos = subs[0].position.as_ref().unwrap();
    assert_eq!(pos.x, Some(25.0));
    assert_eq!(pos.y, Some(16.67));
    assert_eq!(pos.h_align, HorizontalAlign::Left);
    assert_eq!(pos.v_align, VerticalAlign::Top);
  }
  #[cfg(feature = "ass")]
  #[test]
  fn test_position_default_playres_when_missing() {
    // No PlayRes in [Script Info] → spec default 384x288.
    let content = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\pos(38,29)}Hi\n";
    let subs = parse_positioned(content);
    let pos = subs[0].position.as_ref().unwrap();
    // 38/384 = 9.8958… → 9.9; 29/288 = 10.069… → 10.07 (verified with python3).
    assert_eq!(pos.x, Some(9.9));
    assert_eq!(pos.y, Some(10.07));
  }

  #[test]
  fn test_shadow_color_promoted_when_primary_invisible() {
    // \alpha&HFE& hides the primary channel; the visible color lives in
    // \4c (shadow) — promote it. &H4C7BD3& is BGR → #D37B4C (verified
    // with python3).
    let parts = parse_ass_tags("{\\alpha&HFE&\\4c&H4C7BD3&\\4a&H00&}X");
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].text, "X");
    assert_eq!(parts[0].color.as_deref(), Some("#D37B4C"));
  }

  #[test]
  fn test_shadow_color_not_promoted_when_primary_visible() {
    // Opaque primary (\alpha&H00&) keeps the \c color; \4c is ignored.
    // &H112233& BGR → #332211 (verified with python3).
    let parts = parse_ass_tags("{\\alpha&H00&\\c&H112233&\\4c&H445566&}X");
    assert_eq!(parts[0].color.as_deref(), Some("#332211"));
  }

  #[test]
  fn test_shadow_color_not_promoted_when_shadow_also_invisible() {
    let parts = parse_ass_tags("{\\alpha&HFF&\\4a&HFF&\\4c&H4C7BD3&}X");
    assert_eq!(parts[0].color, None);
  }

  #[cfg(feature = "ttml")]
  #[test]
  fn test_ass_to_ttml_emits_layout() {
    let subs = parse_positioned(&format!(
      "{ASS_HEADER}Dialogue: 0,0:00:01.00,0:00:02.00,TopRight,,0,0,0,,{{\\pos(192,144)}}Mid\n"
    ));
    let file = SubtitleFile::Ass(AssData {
      info: HashMap::new(),
      styles: Vec::new(),
      fonts: Vec::new(),
      subtitles: subs,
    });
    let out = file.to_string_with_format(&Format::Ttml);
    assert!(out.contains("<layout>"), "got: {out}");
    // \pos(192,144) @384x288 = anchor (50%, 50%), \an9-style right/top:
    // region ends at the anchor — origin "0% 50%", extent "50% 50%".
    assert!(out.contains("tts:origin=\"0% 50%\""), "got: {out}");
    assert!(out.contains("tts:extent=\"50% 50%\""), "got: {out}");
    assert!(out.contains("tts:displayAlign=\"before\""), "got: {out}");
    assert!(out.contains("tts:textAlign=\"right\""), "got: {out}");
  }
}

#[cfg(test)]
mod karaoke_tests {
  use super::*;
  use crate::model::{KaraokeKind, KaraokeSpan};

  #[test]
  fn karaoke_tags_become_part_timing() {
    let text = "{\\k20}Hel{\\kf30}lo {\\ko10}wor{\\k15}ld";
    let parts = parse_ass_tags(text);
    let kinds: Vec<_> = parts.iter().map(|p| (p.text.as_str(), p.karaoke)).collect();
    assert_eq!(
      kinds,
      vec![
        (
          "Hel",
          Some(KaraokeSpan {
            kind: KaraokeKind::K,
            duration_cs: 20
          })
        ),
        (
          "lo ",
          Some(KaraokeSpan {
            kind: KaraokeKind::Kf,
            duration_cs: 30
          })
        ),
        (
          "wor",
          Some(KaraokeSpan {
            kind: KaraokeKind::Ko,
            duration_cs: 10
          })
        ),
        (
          "ld",
          Some(KaraokeSpan {
            kind: KaraokeKind::K,
            duration_cs: 15
          })
        ),
      ]
    );
  }

  #[test]
  fn non_karaoke_parts_have_no_timing() {
    let parts = parse_ass_tags("{\\b1}bold text");
    assert!(parts[0].karaoke.is_none());
  }
}

#[cfg(test)]
mod document_tests {
  use super::*;
  use crate::model::SubtitleFormat;

  const SAMPLE: &str = "[Script Info]\nScriptType: v4.00+\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Arial,20,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\nDialogue: 0,0:00:01.00,0:00:02.00,Default,,0,0,0,,{\\p1}m 0 0 l 10 0 10 10 0 10\nComment: 0,0:00:03.00,0:00:04.00,Default,,0,0,0,,keep me\n\n[Aegisub Project Garbage]\nScroll Position: 0\n\n[Fonts]\nfontname: weird.ttf\n[not a section]\n!\"#\n";

  #[test]
  fn document_round_trip_keeps_unknown_sections_and_font_payload() {
    let document = AssDocument::parse(SAMPLE);
    assert_eq!(document.to_string(), SAMPLE);
    assert!(document.section("aegisub project garbage").is_some());
    assert!(
      document
        .section("fonts")
        .unwrap()
        .lines
        .iter()
        .any(|line| line == "[not a section]")
    );
  }

  #[test]
  fn document_maps_to_legacy_parsed_view() {
    let document = AssDocument::parse(SAMPLE);
    let file = document.to_subtitle_file().unwrap();
    assert_eq!(file.subtitles().len(), 2);
    assert!(file.subtitles().iter().any(|subtitle| subtitle.is_comment));
  }

  #[test]
  fn document_supports_in_place_section_edits() {
    let mut document = AssDocument::parse(SAMPLE);
    document
      .section_mut("Script Info")
      .unwrap()
      .lines
      .push("Title: edited".to_string());
    assert!(document.to_string().contains("Title: edited"));
  }
}
