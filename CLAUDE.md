# Agent Guidelines

This file defines instructions for project agents. Only a human may modify it unless instructed otherwise. Agents MUST follow these instructions.


## Build

```bash
# Build the project
cargo build

# Run the test suite
cargo test --workspace && ./scripts/build.sh --lit

# Run the linters
cargo fmt --all && cargo clippy --workspace
```


## Conversation Style

- Keep messages concise without omitting important details. Use ASD-STE100 Simplified Technical English.
- End every message with a 1-2 sentence TL;DR that summarizes the key points.
- Do not use em dashes. Use commas, semicolons, or parentheses instead. This applies to all writing: messages, commit messages, PR descriptions, and comments.


## Code Quality

- Read files in full before making any changes, do not rely on partial information.
- Keep changes small and implement only what was requested. Make code self-explanatory.
- Avoid comments except for genuinely complex code. Use brief skimming comments to separate every logical group, so functions read as outlines.
- Code is always the source of truth; you may look at the (book) documentation but always verify in the source code itself before implementing, reporting findings, etc..; in other words never assume
- Define Rust structs, enums, and related items first, in logical order. Follow each with its `impl` block in the same order.
- Prefer module-level functions over functions nested inside functions, unless nesting genuinely improves readability.
- Use inline snapshots: `insta::assert_snapshot!(result, @r"");`, not `insta::assert_snapshot!(result);`.
- Avoid fully qualified paths such as `plc_source::source_location::SourceLocation` unless name clashes require them.
- Do not reference external plans, phases, tickets, or roadmap items in source code, doc comments, or tests. Describe the current behavior directly instead.
- New integration tests must be written in lit


## Documentation

- The book in `book/` has two parts: `book/user/` explains how to use the compiler, `book/technical/` explains how it works inside. Code and book MUST stay in sync: a change that makes a page outdated MUST update that page in the same change, in the style of the pages around it.
- Before opening a PR, check the diff against the book with the `doc-sync` skill.


## Error Codes

- Every error code has an explanation in `compiler/plc_diagnostics/src/diagnostics/error_codes/E<nnn>.md`. `plc explain` prints the file as plain text and the book shows it as a page.
- Before writing or changing an explanation, read every place that emits the code. The explanation states the rule in general terms and MUST hold for all of them.
- Use this format:
    ````markdown
    # <Name of the problem>

    <What is the issue? One sentence.>

    <Why is it a problem? Optional.>

    <When is it reported? Optional.>

    ## Example

    ```iecst
    <smallest complete program>   // error: <the issue in this example>
    ```

    ## Fix

    <Optional sentence.>

    ```diff
    <changed lines of the example>
    ```
    ````
- Title: the name of the problem in sentence case, without the code.
- Description: at most three short paragraphs.
    - The first is one sentence in active voice that states the broken rule about the thing the user wrote, for example "A `CONSTANT` variable cannot get a new value after its declaration." Do not open with "This error occurs when".
    - Add the second (why, with one concrete value) and the third (when, with one case that is reported and one that is not) only if the reader cannot see it in the code.
- Example: one `iecst` block. Mark every reported line with a trailing `// error: <issue>` in your own words, about five words, not the compiler's message. Use `// warning:` or `// info:` if that is the default severity of the code.
- Fix: a `diff` block with only the changed lines of the example and little context. Every line starts with `- `, `+ `, or two spaces, followed by the source line with its indentation. A second fix gets its own sentence and block.
- A code with several causes has one `## <Cause>` per cause, each with `### Example` and `### Fix`.
- A code without source code (a diagram, the command line, an internal error) omits the example or shows it as a `text`, `sh`, or `xml` block, and gives the fix as prose.
- A code that only adds a note to another code has a description that links to it, and nothing else. A code that nothing emits has the description "The compiler does not emit this code."
- Keep lines within 100 columns. Refer to another code as `[E126](E126.md)`.
- Compile every example and every fix with `plc --check`: the example MUST report the code on each marked line and nowhere else, the fix MUST NOT report it.


## Git(Hub)

- Use conventional commits: `<type>(<scope>): <description>`. Keep titles under 72 characters.
- PR descriptions are for humans. They orient the reviewer: after reading, the reviewer must know the problem and the solution before they open the diff. Keep each part to 1-3 sentences and use:
    ```
    Problem: <what breaks or is missing, with the observable effect>

    Solution: <the approach, not the file-by-file details>

    Refs: PRG-<JIRA Ticket ID>   (omit if unknown)
    ```
- Do not enumerate affected functions or files in the description; the diff shows them.
- Use the same `Problem:`/`Solution:` format for commit bodies, and only when the change needs explanation beyond its title.
- Before committing or opening a PR, run `cargo test --workspace`, `./scripts/build.sh --lit`, `cargo fmt --all`, and `cargo clippy --workspace`. Fix all failures first.
- Always open GitHub PRs as a draft

