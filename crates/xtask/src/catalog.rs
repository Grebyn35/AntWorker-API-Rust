//! The IDs the documentation defines, and the CI checks the rules name.

use std::collections::{BTreeMap, BTreeSet};

use crate::{
    Finding,
    repo::{File, Repo},
    text,
};

/// A behavior a module's spec defines, with where it is defined.
#[derive(Debug, PartialEq, Eq)]
pub struct Behavior {
    /// Its ID, such as `AUTH-001`.
    pub id: String,
    /// The spec that defines it.
    pub path: String,
    /// The line of its row in the spec.
    pub line: usize,
}

/// A CI check that a rule names as `ci: <check>`, with where the rule names it.
#[derive(Debug, PartialEq, Eq)]
pub struct NamedCheck {
    /// The check's name, such as `check-docs`.
    pub name: String,
    /// The standards file that names it.
    pub path: String,
    /// The line that names it.
    pub line: usize,
}

/// The IDs the documentation defines: rule IDs in the headings of `docs/standards/`, behavior IDs
/// in the first column of the tables in `docs/spec/`, and the ID of each architecture decision
/// record (ADR) in the first line of its file in `docs/adr/`.
#[derive(Debug, Default)]
pub struct Catalog {
    defined: BTreeSet<String>,
    prefixes: BTreeSet<String>,
    behaviors: BTreeMap<String, Vec<Behavior>>,
    named_checks: Vec<NamedCheck>,
    findings: Vec<Finding>,
}

impl Catalog {
    /// The IDs that `repo` defines. Module prefixes come from the specs and from the module
    /// table in `docs/architecture.md`, so an ID of a module without a spec is still read as an
    /// ID.
    pub fn read(repo: &Repo) -> Self {
        let mut catalog = Self::default();
        for file in repo.files() {
            if document_in(&file.path, "docs/standards/").is_some() {
                catalog.read_rules(file);
            } else if let Some(module) = document_in(&file.path, "docs/spec/") {
                catalog.read_behaviors(file, module);
            } else if document_in(&file.path, ADRS).is_some()
                && let Some(token) = file.text.lines().next().and_then(adr_heading)
            {
                catalog.define_id(&token.id(), &file.path, 1);
            }
        }
        if let Some(architecture) = repo.file("docs/architecture.md") {
            catalog.prefixes.extend(modules(&architecture.text));
        }
        catalog
    }

    /// Whether `prefix` starts the IDs of rules, or of a module's behaviors.
    pub fn knows_prefix(&self, prefix: &str) -> bool {
        self.prefixes.contains(prefix)
    }

    /// Whether a token of `prefix`, such as `ADR-0001`, is an ID that a document may cite: an
    /// ADR's, in a repository without an ADR too, or a rule's or a behavior's.
    pub fn cites(&self, prefix: &str) -> bool {
        prefix == ADR || self.knows_prefix(prefix)
    }

    /// Whether the documentation defines `id`.
    pub fn defines(&self, id: &str) -> bool {
        self.defined.contains(id)
    }

    /// Each module's behaviors, by ID prefix, in the order its spec lists them.
    pub fn behaviors(&self) -> &BTreeMap<String, Vec<Behavior>> {
        &self.behaviors
    }

    /// The CI checks the rules name.
    pub fn named_checks(&self) -> &[NamedCheck] {
        &self.named_checks
    }

    /// Problems in how the IDs are defined: an ID defined twice, a behavior in the spec of
    /// another module, a spec's line of retired IDs that isn't the first line of text of its
    /// Behaviors or follows another, a behavior that takes a number its spec retired, or a number
    /// below its spec's highest that is neither a behavior nor retired.
    pub fn findings(&self) -> &[Finding] {
        &self.findings
    }

    fn read_rules(&mut self, file: &File) {
        for (index, line) in file.text.lines().enumerate() {
            if let Some(token) = rule_heading(line) {
                self.define(token.prefix, &token.id(), &file.path, index + 1);
            }
            for (start, _) in line.match_indices("ci: ") {
                let name: String = line[start + 4..]
                    .chars()
                    .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
                    .collect();
                if !name.is_empty() {
                    self.named_checks.push(NamedCheck {
                        name,
                        path: file.path.clone(),
                        line: index + 1,
                    });
                }
            }
        }
    }

