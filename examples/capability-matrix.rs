//! Generate the default build's capability table.
use subtitler::conversion::capabilities;
fn main() {
  println!("# Conversion capabilities\n");
  println!(
    "Generated with `cargo run --quiet --example capability-matrix`. Each row has a reader and writer. Document features describe selected source support. An empty cell makes no claim. No iframe support is asserted.\n"
  );
  println!(
    "Format | Writer timing | Selected source features | Writer features | Checks | Cross-format source audit"
  );
  println!("---|---|---|---|---|---");
  for c in capabilities() {
    println!(
      "{:?} | {} | {} | {} | {} | {}",
      c.format,
      c.timing,
      c.document_features.join(", "),
      c.writer_features.join(", "),
      c.validation.join(", "),
      c.audit
    )
  }
  println!(
    "\nPlain cues are checked by reading the emitted bytes. SAMI, SCC and EBU STL are conditional only for basic cues; class selectors, SCC control streams and STL block extensions are reported as unverified or dropped. Conditional audits cover reconstructed plain lines (SBV, MicroDVD, MPL2, Spruce and LRC), segment-only Whisper at millisecond precision, ASS/SSA to same-format timing edits, and a conservative TTML-family XML subset. Unknown fields and unsupported syntax still fail closed. Partial source audits always report unverified document data. Strict mode refuses those paths. Unedited same-format conversions preserve original bytes.\n"
  );
  println!(
    "The matrix_reports test in tests/trusted.rs exercises all compiled pairs with one synthetic cue. It checks report serialization and selected losses. It does not establish full feature fidelity."
  );
}
