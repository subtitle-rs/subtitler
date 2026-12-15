//! Preserve document content outside the fields being changed. Unsupported
//! layouts return None so the ordinary, explicitly unverified audit applies.
use crate::{Format, Subtitle};

pub(super) fn render(
  input: &[u8],
  from: Format,
  to: Format,
  cues: &[Subtitle],
  delta: i64,
) -> Option<Vec<u8>> {
  let text = std::str::from_utf8(input)
    .ok()?
    .trim_start_matches('\u{feff}');
  match (from, to) {
    #[cfg(feature = "ass")]
    (Format::Ass, Format::Ass) => shift_events(text, cues, delta),
    #[cfg(feature = "ssa")]
    (Format::Ssa, Format::Ssa) => shift_events(text, cues, delta),
    #[cfg(feature = "ttml")]
    _ if xml_format(from) && xml_format(to) => xml(text, from, to, cues, delta),
    #[allow(unreachable_patterns)]
    _ => None,
  }
  .map(String::into_bytes)
}

#[cfg(feature = "ass")]
fn shift_events(text: &str, cues: &[Subtitle], delta: i64) -> Option<String> {
  let mut output = String::with_capacity(text.len());
  let mut events = false;
  let mut columns = None;
  let mut cues = cues.iter();
  for line in text.split_inclusive('\n') {
    let row = line.trim();
    if row.starts_with('[') && row.ends_with(']') {
      events = row.eq_ignore_ascii_case("[events]");
      columns = None;
    }
    if events {
      if let Some(format) = row.strip_prefix("Format:") {
        let fields: Vec<_> = format.split(',').map(str::trim).collect();
        let index = |name: &str| fields.iter().position(|f| f.eq_ignore_ascii_case(name));
        let (start, end, body) = (index("start")?, index("end")?, index("text")?);
        if start >= body || end >= body {
          return None;
        }
        columns = Some((start, end));
      } else if row.starts_with("Dialogue:") || row.starts_with("Comment:") {
        let (start, end) = columns?;
        let cue = cues.next()?;
        let (prefix, payload) = line.split_once(':')?;
        output.push_str(prefix);
        output.push(':');
        for (i, field) in payload.splitn(start.max(end) + 2, ',').enumerate() {
          if i > 0 {
            output.push(',')
          }
          if i != start && i != end {
            output.push_str(field);
            continue;
          }
          let value = field.trim();
          let original = crate::ass::parse_ass_time_str(value)?;
          if crate::ass::format_ass_timestamp(original) != value
            || original != if i == start { cue.start } else { cue.end }
          {
            return None;
          }
          let ms = if i == start { cue.start } else { cue.end };
          output.push_str(&field.replacen(
            value,
            &crate::ass::format_ass_timestamp(ms.saturating_add_signed(delta)),
            1,
          ));
        }
        continue;
      }
    }
    output.push_str(line);
  }
  cues.next().is_none().then_some(output)
}

#[cfg(feature = "ttml")]
fn xml_format(format: Format) -> bool {
  match format {
    Format::Ttml => true,
    #[cfg(feature = "itt")]
    Format::Itt => true,
    #[cfg(feature = "dfxp")]
    Format::Dfxp => true,
    #[allow(unreachable_patterns)]
    _ => false,
  }
}

