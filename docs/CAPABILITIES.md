# Conversion capabilities

Generated with `cargo run --quiet --example capability-matrix`. Each row has a reader and writer. Document features describe selected source support. An empty cell makes no claim. No iframe support is asserted.

Format | Writer timing | Selected source features | Writer features | Checks | Cross-format source audit
---|---|---|---|---|---
Srt | milliseconds | inline_style | generated_index | timing, guideline | plain cues
Vtt | milliseconds | note, style, region, identifier, ruby, language, voice | settings, generated_identifier | timing, guideline | plain cues
Ass | centiseconds | style, fonts, override, metadata, karaoke, position | style, actor, fonts, metadata | timing, guideline | conditional
Ssa | centiseconds | style, metadata | ass_compatibility_writer | timing, guideline | conditional
MicroDvd | frames |  | fps_header | timing, guideline | conditional
Spruce | frames |  |  | timing, guideline | conditional
SubViewer | centiseconds | header | header | timing, guideline | partial
Ttml | milliseconds | style, position, profile, language | style, position | timing, guideline, imsc_text_subset | conditional
Sbv | milliseconds |  |  | timing, guideline | conditional
Lrc | centiseconds | multi_timestamp | karaoke | timing, guideline | conditional
Sami | milliseconds | header, class_styles | header, sync_cues | timing, guideline | conditional
Mpl2 | frames |  |  | timing, guideline | conditional
Scc | frames |  | caption_stream, drop_frame | timing, guideline | conditional
EbuStl | frames |  | binary, basic_position | timing, guideline | conditional
Dfxp | milliseconds | style, position, namespace | style, position, namespace | timing, guideline, imsc_text_subset | conditional
Itt | milliseconds | style, position, profile | style, position, profile | timing, guideline, imsc_text_subset | conditional
Whisper | milliseconds | words | segments | timing, guideline | conditional

Plain cues are checked by reading the emitted bytes. SAMI, SCC and EBU STL are conditional only for basic cues; class selectors, SCC control streams and STL block extensions are reported as unverified or dropped. Conditional audits cover reconstructed plain lines (SBV, MicroDVD, MPL2, Spruce and LRC), segment-only Whisper at millisecond precision, ASS/SSA to same-format timing edits, and a conservative TTML-family XML subset. Unknown fields and unsupported syntax still fail closed. Partial source audits always report unverified document data. Strict mode refuses those paths. Unedited same-format conversions preserve original bytes.

The matrix_reports test in tests/trusted.rs exercises all compiled pairs with one synthetic cue. It checks report serialization and selected losses. It does not establish full feature fidelity.
