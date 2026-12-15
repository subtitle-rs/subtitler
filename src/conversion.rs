//! Byte-preserving output and conservative conversion audits.
use crate::{Format, SubtitleFile, SubtitleFormat, parse_bytes_as};
use serde::{Deserialize, Serialize};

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
  pub document_features: &'static [&'static str],
  pub audit: &'static str,
}
pub fn capabilities() -> Vec<Capability> {
  use Format::*;
  vec![
    #[cfg(feature = "srt")]
    Capability {
      format: Srt,
      timing: "milliseconds",
      document_features: &[],
      audit: "plain cues",
    },
    #[cfg(feature = "vtt")]
    Capability {
      format: Vtt,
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
      timing: "centiseconds",
      document_features: &["style", "fonts", "override", "metadata"],
      audit: "partial",
    },
    #[cfg(feature = "ssa")]
    Capability {
      format: Ssa,
      timing: "centiseconds",
      document_features: &["style", "metadata"],
      audit: "partial",
    },
    #[cfg(feature = "microdvd")]
    Capability {
      format: MicroDvd,
      timing: "frames",
      document_features: &[],
      audit: "partial",
    },
    #[cfg(feature = "spruce")]
    Capability {
      format: Spruce,
      timing: "frames",
      document_features: &[],
      audit: "partial",
    },
    #[cfg(feature = "subviewer")]
    Capability {
      format: SubViewer,
      timing: "centiseconds",
      document_features: &[],
      audit: "partial",
    },
    #[cfg(feature = "ttml")]
    Capability {
      format: Ttml,
      timing: "milliseconds",
      document_features: &["style", "position", "profile", "language"],
      audit: "partial",
    },
    #[cfg(feature = "sbv")]
    Capability {
      format: Sbv,
      timing: "milliseconds",
      document_features: &[],
      audit: "partial",
    },
    #[cfg(feature = "lrc")]
    Capability {
      format: Lrc,
      timing: "centiseconds",
      document_features: &["karaoke", "metadata"],
      audit: "partial",
    },
    #[cfg(feature = "sami")]
    Capability {
      format: Sami,
      timing: "milliseconds",
      document_features: &[],
      audit: "partial",
    },
    #[cfg(feature = "mpl2")]
    Capability {
      format: Mpl2,
      timing: "frames",
      document_features: &[],
      audit: "partial",
    },
    #[cfg(feature = "scc")]
    Capability {
      format: Scc,
      timing: "frames",
      document_features: &[],
      audit: "partial",
    },
    #[cfg(feature = "ebu_stl")]
    Capability {
      format: EbuStl,
      timing: "frames",
      document_features: &[],
      audit: "partial",
    },
    #[cfg(feature = "dfxp")]
    Capability {
      format: Dfxp,
      timing: "milliseconds",
      document_features: &[],
      audit: "partial",
    },
    #[cfg(feature = "itt")]
    Capability {
      format: Itt,
      timing: "milliseconds",
      document_features: &[],
      audit: "partial",
    },
    #[cfg(feature = "whisper")]
    Capability {
      format: Whisper,
      timing: "milliseconds",
      document_features: &["words"],
      audit: "partial",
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
  pub feature: String,
  pub result: String,
  pub count: usize,
  pub examples: Vec<usize>,
}
#[derive(Debug, Serialize, Deserialize, PartialEq)]
pub struct Report {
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
      .position(|e| e.feature == feature && e.result == result)
      .unwrap_or_else(|| {
        self.entries.push(Entry {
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

fn inspect_source(input: &[u8], r: &mut Report) -> anyhow::Result<()> {
  #[cfg(feature = "ebu_stl")]
  if r.from == Format::EbuStl {
    r.record("binary_metadata", "unverified", 0);
    return Ok(());
  }
  let text = crate::encoding::decode_to_string(input).map_err(anyhow::Error::from)?;
  #[cfg(feature = "vtt")]
  if r.from == Format::Vtt {
    use crate::vtt::{VttBlock, parse_document};
    let doc = parse_document(&text)?;
    if doc.header.as_deref().is_some_and(|h| h.trim() != "WEBVTT") {
      r.record("header", "dropped", 0)
    }
    for (i, b) in doc.blocks.iter().enumerate() {
      r.record(
        match b {
          VttBlock::Note(_) => "note",
          VttBlock::Style(_) => "style",
          VttBlock::Region(_) => "region",
        },
        "dropped",
        i + 1,
      );
    }
    for (i, c) in doc.cues.iter().enumerate() {
      if c.id.is_some() {
        r.record("identifier", "dropped", i + 1)
      }
      for (tag, key) in [
        ("<ruby", "ruby"),
        ("<lang", "language"),
        ("<v ", "voice"),
        ("<c.", "class"),
      ] {
        if c.text.contains(tag) {
          r.record(key, "unverified", i + 1)
        }
      }
    }
    return Ok(());
  }
  #[cfg(feature = "srt")]
  if r.from == Format::Srt {
    return Ok(());
  }
  r.record("document", "unverified", 0);
  for (marker, key) in [
    ("[Fonts]", "fonts"),
    ("[Script Info]", "metadata"),
    ("{\\k", "karaoke"),
    ("xml:lang", "language"),
    ("<style", "style"),
    ("\"words\"", "words"),
  ] {
    if text.contains(marker) {
      r.record(key, "unverified", 0)
    }
  }
  Ok(())
}

/// Compare emitted bytes after re-parsing. Unknown document projections fail closed.
pub fn convert_with_report(
  input: &[u8],
  from: Format,
  to: Format,
  opts: &ConvertOptions,
) -> Result<ConversionOutcome, ConversionError> {
  let mut file = if opts.from_words {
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
  let mut r = Report {
    schema_version: 1,
    from,
    to,
    complete: true,
    rejected: false,
    entries: vec![],
    shift: opts.shift,
    from_words: opts.from_words,
  };
  if from == to && !opts.from_words && opts.shift.unwrap_or_default() == 0 {
    return Ok(ConversionOutcome {
      output: input.to_vec(),
      report: r,
    });
  }
  inspect_source(input, &mut r)?;
  if file.subtitles().is_empty() {
    r.record("empty_input", "unverified", 0)
  }
  if let Some(delta) = opts.shift {
    for (i, s) in file.subtitles_mut().iter_mut().enumerate() {
      if s.start.checked_add_signed(delta).is_none() || s.end.checked_add_signed(delta).is_none() {
        r.record("shift_clipping", "approximated", i + 1)
      }
      s.start = s.start.saturating_add_signed(delta);
      s.end = s.end.saturating_add_signed(delta);
    }
  }
  let output = render_bytes(&file, to);
  if let Ok(decoded) = parse_bytes_as(&output, to) {
    let actual = decoded.subtitles();
    if actual.len() != file.subtitles().len() {
      r.record("cue_count", "unverified", 0)
    }
    for (i, a) in file.subtitles().iter().enumerate() {
      let Some(b) = actual.get(i) else {
        r.record("cue", "dropped", i + 1);
        continue;
      };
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
      if a.text.contains(['<', '{']) {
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
      check!(settings);
      check!(style);
      check!(style_props);
      check!(position);
      check!(actor);
      if a.is_comment != b.is_comment {
        r.record("comment", "approximated", i + 1)
      }
      if !a.text_parts.is_empty() && a.text_parts != b.text_parts {
        r.record("text_parts", "unverified", i + 1)
      }
    }
  } else {
    r.record("output_parse", "unverified", 0)
  }
  r.entries
    .sort_by(|a, b| (&a.feature, &a.result).cmp(&(&b.feature, &b.result)));
  if opts.strict && !r.entries.is_empty() {
    r.rejected = true;
    return Err(ConversionError::Rejected(r));
  }
  Ok(ConversionOutcome { output, report: r })
}
