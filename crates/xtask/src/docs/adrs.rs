//! The architecture decision records (ADRs) keep their format, and one that the newest final
//! release holds keeps its text but its status (DOC-10).
//! - `docs/adr/` holds only ADRs, each in a file named `NNNN-<slug>.md`: four digits, then
//!   lowercase ASCII letters and digits in words joined by `-`, and no two of whose files have
//!   one number, which a file that the release holds, as below, keeps.
//! - An ADR's first line is `# ADR-NNNN: `, with the file's number and one space, then its title,
//!   which starts with a character other than whitespace. Outside the blocks that three backticks
//!   fence, the other lines that start with `#`, without the blanks at their end, are `## Context`, `## Decision`,
//!   `## Consequences` and `## Status`, in that order, and no others.
//! - Its status, the lines after its first `## Status` outside those blocks that aren't blank, is
//!   one line: `Accepted.`, or `Superseded by ADR-NNNN.`, which names an ADR that exists with a
//!   higher number.
//! - The newest final release is the tag `v*` of the highest version without a prerelease, by
//!   semantic versioning. Each ADR that it holds, as a file at a path under `docs/adr/`, the
//!   repository holds at the same path, with the same text before that `## Status`, and with
//!   the same status where the release's is `Superseded by`. A repository without a final
//!   release, such as a fork before its first, has nothing to keep, nor does an ADR that the
//!   release doesn't hold. The release comes from git's tags, so a checkout needs them: CI's
//!   fetches them.
//!
//! An ADR at a path that the release holds is one that [`frozen`] returns: no other check of
//! `check-docs` finds anything in it, since it records what held when it was accepted, and the
//! IDs and links that it cites may have gone since (DOC-10). The catalog still reads its first
//! line for its ID, and a link of another document into it still resolves against its headings.
//!
//! A copy of the repository that a check makes, such as `check-rename`'s, holds no tag, as a
//! fork made from the template holds none. Its `check-docs` reads the release of the repository
//! it copies, whose root `XTASK_RELEASES_FROM` names, for which ADRs are frozen, and compares no
//! text with it: the copy's removal of parts and its renaming change and delete ADRs as a fork's
//! do before its first release, which DOC-10 allows.

use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use crate::{
    Finding, Outcome,
    catalog::{ADRS, Catalog, adr_heading},
    copy, markdown, release,
    repo::Repo,
};

/// An ADR's sections, in their order.
const SECTIONS: [&str; 4] = ["Context", "Decision", "Consequences", "Status"];

/// The heading that starts an ADR's status.
const STATUS: &str = "## Status";

/// The variable that names the root of the repository whose release a copy of it reads.
const RELEASES_FROM: &str = "XTASK_RELEASES_FROM";

/// The ADRs that the newest final release holds.
pub struct Released {
    /// The release's tag, such as `v1.2.0`.
    pub tag: String,
    /// The text of each ADR that it holds, by its path.
    pub files: BTreeMap<String, String>,
    /// Whether each ADR is read against the release's text, as the repository that holds the tag
    /// is, rather than only kept from the other checks, as a copy of it is.
    pub compared: bool,
}

/// Runs `check-docs`, with the ADRs that the newest final release holds: the release of the
/// repository that `XTASK_RELEASES_FROM` names, where a check's copy of a repository sets it, as
/// `copy::Copy::just` does, and otherwise the repository's own.
pub fn check_against_release(repo: &Repo, catalog: &Catalog) -> Outcome {
    let copied = std::env::var_os(RELEASES_FROM).map(std::path::PathBuf::from);
    let root = copied.clone().unwrap_or_else(copy::root);
    match released(&root) {
        Ok(mut released) => {
            if let Some(released) = released.as_mut() {
                released.compared = copied.is_none();
            }
            let mut outcome = super::check(repo, catalog, released.as_ref());
            if let Some(released) = released {
                outcome.report.push(format!(
                    "check-docs: the ADRs read against the {} that {} holds.",
                    released.files.len(),
                    released.tag
                ));
            }
            outcome
        }
        Err(error) => Outcome {
            report: Vec::new(),
            findings: vec![Finding::new(
                ADRS,
                1,
                format!("can't read the ADRs of the newest final release: {error}"),
            )],
        },
    }
}

