//! Exact geometric, typographic, and WCAG 2.1 layout QA (`eval`) + iterative `--autofix` solver.

pub mod autofix;
pub mod checker;

pub use autofix::{AutofixAction, AutofixOutcome, autofix_document};
pub use checker::{Defect, DefectKind, EvalReport, PageComposition, evaluate_scene};
