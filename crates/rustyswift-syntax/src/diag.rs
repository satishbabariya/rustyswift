//! Syntax diagnostics. The driver renders these through rustc's diagnostic machinery.

use crate::span::Span;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Error,
    Warning,
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub level: Level,
    pub message: String,
    pub span: Span,
    /// secondary labelled spans
    pub labels: Vec<(Span, String)>,
    pub notes: Vec<String>,
    /// (span, replacement text, message)
    pub suggestion: Option<(Span, String, String)>,
}

impl Diagnostic {
    /// Every span of the diagnostic `by` bytes later.
    pub fn shift(&mut self, by: u32) {
        self.span = self.span.shifted(by);
        for (s, _) in &mut self.labels {
            *s = s.shifted(by);
        }
        if let Some((s, _, _)) = &mut self.suggestion {
            *s = s.shifted(by);
        }
    }

    pub fn error(span: Span, message: impl Into<String>) -> Diagnostic {
        Diagnostic { level: Level::Error, message: message.into(), span, labels: vec![], notes: vec![], suggestion: None }
    }
    pub fn warning(span: Span, message: impl Into<String>) -> Diagnostic {
        Diagnostic { level: Level::Warning, ..Diagnostic::error(span, message) }
    }
    pub fn with_label(mut self, span: Span, label: impl Into<String>) -> Self {
        self.labels.push((span, label.into()));
        self
    }
    pub fn with_note(mut self, note: impl Into<String>) -> Self {
        self.notes.push(note.into());
        self
    }
    pub fn with_suggestion(mut self, span: Span, replacement: impl Into<String>, msg: impl Into<String>) -> Self {
        self.suggestion = Some((span, replacement.into(), msg.into()));
        self
    }
}