    fn read_behaviors(&mut self, file: &File, module: &str) {
        let expected = module.to_uppercase();
        self.prefixes.insert(expected.clone());
        let mut numbers = BTreeMap::new();
        let mut retired = BTreeMap::new();
        // Whether the line at hand is in the spec's Behaviors, and the first there with text.
        let (mut behaviors, mut top) = (false, false);
        for (index, line) in file.text.lines().enumerate() {
            if let Some(heading) = line.strip_prefix("## ") {
                (behaviors, top) = (heading == "Behaviors", true);
                continue;
            }
            let first = behaviors && top && !line.trim().is_empty();
            top &= line.trim().is_empty();
            if let Some(listed) = retired_numbers(line) {
                if !first || !retired.is_empty() {
                    self.findings.push(Finding::new(
                        &file.path,
                        index + 1,
                        "a spec names its retired IDs in one line, the first of its Behaviors (DOC-08)",
                    ));
                }
                retired.extend(listed.into_iter().map(|number| (number, index + 1)));
                continue;
            }
            let Some(token) = behavior_row(line) else {
                continue;
            };
            let id = token.id();
            if token.prefix != expected {
                self.findings.push(Finding::new(
                    &file.path,
                    index + 1,
                    format!("{id} is in the spec of `{module}`, whose IDs start with {expected}- (DOC-08)"),
                ));
            }
            if let (true, Ok(number)) = (token.prefix == expected, token.number.parse::<u32>()) {
                numbers.insert(number, index + 1);
            }
            if self.define(token.prefix, &id, &file.path, index + 1) {
                self.behaviors
                    .entry(token.prefix.to_owned())
                    .or_default()
                    .push(Behavior {
                        id,
                        path: file.path.clone(),
                        line: index + 1,
                    });
            }
        }
        self.check_numbers(file, &expected, &numbers, &retired);
    }

    /// DOC-08: no behavior of the spec at `file` takes a number it retired, and every number
    /// from 1 to the highest it names, `numbers` of its behaviors and `retired`, each with its
    /// line, is one or the other, so a deleted behavior's number is retired rather than taken
    /// again.
    fn check_numbers(
        &mut self,
        file: &File,
        prefix: &str,
        numbers: &BTreeMap<u32, usize>,
        retired: &BTreeMap<u32, usize>,
    ) {
        for (number, line) in numbers {
            if retired.contains_key(number) {
                self.findings.push(Finding::new(
                    &file.path,
                    *line,
                    format!("{prefix}-{number:03} is retired, so no behavior takes it (DOC-08)"),
                ));
            }
        }
        let highest = numbers.keys().chain(retired.keys()).max().copied();
        for number in 1..=highest.unwrap_or(0) {
            if !numbers.contains_key(&number) && !retired.contains_key(&number) {
                self.findings.push(Finding::new(
                    &file.path,
                    1,
                    format!(
                        "{prefix}-{number:03} is neither a behavior of the spec nor retired, below \
                         its highest number (DOC-08)"
                    ),
                ));
            }
        }
    }

    /// Records `id`, of `prefix`, as defined at `line` of `path`, and reports whether it was new.
    fn define(&mut self, prefix: &str, id: &str, path: &str, line: usize) -> bool {
        self.prefixes.insert(prefix.to_owned());
        self.define_id(id, path, line)
    }

    /// Records `id` as defined at `line` of `path`, and reports whether it was new.
    fn define_id(&mut self, id: &str, path: &str, line: usize) -> bool {
        let new = self.defined.insert(id.to_owned());
        if !new {
            self.findings.push(Finding::new(
                path,
                line,
                format!("{id} is defined more than once (DOC-12)"),
            ));
        }
        new
    }
}

/// The directory of the ADRs.
pub const ADRS: &str = "docs/adr/";

/// The prefix of an ADR's ID.
pub const ADR: &str = "ADR";

/// The ID of the ADR whose heading `line`, the first line of a file of `docs/adr/`, is: `# `,
/// then the ID, `ADR-` and a number of four digits, then `:`.
pub fn adr_heading(line: &str) -> Option<text::Token<'_>> {
    let token = text::id_tokens(line.strip_prefix("# ")?)
        .into_iter()
        .next()?;
    (token.column == 0
        && token.prefix == ADR
        && token.number.len() == 4
        && line[2 + ADR.len() + 5..].starts_with(':'))
    .then_some(token)
}

/// The ID of the rule whose heading `line`, a line of a file of `docs/standards/`, is: `### `,
/// then the ID, with a number of two digits.
pub fn rule_heading(line: &str) -> Option<text::Token<'_>> {
    let token = text::id_tokens(line.strip_prefix("### ")?)
        .into_iter()
        .next()?;
    (token.column == 0 && token.number.len() == 2).then_some(token)
}