#[cfg(feature = "ttml")]
fn xml(text: &str, from: Format, to: Format, cues: &[Subtitle], delta: i64) -> Option<String> {
  use quick_xml::{Reader, events::Event};
  const TT: &str = "http://www.w3.org/ns/ttml";
  #[cfg(feature = "dfxp")]
  const OLD: &str = "http://www.w3.org/2006/10/ttaf1";
  const PARAM: &str = "http://www.w3.org/ns/ttml#parameter";
  let namespace = |f: Format| match f {
    #[cfg(feature = "dfxp")]
    Format::Dfxp => OLD,
    _ => TT,
  };
  let source = namespace(from);
  let target = namespace(to);
  let itt = match to {
    #[cfg(feature = "itt")]
    Format::Itt => true,
    #[allow(unreachable_patterns)]
    _ => false,
  };
  let mut reader = Reader::from_str(text);
  let mut output = String::with_capacity(text.len());
  let mut root = false;
  let mut depth = 0usize;
  let mut cues = cues.iter();
  loop {
    let start = reader.buffer_position() as usize;
    let event = reader.read_event().ok()?;
    let raw = text.get(start..reader.buffer_position() as usize)?;
    let empty = matches!(event, Event::Empty(_));
    match event {
      Event::Start(e) | Event::Empty(e) => {
        let name = e.name();
        let tag = name.as_ref();
        // Do not reinterpret arbitrary extension elements in a different namespace.
        if from != to
          && !matches!(
            tag,
            "tt"
              | "head"
              | "styling"
              | "style"
              | "layout"
              | "region"
              | "body"
              | "div"
              | "p"
              | "span"
              | "br"
          )
        {
          return None;
        }
        if depth == 0 {
          if root || tag != "tt" || empty {
            return None;
          }
          root = true;
        } else if tag == "tt" {
          return None;
        }
        if !empty {
          depth += 1
        }
        let cue = if tag == "p" { Some(cues.next()?) } else { None };
        let (mut begin, mut end, mut ns, mut parameter, mut profile) =
          (false, false, false, false, false);
        let mut attrs = Vec::new();
        for attr in e.attributes() {
          let attr = attr.ok()?;
          let key = attr.key.as_ref();
          let value = attr.value.as_ref();
          if from != to
            && !matches!(
              key,
              "xmlns"
                | "xmlns:tts"
                | "xmlns:ttp"
                | "xml:lang"
                | "xml:id"
                | "xml:space"
                | "begin"
                | "end"
                | "style"
                | "region"
            )
            && !key.starts_with("tts:")
          {
            return None;
          }
          let new_value = match key {
            "xmlns" if tag == "tt" && value == source => {
              ns = true;
              target.to_string()
            }
            "xmlns:tts" if tag == "tt" && value == format!("{source}#styling") => {
              format!("{target}#styling")
            }
            "xmlns:ttp" if tag == "tt" && value == PARAM => {
              parameter = true;
              value.to_string()
            }
            "ttp:profile" if tag == "tt" => {
              if from != to {
                return None;
              }
              profile = true;
              value.to_string()
            }
            "begin" | "end" => {
              let cue = cue?;
              let parsed = crate::utils::parse_timestamp(value, Format::Ttml).ok()?;
              if crate::utils::format_timestamp(parsed, "WebVTT") != value {
                return None;
              }
              let ms = if key == "begin" {
                begin = true;
                cue.start
              } else {
                end = true;
                cue.end
              };
              if parsed != ms {
                return None;
              }
              crate::utils::format_timestamp(ms.saturating_add_signed(delta), "WebVTT")
            }
            "dur" | "timeContainer" | "xmlns" | "xmlns:tts" | "xmlns:ttp" => return None,
            _ => value.to_owned(),
          };
          attrs.push((key.to_owned(), new_value));
        }
        if cue.is_some() && !(begin && end) {
          return None;
        }
        if tag == "tt" {
          if !ns {
            return None;
          }
          if from != to && itt && !parameter {
            attrs.push(("xmlns:ttp".into(), PARAM.into()))
          }
          #[cfg(feature = "itt")]
          if from != to && itt && !profile {
            attrs.push(("ttp:profile".into(), crate::itt::ITT_PROFILE.into()))
          }
          let _ = profile;
        }
        if tag == "tt" || cue.is_some() {
          output.push('<');
          output.push_str(tag);
          for (key, value) in attrs {
            output.push(' ');
            output.push_str(&key);
            output.push_str("=\"");
            output.push_str(&value.replace('"', "&quot;"));
            output.push('"');
          }
          output.push_str(if empty { "/>" } else { ">" });
          continue;
        }
      }
      Event::End(_) => depth = depth.checked_sub(1)?,
      Event::DocType(_) => return None,
      Event::Eof => break,
      _ => (),
    }
    output.push_str(raw);
  }
  (root && depth == 0 && cues.next().is_none()).then_some(output)
}

/// Non-default event columns that the common Subtitle model does not carry.
/// Locate trailing SSA columns from the right so commas in Text stay in Text.
#[cfg(feature = "ass")]
pub(super) fn inspect_events(lines: &[String], index: &mut usize, report: &mut super::Report) {
  let mut fields = Vec::new();
  for line in lines {
    let row = line.trim();
    if let Some(format) = row.strip_prefix("Format:") {
      fields = format
        .split(',')
        .map(|x| x.trim().to_ascii_lowercase())
        .collect();
      continue;
    }
    let Some(payload) = row
      .strip_prefix("Dialogue:")
      .or_else(|| row.strip_prefix("Comment:"))
    else {
      continue;
    };
    *index += 1;
    let Some(body) = fields.iter().position(|field| field == "text") else {
      continue;
    };
    let values: Vec<_> = payload.split(',').map(str::trim).collect();
    if values.len() < fields.len() {
      continue;
    }
    let mut margins = false;
    for (i, field) in fields.iter().enumerate() {
      let value = values[if i > body {
        i + values.len() - fields.len()
      } else {
        i
      }];
      if value.is_empty() {
        continue;
      }
      let nonzero = value.parse::<i64>() != Ok(0);
      match field.as_str() {
        "layer" if nonzero => report.record("layer", "dropped", *index),
        "marked" if value.trim_start_matches("Marked=") != "0" => {
          report.record("marked", "dropped", *index)
        }
        "marginl" | "marginr" | "marginv" if nonzero => margins = true,
        "effect" => report.record("effect", "dropped", *index),
        _ => (),
      }
    }
    if margins {
      report.record("margins", "dropped", *index)
    }
  }
}

/// Project visible ASS/SSA events to SRT while preserving original event
/// ordinals for the comparisons after re-parsing the output.
#[cfg(all(feature = "ass", feature = "srt"))]
pub(super) fn project_ass_srt(
  file: &mut crate::SubtitleFile,
  report: &mut super::Report,
) -> Option<Vec<usize>> {
  use crate::SubtitleFormat;
  let events = match file {
    crate::SubtitleFile::Ass(data) => data,
    #[cfg(feature = "ssa")]
    crate::SubtitleFile::Ssa(data) => data,
    _ => return None,
  };
  if report.to != Format::Srt {
    return None;
  }

  let mut ordinals = Vec::with_capacity(events.subtitles.len());
  for (i, cue) in events.subtitles.iter_mut().enumerate() {
    if cue.is_comment {
      report.record("comment", "dropped", i + 1);
      continue;
    }
    ordinals.push(i);
    // The ASS parser has already decoded escapes and skipped drawing
    // commands in these parts. Keep the parts for style/karaoke auditing.
    if cue.text.contains('{') {
      report.record("override", "dropped", i + 1);
    }
    if cue.text.contains("\\N") || cue.text.contains("\\n") {
      report.record("line_break", "converted", i + 1);
    }
    if cue.text.contains("\\h") {
      report.record("hard_space", "approximated", i + 1);
    }
    cue.text = cue.text_parts.iter().map(|p| p.text.as_str()).collect();
  }
  file.subtitles_mut().retain(|cue| !cue.is_comment);
  Some(ordinals)
}
