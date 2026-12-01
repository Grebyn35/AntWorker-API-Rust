//! OPS-09 and SEC-13, in `check-layout`: where a job is declared, its kind's module, and each
//! kind declared by one implementation of `Job`, in a form that the check reads.

use super::{MODULES, PLATFORM};
use crate::Finding;

/// OPS-09: a job of `app` is declared in its module's `jobs.rs`, and each kind starts with its
/// module's name, or `platform.` in `platform`. A line declares a job when it implements one, as
/// [`implements_job`] reads it, or when its code holds `.queued(`, `.queued_email(` or
/// `.periodic(`.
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
    // A file of `platform` that fills the registry itself, as its sweeps do, rather than through
    // the registry's own `periodic` and `queued`, names each kind in a literal apart from the
    // call that registers it, so each literal that could be a kind is read as one.
    let fills = path.starts_with(PLATFORM)
        && (text.contains("periodic.insert(") || text.contains("queued.insert("))
        && !text.contains("fn periodic")
        && !text.contains("fn queued");
    let mut findings = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let code = crate::text::rust_code(line);
        let declares = implements_job(code)
            || [".queued(", ".queued_email(", ".periodic("]
                .iter()
                .any(|declaration| code.contains(declaration));
        let in_jobs = matches!(module, Some((_, true))) || path.starts_with(PLATFORM);
        if declares && !in_jobs {
            findings.push(Finding::new(
                path,
                index + 1,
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

/// The form of a queued job's kind, which OPS-09 reads: `const KIND: &'static str = "` and the
/// kind, a string literal, then its closing quote.
const KIND_FORM: &str = "const KIND: &'static str = \"";

/// The parts of `code`, a line's Rust without its comment, outside its string literals: those
/// before its first `"`, between a literal's closing `"` and the next, and after its last.
fn outside_strings(code: &str) -> Vec<&str> {
    code.split('"').step_by(2).collect()
}

/// Whether `code`, a line's Rust without its comment, implements `Job`: outside its string
/// literals, it holds `impl`, and `Job` followed by ` for ` or `<`, as `impl Job for`,
/// `impl jobs::Job for` and `impl Job<Checked> for` do.
fn implements_job(code: &str) -> bool {
    let outside = outside_strings(code);
    let holds = |text: &str| outside.iter().any(|part| part.contains(text));
    holds("impl") && (holds("Job for ") || holds("Job<"))
}

/// OPS-09 and SEC-13: the kinds of queued jobs that the files of `platform` and `app` declare, each
/// declared by one implementation of `Job`. In a file's code before its test module, a line that
/// implements `Job`, as [`implements_job`] reads it, opens a job's implementation, and a line that
/// starts with `}` closes it; the first line from the one that opens it that holds `const KIND`
/// declares the job's kind, in [`KIND_FORM`], whose literal holds no `\`. A kind in another form,
/// or one that holds a `\`, which an escape may give another spelling of a kind, is refused, since
/// its kind can't be read, and so is a line that, outside its string literals, holds `Job as`
/// before a space or at its end, as a `use` does that names `Job` otherwise, whose implementations
/// [`implements_job`] wouldn't read.
/// The dispatcher finds a job's handler by its kind alone, so a second implementation of a kind,
/// such as a `Job` beside a `Job<Checked>`, would run the other's handler with what that handler is
/// given (ADR-0272).
#[derive(Default)]
pub(super) struct Kinds(std::collections::HashMap<String, (String, usize)>);

impl Kinds {
    /// Reads the kinds that `code`, the lines of the file at `path` before its test module,
    /// declares, with a finding for one that it can't read, for a `Job` named otherwise, and for
    /// a kind that a line read before declared.
    pub(super) fn read(&mut self, path: &str, code: &[&str], findings: &mut Vec<Finding>) {
        let mut in_job = false;
        for (index, line) in code.iter().enumerate() {
            let code = crate::text::rust_code(line);
            if outside_strings(code)
                .iter()
                .any(|part| part.contains("Job as ") || part.trim_end().ends_with("Job as"))
            {
                findings.push(Finding::new(
                    path,
                    index + 1,
                    "`Job` keeps its name, so that check-layout reads its implementations (OPS-09)",
                ));
            }
            if implements_job(code) {
                in_job = true;
            } else if code.starts_with('}') {
                in_job = false;
            }
            if !in_job || !code.contains("const KIND") {
                continue;
            }
            in_job = false;
            let Some(kind) = code
                .split_once(KIND_FORM)
                .and_then(|(_, rest)| rest.split_once('"'))
                .map(|(kind, _)| kind)
                .filter(|kind| !kind.contains('\\'))
            else {
                findings.push(Finding::new(
                    path,
                    index + 1,
                    format!(
                        "a job's kind is declared as `{KIND_FORM}<kind>\"`, with no `\\` (OPS-09)"
                    ),
                ));
                continue;
            };
            match self.0.get(kind) {
                Some((first, at)) => findings.push(Finding::new(
                    path,
                    index + 1,
                    format!("the kind `{kind}` is declared again, first at {first}:{at} (OPS-09)"),
                )),
                None => {
                    self.0.insert(kind.to_owned(), (path.to_owned(), index + 1));
                }
            }
        }
    }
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