/// The ID of the behavior whose row `line`, a line of a spec, is: a table's row whose first cell
/// holds the ID alone, with a number of three digits.
pub fn behavior_row(line: &str) -> Option<text::Token<'_>> {
    let cell = line.strip_prefix('|')?.split('|').next()?.trim();
    let token = text::id_tokens(cell).into_iter().next()?;
    (token.column == 0
        && token.prefix.len() + 1 + token.number.len() == cell.len()
        && token.number.len() == 3)
        .then_some(token)
}

/// The numbers that a spec's line of retired IDs names, such as `IDs 014 and 015 are retired.`,
/// or `None` for any other line.
pub fn retired_numbers(line: &str) -> Option<Vec<u32>> {
    let listed = line
        .strip_prefix("IDs ")
        .or_else(|| line.strip_prefix("ID "))?
        .strip_suffix(" retired.")?;
    Some(
        listed
            .split(|character: char| !character.is_ascii_digit())
            .filter(|digits| digits.len() == 3)
            .filter_map(|digits| digits.parse().ok())
            .collect(),
    )
}

/// The name of a Markdown file directly inside `directory`, other than its README.
pub fn document_in<'a>(path: &'a str, directory: &str) -> Option<&'a str> {
    path.strip_prefix(directory)?
        .strip_suffix(".md")
        .filter(|name| *name != "README" && !name.contains('/'))
}