/// The ADRs that the newest final release of the repository at `root` holds, or `None` when no
/// tag names a final release.
pub fn released(root: &Path) -> Result<Option<Released>, String> {
    let Some(newest) = release::releases(root)?
        .into_iter()
        .filter(|version| !version.is_prerelease())
        .max()
    else {
        return Ok(None);
    };
    let tag = format!("v{newest}");
    let listing = git(
        root,
        &["ls-tree", "-r", "-z", "--name-only", &tag, "--", ADRS],
        None,
    )?;
    let paths: Vec<String> = String::from_utf8_lossy(&listing)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_owned)
        .collect();
    let requests: String = paths.iter().map(|path| format!("{tag}:{path}\n")).collect();
    let mut objects = git(root, &["cat-file", "--batch"], Some(&requests))?.into_iter();
    let mut files = BTreeMap::new();
    for path in paths {
        // Each object comes as `<name> blob <size>`, a newline, its bytes and a newline.
        let header: Vec<u8> = objects.by_ref().take_while(|byte| *byte != b'\n').collect();
        let header = String::from_utf8_lossy(&header);
        let size = header
            .rsplit(' ')
            .next()
            .and_then(|size| size.parse::<usize>().ok())
            .ok_or_else(|| format!("git cat-file can't read {tag}:{path}: {header}"))?;
        let bytes: Vec<u8> = objects.by_ref().take(size).collect();
        objects.next();
        files.insert(path, String::from_utf8_lossy(&bytes).into_owned());
    }
    Ok(Some(Released {
        tag,
        files,
        compared: true,
    }))
}

/// The paths of the ADRs of `repo` that `released` holds.
pub fn frozen(repo: &Repo, released: Option<&Released>) -> BTreeSet<String> {
    let Some(released) = released else {
        return BTreeSet::new();
    };
    released
        .files
        .keys()
        .filter(|path| repo.has(path))
        .cloned()
        .collect()
}

/// A finding for each file of `docs/adr/` that breaks the format, and for each ADR that changed
/// what `released` holds of it but a status of `Accepted.` (DOC-10).
pub fn check(repo: &Repo, catalog: &Catalog, released: Option<&Released>) -> Vec<Finding> {
    let mut findings = Vec::new();
    let compared = released.filter(|released| released.compared);
    if let Some(released) = compared {
        for path in released.files.keys().filter(|path| !repo.has(path)) {
            findings.push(Finding::new(
                path,
                1,
                format!(
                    "{} holds this ADR, which the repository lacks: an ADR that a final release \
                     holds is neither deleted nor renamed (DOC-10)",
                    released.tag
                ),
            ));
        }
    }
    let numbered: Vec<(&str, &str)> = repo
        .paths()
        .filter_map(|path| Some((path, number(path)?)))
        .collect();
    let frozen = frozen(repo, released);
    for (path, number) in &numbered {
        let shared = numbered
            .iter()
            .any(|(other, its)| its == number && other != path);
        if shared && !frozen.contains(*path) {
            findings.push(Finding::new(
                path,
                1,
                format!(
                    "another file of docs/adr/ holds ADR-{number}: a new decision takes the \
                     number after the highest (DOC-10)"
                ),
            ));
        }
    }
    for path in repo.paths().filter(|path| path.starts_with(ADRS)) {
        let Some(number) = number(path) else {
            findings.push(Finding::new(
                path,
                1,
                "docs/adr/ holds only ADRs, each named `NNNN-<slug>.md`: four digits, then \
                 lowercase ASCII letters and digits in words joined by `-` (DOC-10)",
            ));
            continue;
        };
        let Some(file) = repo.file(path) else {
            continue;
        };
        findings.extend(format(path, number, &file.text, catalog));
        let Some(release) = compared.and_then(|released| released.files.get(path)) else {
            continue;
        };
        let tag = compared.map_or("", |released| released.tag.as_str());
        if let Some(line) = first_difference(body(release), body(&file.text)) {
            findings.push(Finding::new(
                path,
                line,
                format!(
                    "the ADR differs here from what {tag} holds: an ADR that a final release \
                     holds changes only its status (DOC-10)"
                ),
            ));
        } else if status(release).1.starts_with("Superseded")
            && status(release).1 != status(&file.text).1
        {
            findings.push(Finding::new(
                path,
                status(&file.text).0,
                format!(
                    "{tag} holds the ADR as superseded, `{}`: that status changes no more \
                     (DOC-10)",
                    status(release).1
                ),
            ));
        }
    }
    findings
}

