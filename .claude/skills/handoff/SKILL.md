---
name: handoff
description: Ends a working session so the next one, on any machine, starts from the repository and its issues alone. Writes each fact the session learned into its home (DOC-07), removes what the session's changes made untrue, brings the issues up to date, commits once `just checks` passes, then pushes `main` and watches its CI run. Use it before the last commit of every session, and whenever the owner asks to wrap up.
---

# Handoff

A session ends with every fact it learned in its home, and nothing it changed contradicted anywhere else. DOC-07 lists the homes; read it before step 1, and apply it as written.

1. **List what the session learned or decided:** rule changes, behaviors, designs, decisions, open questions, built code that doesn't follow a rule yet, proposals, and lessons about the codebase. Include what was only said in conversation, such as a decision the owner made.
2. **Write each into its home.** Rewrite the surrounding text so it reads as one description (DOC-01). A decision goes into the rules and specs it settles, and its record into a new architecture decision record (ADR), as DOC-10 says; never into an issue alone.
   - A lesson about the codebase goes into the repository, in its home under DOC-07: usually a doc comment or an inline comment where the code is, a rule, or `CLAUDE.md` for a working rule of sessions. A session's memory stays on one machine, so it never holds the only copy.
   - The reasons and the evidence go into the commit message.
3. **Remove what became untrue.** For each name, ID, setting or behavior the session changed, search the documents and comments for other statements about it, and rewrite or delete each one the change made untrue. Delete any count or status that a tool reports.
4. **Bring the issues up to date.** Open one for built code that doesn't follow a rule yet, for each defect that the session found and leaves unfixed, for each proposal that waits, and for the other work that the session leaves unfinished, with what the next session needs to take it up. Write into its issue what the session settled of a decision that stays open, and what waits on the owner. Close each issue that the session resolved.
5. **Run `just checks`,** or, after a change of documents alone, `just check-docs`, fix what fails, and commit.
   A change of documents alone runs `just check-parts` too, which fails, as ARCH-07's Check says, on a line that cites a behavior, a rule or an ADR, or links to a file or a heading, that a removal deletes, such as a guide's line naming a part's behavior, which `check-docs` passes. <!-- part: removal -->
6. **Push `main`,** as CLAUDE.md allows, and watch the CI run to its end, which runs every check of `just ci`. A run that fails is fixed, committed and pushed in the same session when the fix is clear; otherwise the report says what failed.
7. **Report to the owner:** what the session changed, what comes next, what waits on them, and how the CI run ended.