/// The module names in the table under "What each module owns" in `docs/architecture.md`, in
/// capitals: the prefixes of their behavior IDs.
fn modules(architecture: &str) -> Vec<String> {
    architecture
        .lines()
        .skip_while(|line| *line != "### What each module owns")
        .skip(1)
        .take_while(|line| !line.starts_with('#'))
        .filter_map(|line| line.strip_prefix("| `")?.split('`').next())
        .filter(|name| {
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
        })
        .map(str::to_uppercase)
        .collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A repository whose documents keep their formats, with two rule files, one spec and the
    /// module table, for the checks' tests.
    pub fn fixture() -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "docs/standards/README.md",
                "# Standards\n\n## Files\n\n| Prefix | File |\n|---|---|\n\
                 | `STYLE` | [style.md](style.md) |\n| `DOC` | [docs.md](docs.md) |\n\n\
                 ## Rule format\n\n| Check | Meaning |\n|---|---|\n\
                 | `compiler` | It doesn't compile |\n| `ci: <task>` | A task fails |\n\
                 | `review` | A reviewer checks it |\n",
            ),
            (
                "docs/standards/style.md",
                "# Style\n\n### STYLE-01 A rule\nThe statement.\n- Why: a reason.\n- Check: `ci: check-style`.\n",
            ),
            (
                "docs/standards/docs.md",
                "# Docs\n\n### DOC-14 The tracker\nIts sections:\n\
                 1. **Current work.** The next step.\n2. **Decisions.** The index.\n\
                 - Why: a reason.\n- Check: `review`.\n",
            ),
            (
                "docs/spec/README.md",
                "# Module specs\n\n## Sections\n\n1. **Purpose.** Why it exists.\n\
                 2. **Routes.** Only in a spec whose module serves routes.\n\
                 3. **Behaviors.** What it guarantees.\n\n\
                 ## Specs\n\n| Module | Spec |\n|---|---|\n| `widgets` | [widgets.md](widgets.md) |\n",
            ),
            (
                "docs/spec/widgets.md",
                "# Spec\n\n## Purpose\n\nWidgets.\n\n## Behaviors\n\n\
                 | ID | Behavior | Rules | Test prefix |\n|---|---|---|---|\n\
                 | WIDGETS-001 | One | STYLE-01 | `widgets_001_` |\n\
                 | WIDGETS-002 | Two | STYLE-01 | `widgets_002_` |\n",
            ),
            (
                "docs/architecture.md",
                "### What each module owns\n\n| Module | Owns |\n|---|---|\n| `widgets` | widgets |\n| `gadgets` | none |\n\n## Glossary\n\nThe documents assume a developer knows these acronyms: CI and ID. These names are written in capitals, and aren't acronyms to spell out: SHA.\n\nA commit's SHA names it.\n",
            ),
        ]
    }

    /// The fixture, with each of `changes` replacing the file at its path, or added.
    pub fn fixture_with(
        changes: &[(&'static str, &'static str)],
    ) -> Vec<(&'static str, &'static str)> {
        let mut files = fixture();
        for change in changes {
            match files.iter_mut().find(|file| file.0 == change.0) {
                Some(file) => *file = *change,
                None => files.push(*change),
            }
        }
        files
    }

    #[test]
    fn doc_12_ids_come_from_rule_headings_and_spec_tables() {
        let catalog = Catalog::read(&Repo::of(&fixture()));

        assert!(catalog.defines("STYLE-01"));
        assert!(catalog.defines("WIDGETS-002"));
        assert!(!catalog.defines("WIDGETS-003"));
        assert!(catalog.knows_prefix("GADGETS"));
        assert!(!catalog.knows_prefix("SHA"));
        let ids: Vec<&str> = catalog.behaviors()["WIDGETS"]
            .iter()
            .map(|behavior| behavior.id.as_str())
            .collect();
        assert_eq!(ids, ["WIDGETS-001", "WIDGETS-002"]);
        assert_eq!(catalog.named_checks()[0].name, "check-style");
        assert!(catalog.findings().is_empty());
    }

    #[test]
    fn doc_12_an_adr_s_id_comes_from_the_first_line_of_its_file() {
        let catalog = Catalog::read(&Repo::of(&fixture_with(&[
            ("docs/adr/0007-seven.md", "# ADR-0007: Seven\n"),
            ("docs/adr/0008-eight.md", "Text.\n# ADR-0008: Eight\n"),
            ("docs/adr/0009-nine.md", "# ADR-0009 Nine\n"),
            ("docs/adr/0010-ten.md", "# ADR-010: Ten\n"),
            ("docs/guides/0011-eleven.md", "# ADR-0011: Eleven\n"),
        ])));

        assert!(catalog.defines("ADR-0007"));
        for id in ["ADR-0008", "ADR-0009", "ADR-010", "ADR-0011"] {
            assert!(!catalog.defines(id), "{id}");
        }
        let without = Catalog::read(&Repo::of(&fixture()));
        assert!(without.cites("ADR") && !without.knows_prefix("ADR"));
    }

    /// The catalog's findings with `spec` as the `gadgets` module's spec.
    fn messages(spec: &'static str) -> Vec<String> {
        let catalog = Catalog::read(&Repo::of(&fixture_with(&[("docs/spec/gadgets.md", spec)])));
        catalog
            .findings()
            .iter()
            .map(|finding| finding.message.clone())
            .collect()
    }

    #[test]
    fn doc_12_an_id_defined_twice_is_reported() {
        assert_eq!(
            messages("| GADGETS-001 | One |\n| GADGETS-001 | Again |\n"),
            ["GADGETS-001 is defined more than once (DOC-12)"]
        );
    }

    #[test]
    fn doc_08_a_retired_number_that_a_behavior_takes_is_reported() {
        assert_eq!(
            messages(
                "## Behaviors\n\nIDs 002 and 003 are retired.\n\n| GADGETS-001 | One |\n| GADGETS-003 | Again |\n"
            ),
            ["GADGETS-003 is retired, so no behavior takes it (DOC-08)"]
        );
    }

    #[test]
    fn doc_08_a_number_below_the_highest_that_is_neither_a_behavior_nor_retired_is_reported() {
        assert_eq!(
            messages(
                "## Behaviors\n\nID 002 is retired.\n\n| GADGETS-001 | One |\n| GADGETS-004 | Four |\n"
            ),
            [
                "GADGETS-003 is neither a behavior of the spec nor retired, below its highest number (DOC-08)"
            ]
        );
        assert!(
            messages(
                "## Behaviors\n\nIDs 002 and 003 are retired.\n\n| GADGETS-001 | One |\n| GADGETS-004 | Four |\n"
            )
            .is_empty()
        );
        assert!(
            messages(
                "## Behaviors\n\nIDs 003 and 004 are retired.\n\n| GADGETS-001 | One |\n| GADGETS-002 | Two |\n"
            )
            .is_empty()
        );
    }

    #[test]
    fn doc_08_a_spec_names_its_retired_ids_in_one_line_at_the_top_of_its_behaviors() {
        let message =
            "a spec names its retired IDs in one line, the first of its Behaviors (DOC-08)";

        let found = [
            messages("## Behaviors\n\nID 002 is retired.\n\n| GADGETS-001 | One |\n"),
            messages("## Behaviors\n\nText.\n\nID 002 is retired.\n\n| GADGETS-001 | One |\n"),
            messages("## Purpose\n\nID 002 is retired.\n\n## Behaviors\n\n| GADGETS-001 | One |\n"),
            messages(
                "## Behaviors\n\nID 002 is retired.\nID 003 is retired.\n\n| GADGETS-001 | One |\n",
            ),
        ];

        assert_eq!(found, [vec![], vec![message], vec![message], vec![message]]);
    }

    #[test]
    fn doc_08_a_behavior_in_another_modules_spec_is_reported() {
        assert_eq!(
            messages("| WIDGETS-009 | Misplaced |\n"),
            ["WIDGETS-009 is in the spec of `gadgets`, whose IDs start with GADGETS- (DOC-08)"]
        );
    }
}
