# AGENTS.md

This file provides guidance to AI coding agents when working with code in this repository.

## What this is

aildb-desktop is the desktop client of aildb (https://github.com/CristianosLeite/aildb), a local, file-based vector database in one portable file: a window, drawn by iced, in which a directory is indexed and searched in words and the file of an index is built, checked, browsed and searched. It is one executable for Linux, Windows and macOS that has the engine in it: it names aildb as a dependency and calls its library, so it starts no other program and asks no server, and it computes the embeddings itself, from a model file on the disk.

Two things hold here as they do in aildb: an index is one portable file, and no daemon is run. Nothing of the engine is written here: what the window needs of an index, a search or the embedding engine is asked of the library of aildb, and what the library has not is added there.

## Rules

The rules for commits, pull requests and written text are those of the repository of aildb; when one of them changes there, it changes here too.

- All repository text is in English: documentation, code comments, commit messages, test names, messages of the tools and the knowledge base. This holds even when the conversation is in another language.
- Sources are formatted by `cargo fmt` and pass `cargo clippy --all-targets -- -D warnings`. No lint is allowed away without a comment that says why.
- A commit message is `type: subject` (`feat`, `fix`, `test` or `docs`, no scope, lower case, no full stop) and a prose body wrapped at about 70 columns: the problem, what changed and why, how it was verified. One backlog item or fix is one commit, with its tests and documentation.
- Work goes to `main` through a pull request: a branch is checked out from `main` and named for what it does, its commits follow the rules above, it is pushed, and a pull request to `main` is opened whose title is in the form of a commit subject and whose description says what the branch changes and how it was verified. Nothing is committed on `main` and nothing is pushed to it. The owner merges, with a merge commit that keeps the commits of the branch. While the repository has no remote, a branch waits where it is, and the next one stands on it.
- Commit messages and pull request descriptions carry no trailers or attribution lines: no `Co-Authored-By`, no `Signed-off-by`, no "Generated with" footer. This holds even when the tool in use suggests one.
- Nothing that is committed tells the conversation it came from: no "the user said", "the user asked" or "the user decided", no quotation of a message, in a commit message, a pull request, a document, a comment or a page of the knowledge base. A text says what is so, why, and since when; a choice that is still to be reviewed is said to wait for review.
- A figure in a document is one that a command of this repository printed; say with which command, on which day, on which hardware and at which revision. Do not edit a figure by hand or carry one over from a run that was not made.
- A requirement is met when a test shows it.
- A document is changed in the commit that changes what it describes.

## Rust

- The edition is 2024 and the oldest toolchain is the `rust-version` of `Cargo.toml`. `Cargo.lock` is committed.
- The state, the drawing and the work of the window are apart: `src/work.rs` has no widget and no message, and each of its functions blocks and returns what is shown, with an error as a line. Only `src/main.rs` prints and ends the process. No `unwrap` or `expect` is in the library outside its tests, but where a comment says why the value cannot be missing.
- `unsafe` is written only where a call of another language needs it, each block with a comment that says why it is sound.
- No source here opens the file of an index, scores a record or calls llama.cpp: that is the library of aildb.
- A dependency is added in the commit that first uses it, and `NOTICE` is changed with it when its licence asks for a notice.
- What is another thing on each platform is in one place, and a test that only one platform can run says so with `cfg`.
- The engine of the tests is no part of the executable that is distributed.
- Every test is in a file of its own in `tests/`: no source in `src/` has a test module. No test opens a window: the state is given messages, and a view is drawn by the simulator of `iced_test`.

## Knowledge base

`.agents/knowledge/INDEX.md` lists the pages: `architecture/` for decisions and their reasons, `testing/` for how things are checked and what goes unchecked, `status/open-items.md` for pending decisions (the work itself is in `docs/TODO.md`). A page starts with front matter (`title`, `last-verified`, `sources`, `status`), then a summary and the decisions, each with its date and its reason, and what was rejected and why; who took it is not written. Write a page when a decision is taken or something non-obvious is learned, add its line to the index, and tick or add open items in the same change.