/// The number that the name of the file at `path` gives its ADR, or `None` for a name that
/// isn't `NNNN-<slug>.md`, or a file in a directory under `docs/adr/`.
fn number(path: &str) -> Option<&str> {
    let name = path.strip_prefix(ADRS)?.strip_suffix(".md")?;
    let (number, slug) = name.split_once('-')?;
    let words = slug.split('-').all(|word| {
        !word.is_empty()
            && word
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
    });
    (number.len() == 4 && number.bytes().all(|byte| byte.is_ascii_digit()) && words)
        .then_some(number)
}

/// The findings of the format of the ADR at `path`, whose file's name gives it `number`.
fn format(path: &str, number: &str, text: &str, catalog: &Catalog) -> Vec<Finding> {
    let mut findings = Vec::new();
    let finding = |line: usize, message: String| Finding::new(path, line, message);
    let first = text.lines().next().unwrap_or_default();
    let titled = adr_heading(first).filter(|token| token.number == number);
    let title = first.strip_prefix(&format!("# ADR-{number}: "));
    if titled.is_none()
        || !title.is_some_and(|title| title.starts_with(|c: char| !c.is_whitespace()))
    {
        findings.push(finding(
            1,
            format!("an ADR's first line is `# ADR-{number}: ` and its title (DOC-10)"),
        ));
    }
    let mut sections = Vec::new();
    for (line, heading) in markdown::outside_code(text).filter(|(_, line)| line.starts_with('#')) {
        match heading.strip_prefix("## ") {
            Some(section) if line > 1 => sections.push((line, section.trim_end())),
            _ if line == 1 => {}
            _ => findings.push(finding(
                line,
                "an ADR has no heading but its title and its four sections (DOC-10)".to_owned(),
            )),
        }
    }
    let names: Vec<&str> = sections.iter().map(|(_, section)| *section).collect();
    if names != SECTIONS {
        findings.push(finding(
            sections.first().map_or(1, |(line, _)| *line),
            format!(
                "an ADR's sections are {}, in that order, and no others (DOC-10)",
                SECTIONS.map(|section| format!("`## {section}`")).join(", ")
            ),
        ));
        return findings;
    }
    let (line, written) = status(text);
    let successor = written
        .strip_prefix("Superseded by ADR-")
        .and_then(|rest| rest.strip_suffix('.'));
    let valid = written == "Accepted."
        || successor.is_some_and(|successor| {
            successor.len() == 4
                && successor > number
                && catalog.defines(&format!("ADR-{successor}"))
        });
    if !valid {
        findings.push(finding(
            line,
            "an ADR's status is one line, `Accepted.` or `Superseded by ADR-NNNN.`, which names \
             an ADR that exists with a higher number (DOC-10)"
                .to_owned(),
        ));
    }
    findings
}

/// The index of the line `## Status` of `text`, the first outside the blocks that three
/// backticks fence, with no more
/// after it than blanks, or `None` without one.
fn status_heading(text: &str) -> Option<usize> {
    markdown::outside_code(text)
        .find(|(_, line)| line.trim_end() == STATUS)
        .map(|(line, _)| line - 1)
}

/// The part of `text` before the line that starts its status, the whole of it without one.
fn body(text: &str) -> &str {
    let Some(heading) = status_heading(text) else {
        return text;
    };
    let at: usize = text.split_inclusive('\n').take(heading).map(str::len).sum();
    &text[..at]
}

