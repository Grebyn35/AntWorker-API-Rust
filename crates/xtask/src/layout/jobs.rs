//! OPS-09, in `check-layout`: where a job is declared, and its kind's module.

use super::{MODULES, PLATFORM};
use crate::Finding;

/// OPS-09: a job of `app` is declared in its module's `jobs.rs`, and each kind starts with its
/// module's name, or `platform.` in `platform`. A job is declared by an implementation of `Job`,
/// whose header [`implements_job`] reads, from the line whose code holds `impl`, outside its string
/// literals, as a word followed by a space or a `<`, to the line that holds its `{`, the lines
/// that rustfmt splits it into joined; and by a line whose code holds `.queued(`, `.queued_email(`
/// or `.periodic(`. The finding of an implementation is on the line that holds its `impl`.
pub(super) fn jobs(path: &str, text: &str) -> Vec<Finding> {
    let module = path
        .strip_prefix(MODULES)
        .and_then(|rest| rest.split_once('/'))
        .map(|(module, rest)| (module, rest == "jobs.rs" || rest.starts_with("jobs/")));
    let prefix = match module {
        Some((module, _)) => format!("{module}."),
        None if path.starts_with(PLATFORM) => "platform.".to_owned(),
        None => String::new(),
    };
    let in_jobs = matches!(module, Some((_, true))) || path.starts_with(PLATFORM);
    // A file of `platform` that fills the registry itself, as its sweeps do, rather than through
    // the registry's own `periodic` and `queued`, names each kind in a literal apart from the
    // call that registers it, so each literal that could be a kind is read as one.
    let fills = path.starts_with(PLATFORM)
        && (text.contains("periodic.insert(") || text.contains("queued.insert("))
        && !text.contains("fn periodic")
        && !text.contains("fn queued");
    let mut findings = Vec::new();
    let mut header: Option<(usize, String)> = None;
    for (index, line) in text.lines().enumerate() {
        let code = crate::text::rust_code(line);
        let implemented = match header.take() {
            Some((start, mut joined)) => {
                joined.push(' ');
                joined.push_str(code.trim());
                if code.contains('{') {
                    implements_job(&joined).then_some(start)
                } else {
                    header = Some((start, joined));
                    None
                }
            }
            None if opens_impl(code) && code.contains('{') => implements_job(code).then_some(index),
            None if opens_impl(code) => {
                header = Some((index, code.trim().to_owned()));
                None
            }
            None => None,
        };
        let registers = [".queued(", ".queued_email(", ".periodic("]
            .iter()
            .any(|declaration| code.contains(declaration));
        let declarations = implemented.into_iter().chain(registers.then_some(index));
        for at in declarations.filter(|_| !in_jobs) {
            findings.push(Finding::new(
                path,
                at + 1,
                "a job is declared in its module's jobs.rs (OPS-09)",
            ));
        }
        let declared = code
            .split_once(KIND_FORM)
            .or_else(|| code.split_once(".periodic(\""))
            .and_then(|(_, rest)| rest.split_once('"'))
            .map(|(kind, _)| kind);
        let literals = if fills {
            kind_literals(code)
        } else {
            Vec::new()
        };
        for kind in declared.into_iter().chain(literals) {
            if !kind.starts_with(&prefix) {
                findings.push(Finding::new(
                    path,
                    index + 1,
                    format!("the kind `{kind}` doesn't start with `{prefix}` (OPS-09)"),
                ));
            }
        }
    }
    findings
}

/// The form of a queued job's kind that OPS-09 reads: `const KIND: &'static str = "` and the kind,
/// then its closing quote.
const KIND_FORM: &str = "const KIND: &'static str = \"";

/// The parts of `code`, a line's Rust without its comment, outside its string literals: those
/// before its first `"`, between a literal's closing `"` and the next, and after its last.
fn outside_strings(code: &str) -> Vec<&str> {
    code.split('"').step_by(2).collect()
}

/// Whether `code`, a line's Rust without its comment, opens an implementation's header: outside
/// its string literals, it holds `impl` as a word, after no letter, digit or `_`, followed by a
/// space or a `<`, as `impl Job for` and `impl<T> Job for` do, and `fn simple<J: Job<Checked>>`
/// doesn't.
fn opens_impl(code: &str) -> bool {
    outside_strings(code).iter().any(|part| {
        part.match_indices("impl").any(|(at, _)| {
            let before = part[..at].chars().next_back();
            let after = part[at + "impl".len()..].chars().next();
            !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
                && matches!(after, Some(' ' | '<'))
        })
    })
}

/// Whether `header`, an implementation's header as [`jobs`] joins it, implements `Job`: outside
/// its string literals, it holds `Job` followed by ` for ` or `<`, as `impl Job for`,
/// `impl jobs::Job for` and `impl Job<Checked> for` do.
fn implements_job(header: &str) -> bool {
    outside_strings(header)
        .iter()
        .any(|part| part.contains("Job for ") || part.contains("Job<"))
}

/// The string literals of `code` that could be kinds: `snake_case` words joined by dots.
fn kind_literals(code: &str) -> Vec<&str> {
    let word = |text: &str| {
        text.starts_with(|c: char| c.is_ascii_lowercase())
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    code.split('"')
        .skip(1)
        .step_by(2)
        .filter(|literal| literal.split('.').all(word))
        .collect()
}
