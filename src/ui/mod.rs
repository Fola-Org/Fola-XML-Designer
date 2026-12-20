//! Editor panels: menubar, left (layers + components), right (inspector),
//! timeline, plus the XML examiner and about windows.

pub mod about;
pub mod left;
pub mod menubar;
pub mod right;
pub mod timeline;
pub mod xmlview;

use crate::xml::Diagnostic;

/// Human-readable diagnostics list for the examiner window.
pub fn format_diagnostics(diag: &[Diagnostic]) -> String {
    if diag.is_empty() {
        return "No problems found - the document parses cleanly.".to_string();
    }
    diag.iter()
        .map(|d| format!("line {:>4}: {}", d.line, d.message))
        .collect::<Vec<_>>()
        .join("\n")
}
