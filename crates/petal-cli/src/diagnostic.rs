use std::path::Path;

use petal_diagnostic::{Diagnostic, DiagnosticSeverity};

pub fn print_diagnostics(source: &str, source_path: &Path, diagnostics: &[Diagnostic]) {
    for diagnostic in diagnostics {
        let prefix = if diagnostic.severity == DiagnosticSeverity::Error {
            "error"
        } else {
            "warn"
        };

        let (line_num, column_num) = diagnostic.span.line_and_column(source).unwrap_or_default();

        println!(
            "{:>5}({}:{}:{}): {}",
            prefix,
            source_path.display(),
            line_num + 1,
            column_num + 1,
            diagnostic.message
        );
    }
}
