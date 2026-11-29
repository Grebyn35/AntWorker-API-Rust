//! The architecture decision records (ADRs) keep their format, and one that the newest final
//! release holds keeps its text but its status (DOC-10).
//! - `docs/adr/` holds only ADRs, each in a file named `NNNN-<slug>.md`: four digits, then
//!   lowercase ASCII letters and digits in words joined by `-`. Of two files with one number,
//!   each one that is proposed, as below, is refused, or each of them where neither is.
//! - An ADR's first line is `# ADR-NNNN: `, with the file's number and one space, then its title,
//!   which starts with a character other than whitespace. Outside the blocks that three backticks
//!   fence, the other lines that start with `#`, without the blanks at their end, are
//!   `## Context`, `## Decision`, `## Consequences` and `## Status`, in that order, and no others.
//! - Its status, the lines after its first `## Status` outside those blocks that aren't blank, is
//!   one line: `Proposed.`, `Accepted.`, or `Superseded by ADR-NNNN.`, which names an ADR that
//!   exists with a higher number, and whose own status is `Accepted.` or `Superseded by`.
//! - The newest final release is the tag `v*` of the highest version without a prerelease, by
//!   semantic versioning. Each ADR that it holds, as a file at a path under `docs/adr/`, the
//!   repository holds at the same path, with the same text before that `## Status`, and with the
//!   same status, or, where the release's is `Accepted.`, a status of `Superseded by`. A
//!   repository without a final release, such as one made from the template before its first,
//!   has nothing to keep, nor does an ADR that the release doesn't hold. The release comes from
//!   git's tags, so a checkout needs them: CI's fetches them.
//!
//! An ADR whose status is `Accepted.` or `Superseded by` is one that [`exempt`] returns: no other
//! check of `check-docs` finds anything in it, since it records what held when it was accepted,
//! and the IDs and links that it cites may have gone since (DOC-10). The catalog still reads its
//! first line for its ID, and a link of another document into it still resolves against its
//! headings. Its status is in its file, so a repository made from the template, which holds none
//! of its history, and a copy that a check makes, exempt the same ADRs as the template does.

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

/// The status of an ADR whose text is still reviewed.
const PROPOSED: &str = "Proposed.";

/// The status of an accepted ADR that no later one replaces.
const ACCEPTED: &str = "Accepted.";

/// The start of the status of an ADR that a later one replaces.
const SUPERSEDED: &str = "Superseded by ADR-";

/// The ADRs that the newest final release holds.
pub struct Released {
    /// The release's tag, such as `v1.2.0`.
    pub tag: String,
    /// The text of each ADR that it holds, by its path.
    pub files: BTreeMap<String, String>,
}

