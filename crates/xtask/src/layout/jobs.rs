//! OPS-09, in `check-layout`: where a job is declared, and its kind's module.

use super::{MODULES, PLATFORM};
use crate::Finding;

/// OPS-09: a job of `app` is declared in its module's `jobs.rs`, and each kind starts with its
/// module's name, or `platform.` in `platform`. A job is declared by an implementation of `Job`,
/// as [`implements_job`] reads its header, from the line whose code holds an item's `impl`, as
/// [`item_impl`] finds it, to the line that holds its `{`, the lines that rustfmt splits it into
/// joined; and by a line whose code holds `.queued(`, `.queued_email(` or `.periodic(`. The
/// finding of an implementation is on the line that holds its `impl`.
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
            None if item_impl(code).is_some() && code.contains('{') => {
                implements_job(code).then_some(index)
            }
            None if item_impl(code).is_some() => {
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

/// Where `code`, a line's Rust, or a header that [`jobs`] joins, holds `impl` as the first word of
/// an item: outside its string literals, after nothing but spaces, or after a `;`, a `{`, a `}`, a
/// `]` or `unsafe`, and followed by a space or a `<`, as in `impl Job for` and `impl<T> Job for`,
/// and not in `-> impl Future<...>` or `fn simple<J: Job<Checked>>`.
fn item_impl(code: &str) -> Option<usize> {
    let mut offset = 0;
    for (index, part) in code.split('"').enumerate() {
        if index % 2 == 0 {
            for (at, _) in part.match_indices("impl") {
                let before = part[..at].trim_end();
                let starts = if before.is_empty() {
                    index == 0
                } else {
                    before.ends_with([';', '{', '}', ']']) || before.ends_with("unsafe")
                };
                let after = part[at + "impl".len()..].chars().next();
                if starts && matches!(after, Some(' ' | '<')) {
                    return Some(offset + at);
                }
            }
        }
        offset += part.len() + 1;
    }
    None
}

/// Whether `header`, an implementation's header as [`jobs`] joins it, implements `Job`: the trait
/// that it names, from its `impl`, after the generic parameters that follow `impl`, to ` for `, is
/// `Job`, or a path that ends with `::Job`, with or without generic arguments, as in
/// `impl Job for`, `impl<T> jobs::Job for` and `impl Job<Checked> for`, where
/// `impl<J: Job<Checked>> Describe for J` implements `Describe`.
fn implements_job(header: &str) -> bool {
    let Some(at) = item_impl(header) else {
        return false;
    };
    let named = after_generics(header[at + "impl".len()..].trim_start());
    let Some((path, _)) = named.split_once(" for ") else {
        return false;
    };
    let path = path.split('<').next().unwrap_or_default().trim();
    path.rsplit("::").next() == Some("Job")
}

/// `text` after the generic parameters it starts with, between a `<` and the `>` that closes it,
/// or `text` itself when it starts with none; the `>` of a `->` closes nothing.
fn after_generics(text: &str) -> &str {
    if !text.starts_with('<') {
        return text;
    }
    let mut depth = 0_usize;
    let mut previous = ' ';
    for (at, character) in text.char_indices() {
        match character {
            '<' => depth += 1,
            '>' if previous != '-' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return &text[at + 1..];
                }
            }
            _ => {}
        }
        previous = character;
    }
    ""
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