/// The line under `## Status` that starts the status of the ADR `text`, and its status: the lines
/// under it that aren't blank, joined by a newline.
fn status(text: &str) -> (usize, String) {
    let Some(heading) = status_heading(text) else {
        return (1, String::new());
    };
    let mut under = text
        .lines()
        .enumerate()
        .skip(heading + 1)
        .filter(|(_, line)| !line.trim().is_empty())
        .peekable();
    let line = under.peek().map_or(1, |(index, _)| index + 1);
    let written: Vec<&str> = under.map(|(_, line)| line).collect();
    (line, written.join("\n"))
}

/// The first line, counted from 1, at which `now` differs from `then`, or `None` when they are
/// the same.
fn first_difference(then: &str, now: &str) -> Option<usize> {
    if then == now {
        return None;
    }
    let mut lines = then.split_inclusive('\n').zip(now.split_inclusive('\n'));
    let same = lines.by_ref().take_while(|(then, now)| then == now).count();
    Some(same + 1)
}

/// Runs git with `args` in `root`, with `input` on its standard input, and returns what it wrote
/// on its standard output.
fn git(root: &Path, args: &[&str], input: Option<&str>) -> Result<Vec<u8>, String> {
    let failed = |error: std::io::Error| format!("git {}: {error}", args.join(" "));
    let mut child = Command::new("git")
        .args(args)
        .current_dir(root)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(failed)?;
    // Written from a thread of its own, since git writes its output while it reads its input,
    // and stops reading once the pipe of its output is full.
    let writer = input.zip(child.stdin.take()).map(|(input, mut stdin)| {
        let input = input.to_owned();
        std::thread::spawn(move || stdin.write_all(input.as_bytes()))
    });
    let output = child.wait_with_output().map_err(failed)?;
    if let Some(writer) = writer {
        writer
            .join()
            .map_err(|_| format!("git {}: its input's writer panicked", args.join(" ")))?
            .map_err(failed)?;
    }
    if !output.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(output.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{catalog, repo};

    /// An ADR numbered `number` with `status`.
    fn adr(number: &str, status: &str) -> String {
        format!(
            "# ADR-{number}: A title\n\n## Context\n\nWhy.\n\n## Decision\n\nWhat.\n\n\
             ## Consequences\n\nWhat follows.\n\n## Status\n\n{status}\n"
        )
    }

    /// The messages of the check of `files`, as `released` holds the ADRs, with the line of
    /// each.
    fn messages(files: &[(&str, &str)], released: Option<&Released>) -> Vec<String> {
        let repo = Repo::of(files);
        check(&repo, &Catalog::read(&repo), released)
            .iter()
            .map(|finding| format!("{}:{}: {}", finding.path, finding.line, finding.message))
            .collect()
    }

    /// A release, `v1.0.0`, that holds `files`.
    fn release(files: &[(&str, &str)]) -> Released {
        Released {
            tag: "v1.0.0".to_owned(),
            files: files
                .iter()
                .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
                .collect(),
            compared: true,
        }
    }

    #[test]
    fn doc_10_docs_adr_holds_only_adrs_named_by_number_and_slug() {
        let good = adr("0001", "Accepted.");
        assert!(messages(&[("docs/adr/0001-a-title-2.md", &good)], None).is_empty());

        for path in [
            "docs/adr/README.md",
            "docs/adr/1-a-title.md",
            "docs/adr/0001_a_title.md",
            "docs/adr/0001-A-title.md",
            "docs/adr/0001-a--title.md",
            "docs/adr/0001.md",
            "docs/adr/00001-a-title.md",
            "docs/adr/000a-a-title.md",
            "docs/adr/0001-a-title.txt",
            "docs/adr/old/0001-a-title.md",
        ] {
            let found = messages(&[(path, &good)], None);
            assert_eq!(found.len(), 1, "{path}: {found:?}");
            assert!(found[0].contains("docs/adr/ holds only ADRs"), "{found:?}");
        }
    }

    #[test]
    fn doc_10_an_adr_starts_with_its_number_and_title() {
        let title = "an ADR's first line is `# ADR-0002: ` and its title (DOC-10)";
        for first in [
            "# ADR-0003: Another's number",
            "# ADR-0002:",
            "# ADR-0002:   ",
            "# ADR-0002:A title",
            "# ADR-0002:\tA title",
            "# ADR-0002:  A title",
            "# ADR-0002 A title",
            "## ADR-0002: A title",
            "A title",
        ] {
            let text = adr("0002", "Accepted.").replacen("# ADR-0002: A title", first, 1);
            let found = messages(&[("docs/adr/0002-two.md", &text)], None);
            assert!(
                found.contains(&format!("docs/adr/0002-two.md:1: {title}")),
                "{first}: {found:?}"
            );
        }
    }

    #[test]
    fn doc_10_an_adr_has_four_sections_in_order_and_no_other_heading() {
        let sections = "an ADR's sections are `## Context`, `## Decision`, `## Consequences`, \
                        `## Status`, in that order, and no others (DOC-10)";
        let good = adr("0001", "Accepted.");
        let path = "docs/adr/0001-one.md";
        for text in [
            good.replace(
                "## Decision\n\nWhat.\n\n## Consequences",
                "## Consequences\n\nWhat.\n\n## Decision",
            ),
            good.replace("## Consequences\n\nWhat follows.\n\n", ""),
            good.replace("## Status", "## Notes\n\nMore.\n\n## Status"),
            good.replace("## Context", "##  Context"),
            good.replace("## Context", "## context"),
        ] {
            let found = messages(&[(path, &text)], None);
            assert_eq!(found, [format!("{path}:3: {sections}")], "{text}");
        }
        let deeper = good.replace("Why.", "Why.\n\n### A part of it\n\nMore.");
        assert_eq!(
            messages(&[(path, &deeper)], None),
            [format!(
                "{path}:7: an ADR has no heading but its title and its four sections (DOC-10)"
            )]
        );
        let fenced = good.replace("What.", "What.\n\n```\n## Not a heading\n```");
        assert!(messages(&[(path, &fenced)], None).is_empty());
        let blanks = good.replace("## Context", "## Context  ");
        assert!(messages(&[(path, &blanks)], None).is_empty());
    }

    #[test]
    fn doc_10_an_adr_s_status_is_accepted_or_names_a_later_adr_that_supersedes_it() {
        let status = "an ADR's status is one line, `Accepted.` or `Superseded by ADR-NNNN.`, \
                      which names an ADR that exists with a higher number (DOC-10)";
        let later = adr("0003", "Accepted.");
        let earlier = adr("0001", "Accepted.");
        let at = |status: &str| {
            messages(
                &[
                    ("docs/adr/0001-one.md", &earlier),
                    ("docs/adr/0002-two.md", &adr("0002", status)),
                    ("docs/adr/0003-three.md", &later),
                ],
                None,
            )
        };
        assert!(at("Accepted.").is_empty());
        assert!(at("Superseded by ADR-0003.").is_empty());
        for written in [
            "Superseded by ADR-0001.",
            "Superseded by ADR-0004.",
            "Superseded by ADR-0002.",
            "Superseded by ADR-003.",
            "Superseded by ADR-0003",
            "Accepted",
            "Proposed.",
            "Accepted.\nSuperseded by ADR-0003.",
            "",
        ] {
            assert_eq!(
                at(written),
                [format!(
                    "docs/adr/0002-two.md:{}: {status}",
                    if written.is_empty() { 1 } else { 17 }
                )],
                "{written:?}"
            );
        }
    }

    #[test]
    fn doc_10_an_adr_that_the_newest_final_release_holds_changes_only_its_status() {
        let path = "docs/adr/0001-one.md";
        let accepted = adr("0001", "Accepted.");
        let superseded = adr("0001", "Superseded by ADR-0002.");
        let successor = ("docs/adr/0002-two.md", adr("0002", "Accepted."));
        let released = release(&[(path, &accepted)]);
        let changed = accepted.replace("What.", "Something else.");
        let checked = |text: &str, released: &Released| {
            messages(&[(path, text), (successor.0, &successor.1)], Some(released))
        };

        assert!(checked(&accepted, &released).is_empty());
        assert!(checked(&superseded, &released).is_empty());
        assert_eq!(
            checked(&changed, &released),
            [format!(
                "{path}:9: the ADR differs here from what v1.0.0 holds: an ADR that a final \
                 release holds changes only its status (DOC-10)"
            )]
        );
        let superseded_then = release(&[(path, &superseded)]);
        assert_eq!(
            checked(&accepted, &superseded_then),
            [format!(
                "{path}:17: v1.0.0 holds the ADR as superseded, `Superseded by ADR-0002.`: that \
                 status changes no more (DOC-10)"
            )]
        );
        // A status heading in a code block is no heading, and one with blanks after it is.
        let fenced = accepted.replace("Why.", "Why.\n\n```\n## Status\n```");
        let fenced_then = release(&[(path, &fenced)]);
        let changed_after = fenced.replace("What.", "Something else.");
        let found = checked(&changed_after, &fenced_then);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains(":13: the ADR differs here"), "{found:?}");
        assert!(checked(&accepted.replace("## Status", "## Status  "), &released).is_empty());
        // An ADR that the release doesn't hold is no finding, and one that it holds is one
        // that the repository keeps at its path.
        assert!(messages(&[(path, &changed)], Some(&release(&[]))).is_empty());
        let renamed = "docs/adr/0001-another-name.md";
        assert_eq!(
            messages(
                &[(renamed, &accepted), (successor.0, &successor.1)],
                Some(&released)
            ),
            [format!(
                "{path}:1: v1.0.0 holds this ADR, which the repository lacks: an ADR that a \
                 final release holds is neither deleted nor renamed (DOC-10)"
            )]
        );
    }

    #[test]
    fn doc_10_two_adrs_of_one_number_are_reported_at_the_one_no_release_holds() {
        let released_path = "docs/adr/0263-the-first.md";
        let new_path = "docs/adr/0263-a-second.md";
        let text = adr("0263", "Accepted.");
        // The catalog reads the released file second, so it reports the number defined twice
        // there, which the check leaves out.
        let files = catalog::tests::fixture_with(&[
            (new_path, text.clone().leak()),
            (released_path, text.clone().leak()),
        ]);
        let repo = Repo::of(&files);
        let catalog = Catalog::read(&repo);
        assert_eq!(catalog.findings()[0].path, released_path);
        let held = release(&[(released_path, &text)]);
        let found: Vec<String> = super::super::check(&repo, &catalog, Some(&held))
            .findings
            .iter()
            .filter(|finding| finding.path.starts_with(ADRS))
            .map(|finding| format!("{}:{}", finding.path, finding.message))
            .collect();

        assert_eq!(
            found,
            [format!(
                "{new_path}:another file of docs/adr/ holds ADR-0263: a new decision takes the \
                 number after the highest (DOC-10)"
            )]
        );
        // Without a release, each file of the number is reported.
        assert_eq!(
            check(&repo, &catalog, None)
                .iter()
                .filter(|finding| finding.message.starts_with("another file"))
                .count(),
            2
        );
    }

    #[test]
    fn doc_10_an_adr_as_the_release_holds_it_gets_no_finding_of_another_check_of_check_docs() {
        let path = "docs/adr/0001-one.md";
        let citing: &'static str = adr("0001", "Accepted.")
            .replace("Why.", "Why: STYLE-09 and [a](gone.md).")
            .leak();
        let files = catalog::tests::fixture_with(&[(path, citing)]);
        let repo = Repo::of(&files);
        let catalog = Catalog::read(&repo);
        let found = |released: Option<&Released>| -> Vec<String> {
            super::super::check(&repo, &catalog, released)
                .findings
                .iter()
                .filter(|finding| finding.path == path)
                .map(|finding| finding.message.clone())
                .collect()
        };

        let unreleased = found(None);
        assert!(
            unreleased
                .iter()
                .any(|message| message.contains("STYLE-09")),
            "{unreleased:?}"
        );
        assert!(
            unreleased.iter().any(|message| message.contains("gone.md")),
            "{unreleased:?}"
        );
        let held = release(&[(path, citing)]);
        assert!(found(Some(&held)).is_empty());
        assert_eq!(frozen(&repo, Some(&held)).len(), 1);
        // An ADR that the release holds is frozen by its path, also once its text differs, which
        // the check of the ADRs reports alone.
        let other = release(&[(path, "# ADR-0001: Another\n")]);
        assert_eq!(frozen(&repo, Some(&other)).len(), 1);
        let differs = found(Some(&other));
        assert_eq!(differs.len(), 1, "{differs:?}");
        assert!(
            differs[0].starts_with("the ADR differs here"),
            "{differs:?}"
        );
        assert!(frozen(&repo, Some(&release(&[("docs/adr/0002-gone.md", "")]))).is_empty());
    }

    #[test]
    fn doc_06_a_glossary_word_that_only_a_frozen_adr_uses_is_used() {
        let path = "docs/adr/0001-one.md";
        let text: &'static str = adr("0001", "Accepted.").replace("Why.", "Why: CI.").leak();
        let repo = Repo::of(&catalog::tests::fixture_with(&[(path, text)]));
        let catalog = Catalog::read(&repo);
        let unused = |released: Option<&Released>| {
            super::super::check(&repo, &catalog, released)
                .findings
                .iter()
                .any(|finding| finding.message.starts_with("the glossary lists CI"))
        };

        assert!(!unused(None));
        assert!(!unused(Some(&release(&[(path, text)]))));
    }

    #[test]
    fn doc_10_a_copy_reads_which_adrs_the_release_holds_and_compares_none() {
        let path = "docs/adr/0001-one.md";
        let accepted = adr("0001", "Accepted.");
        let changed = accepted.replace("What.", "Something else.");
        let mut copied = release(&[(path, &accepted), ("docs/adr/0002-removed.md", "")]);
        copied.compared = false;

        assert!(messages(&[(path, &changed)], Some(&copied)).is_empty());
        assert_eq!(
            frozen(&Repo::of(&[(path, &changed)]), Some(&copied)),
            BTreeSet::from([path.to_owned()])
        );
        copied.compared = true;
        assert_eq!(messages(&[(path, &changed)], Some(&copied)).len(), 2);
    }

    #[test]
    fn doc_10_the_adrs_of_the_newest_final_release_come_from_its_tag() {
        // A repository of its own, under target/, which the build already ignores.
        let directory = "target/check-docs-adrs-test";
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(directory);
        repo::empty_directory(directory).unwrap();
        repo::empty_directory(&format!("{directory}/docs/adr")).unwrap();
        let run = |args: &[&str]| {
            let identity = ["-c", "user.name=test", "-c", "user.email=test@example.com"];
            git(&root, &[&identity[..], args].concat(), None).unwrap();
        };
        let write = |name: &str, text: &str| {
            repo::write(&format!("{directory}/docs/adr/{name}"), text).unwrap();
            run(&["add", "."]);
        };
        run(&["init", "--quiet"]);
        write("0004-four.md", "# ADR-0004: Four\n");
        run(&["commit", "--quiet", "-m", "an older release"]);
        run(&["tag", "v1.9.0"]);
        run(&["rm", "--quiet", "docs/adr/0004-four.md"]);
        write("0001-one.md", "# ADR-0001: One\n\nAn é, and a line\n");
        write("0002-two.md", "");
        run(&["commit", "--quiet", "-m", "first"]);
        run(&["tag", "v1.10.0"]);
        write("0003-three.md", "# ADR-0003: Three\n");
        run(&["commit", "--quiet", "-m", "second"]);
        run(&["tag", "v2.0.0-rc.1"]);

        let released = released(&root).unwrap().unwrap();

        // v1.10.0 comes after v1.9.0 by semantic versioning, before it by the text's order, and a
        // prerelease doesn't count.
        assert_eq!(released.tag, "v1.10.0");
        let files: Vec<(&str, &str)> = released
            .files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        assert_eq!(
            files,
            [
                (
                    "docs/adr/0001-one.md",
                    "# ADR-0001: One\n\nAn é, and a line\n"
                ),
                ("docs/adr/0002-two.md", ""),
            ]
        );
    }
}