/// Runs `check-docs`, with the ADRs that the newest final release of the repository holds.
pub fn check_against_release(repo: &Repo, catalog: &Catalog) -> Outcome {
    match released(&copy::root()) {
        Ok(released) => {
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
    Ok(Some(Released { tag, files }))
}

/// Whether the status `written` is an accepted ADR's: `Accepted.`, or `Superseded by` and an ADR.
fn is_accepted(written: &str) -> bool {
    written == ACCEPTED || written.starts_with(SUPERSEDED)
}

/// The paths of the ADRs of `repo` whose status is an accepted ADR's.
pub fn exempt(repo: &Repo) -> BTreeSet<String> {
    repo.files()
        .filter(|file| number(&file.path).is_some() && is_accepted(&status(&file.text).1))
        .map(|file| file.path.clone())
        .collect()
}

/// A finding for each file of `docs/adr/` that breaks the format, and, where `released` holds
/// the ADRs of a final release, for each of those that the repository lacks, or holds with
/// another text before its status, or with a status that DOC-10 doesn't let it change to.
pub fn check(repo: &Repo, catalog: &Catalog, released: Option<&Released>) -> Vec<Finding> {
    let mut findings = Vec::new();
    if let Some(released) = released {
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
    findings.extend(shared_numbers(repo));
    findings.extend(superseded_early(repo));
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
        if let Some(released) = released
            && let Some(release) = released.files.get(path)
        {
            findings.extend(changed(path, &file.text, release, &released.tag));
        }
    }
    findings
}

/// A finding for each of two ADR files with one number that is proposed, or for each of them
/// where none is.
fn shared_numbers(repo: &Repo) -> Vec<Finding> {
    let numbered: Vec<(&str, &str)> = repo
        .paths()
        .filter_map(|path| Some((path, number(path)?)))
        .collect();
    let exempt = exempt(repo);
    let mut findings = Vec::new();
    for (path, number) in &numbered {
        let sharing: Vec<&str> = numbered
            .iter()
            .filter(|(_, its)| its == number)
            .map(|(other, _)| *other)
            .collect();
        let any_proposed = sharing.iter().any(|other| !exempt.contains(*other));
        if sharing.len() > 1 && (!exempt.contains(*path) || !any_proposed) {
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
    findings
}

/// A finding for each ADR whose status names, as the one that supersedes it, an ADR whose own
/// status isn't an accepted ADR's: an ADR is superseded once the ADR that replaces it is accepted.
fn superseded_early(repo: &Repo) -> Vec<Finding> {
    let exempt = exempt(repo);
    let proposed: BTreeSet<&str> = repo
        .paths()
        .filter(|path| !exempt.contains(*path))
        .filter_map(number)
        .collect();
    let mut findings = Vec::new();
    for file in repo.files().filter(|file| number(&file.path).is_some()) {
        let (line, written) = status(&file.text);
        let successor = written
            .strip_prefix(SUPERSEDED)
            .and_then(|rest| rest.strip_suffix('.'));
        if let Some(successor) = successor.filter(|successor| proposed.contains(successor)) {
            findings.push(Finding::new(
                &file.path,
                line,
                format!(
                    "ADR-{successor} isn't accepted: an ADR is superseded once the ADR that \
                     replaces it is accepted (DOC-10)"
                ),
            ));
        }
    }
    findings
}

/// The finding of the ADR at `path`, which holds `text`, where it changed what the release
/// `tag` holds of it, `release`, but a status of `Accepted.` to one of `Superseded by`.
fn changed(path: &str, text: &str, release: &str, tag: &str) -> Option<Finding> {
    if let Some(line) = first_difference(body(release), body(text)) {
        return Some(Finding::new(
            path,
            line,
            format!(
                "the ADR differs here from what {tag} holds: an ADR that a final release holds \
                 changes only its status (DOC-10)"
            ),
        ));
    }
    let (then, now) = (status(release).1, status(text));
    let allowed = now.1 == then || (then == ACCEPTED && now.1.starts_with(SUPERSEDED));
    (!allowed).then(|| {
        Finding::new(
            path,
            now.0,
            format!(
                "{tag} holds the ADR as `{then}`: its status changes only from `Accepted.` to \
                 superseded (DOC-10)"
            ),
        )
    })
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
        .strip_prefix(SUPERSEDED)
        .and_then(|rest| rest.strip_suffix('.'));
    let valid = written == PROPOSED
        || written == ACCEPTED
        || successor.is_some_and(|successor| {
            successor.len() == 4
                && successor > number
                && catalog.defines(&format!("ADR-{successor}"))
        });
    if !valid {
        findings.push(finding(
            line,
            "an ADR's status is one line, `Proposed.`, `Accepted.` or `Superseded by \
             ADR-NNNN.`, which names an ADR that exists with a higher number (DOC-10)"
                .to_owned(),
        ));
    }
    findings
}

/// The index of the line `## Status` of `text`, the first outside the blocks that three
/// backticks fence, with no more after it than blanks, or `None` without one.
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
    fn doc_10_an_adr_s_status_is_proposed_accepted_or_names_a_later_adr_that_supersedes_it() {
        let status = "an ADR's status is one line, `Proposed.`, `Accepted.` or `Superseded by \
                      ADR-NNNN.`, which names an ADR that exists with a higher number (DOC-10)";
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
        assert!(at("Proposed.").is_empty());
        assert!(at("Superseded by ADR-0003.").is_empty());
        for written in [
            "Superseded by ADR-0001.",
            "Superseded by ADR-0004.",
            "Superseded by ADR-0002.",
            "Superseded by ADR-003.",
            "Superseded by ADR-0003",
            "Accepted",
            "Proposed",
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
    fn doc_10_an_adr_is_superseded_once_the_adr_that_replaces_it_is_accepted() {
        let old = adr("0002", "Superseded by ADR-0003.");
        let last = adr("0004", "Accepted.");
        let with = |status: &str| {
            messages(
                &[
                    ("docs/adr/0002-two.md", &old),
                    ("docs/adr/0003-three.md", &adr("0003", status)),
                    ("docs/adr/0004-four.md", &last),
                ],
                None,
            )
        };
        assert_eq!(with("Accepted."), Vec::<String>::new());
        assert_eq!(with("Superseded by ADR-0004."), Vec::<String>::new());
        // A status that is neither is no accepted ADR's, and is refused at its own ADR too.
        assert_eq!(with("Accepted").len(), 2, "{:?}", with("Accepted"));
        assert_eq!(
            with("Proposed."),
            [
                "docs/adr/0002-two.md:17: ADR-0003 isn't accepted: an ADR is superseded once the \
                 ADR that replaces it is accepted (DOC-10)"
            ]
        );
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
                "{path}:17: v1.0.0 holds the ADR as `Superseded by ADR-0002.`: its status \
                 changes only from `Accepted.` to superseded (DOC-10)"
            )]
        );
        assert_eq!(
            checked(&adr("0001", "Proposed."), &released),
            [format!(
                "{path}:17: v1.0.0 holds the ADR as `Accepted.`: its status changes only from \
                 `Accepted.` to superseded (DOC-10)"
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
    fn doc_10_two_adrs_of_one_number_are_reported_at_the_proposed_one() {
        let accepted_path = "docs/adr/0263-the-first.md";
        let proposed_path = "docs/adr/0263-a-second.md";
        // The catalog reads the accepted file second, so it reports the number defined twice
        // there, which the check leaves out.
        let files = catalog::tests::fixture_with(&[
            (proposed_path, adr("0263", "Proposed.").leak()),
            (accepted_path, adr("0263", "Accepted.").leak()),
        ]);
        let repo = Repo::of(&files);
        let catalog = Catalog::read(&repo);
        assert_eq!(catalog.findings()[0].path, accepted_path);
        let found: Vec<String> = super::super::check(&repo, &catalog, None)
            .findings
            .iter()
            .filter(|finding| finding.path.starts_with(ADRS))
            .map(|finding| format!("{}:{}", finding.path, finding.message))
            .collect();

        assert_eq!(
            found,
            [format!(
                "{proposed_path}:another file of docs/adr/ holds ADR-0263: a new decision takes \
                 the number after the highest (DOC-10)"
            )]
        );
        // Where both are accepted, each is reported.
        let both = Repo::of(&[
            (proposed_path, &adr("0263", "Accepted.")),
            (accepted_path, &adr("0263", "Accepted.")),
        ]);
        assert_eq!(
            check(&both, &Catalog::read(&both), None)
                .iter()
                .filter(|finding| finding.message.starts_with("another file"))
                .count(),
            2
        );
    }

    #[test]
    fn doc_10_an_accepted_adr_gets_no_finding_of_another_check_of_check_docs() {
        let path = "docs/adr/0001-one.md";
        let citing = |status: &str| -> &'static str {
            adr("0001", status)
                .replace("Why.", "Why: STYLE-09 and [a](gone.md).")
                .leak()
        };
        let found = |text: &'static str| -> Vec<String> {
            let repo = Repo::of(&catalog::tests::fixture_with(&[(path, text)]));
            super::super::check(&repo, &Catalog::read(&repo), None)
                .findings
                .iter()
                .filter(|finding| finding.path == path)
                .map(|finding| finding.message.clone())
                .collect()
        };

        let proposed = found(citing("Proposed."));
        assert!(
            proposed.iter().any(|message| message.contains("STYLE-09")),
            "{proposed:?}"
        );
        assert!(
            proposed.iter().any(|message| message.contains("gone.md")),
            "{proposed:?}"
        );
        assert!(found(citing("Accepted.")).is_empty());
        let both = Repo::of(&[
            (path, citing("Accepted.")),
            ("docs/adr/0002-two.md", citing("Proposed.")),
            ("docs/adr/0003-three.md", citing("Superseded by ADR-0004.")),
        ]);
        assert_eq!(
            exempt(&both),
            BTreeSet::from([path.to_owned(), "docs/adr/0003-three.md".to_owned()])
        );
    }

    #[test]
    fn doc_06_a_glossary_word_that_only_an_accepted_adr_uses_is_used() {
        let path = "docs/adr/0001-one.md";
        let text: &'static str = adr("0001", "Accepted.").replace("Why.", "Why: CI.").leak();
        let repo = Repo::of(&catalog::tests::fixture_with(&[(path, text)]));
        let catalog = Catalog::read(&repo);

        assert!(
            !super::super::check(&repo, &catalog, None)
                .findings
                .iter()
                .any(|finding| finding.message.starts_with("the glossary lists CI"))
        );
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
