# AGENTS.md

This file provides guidance to AI coding agents when working with code in this repository.

## What this is

aildb-desktop is the desktop client of aildb (https://github.com/nighttware/aildb), a local, file-based vector database in one portable file: a window, drawn by iced, in which a directory is indexed and searched in words and the file of an index is built, checked, browsed and searched. It is one executable for Linux, Windows and macOS that has the engine in it: it names aildb as a dependency and calls its library, so it starts no other program and asks no server, and it computes the embeddings itself, from a model file on the disk.

Two things hold here as they do in aildb: an index is one portable file, and no daemon is run. Nothing of the engine is written here: what the window needs of an index, a search or the embedding engine is asked of the library of aildb, and what the library has not is added there.

## State

The window was written on 2026-12-06 as a part of the executable of aildb, its command `gui`, and was moved here the same day, from the revision `808d5c6` of the engine, so that the engine is a command line, an MCP server and a library, and the window a program of its own that is built, released and installed apart. `Cargo.toml` says the version 0.2.0, which is not released yet: it has the previews of a picture, of the rows of a workbook and of a document of Word, and the engine at a revision of what is to be aildb 0.4.0, which the tag `v0.4.0` is to take the place of before a release. The version 0.1.2 was released on 2026-12-15: the tag `v0.1.2` names the merge `434d302`, which has the engine at its tag `v0.3.2`, and its release has the five installers and the two payloads of CUDA of the workflow, as that of 0.1.1 has, whose tag names the merge `2131228` with the engine at `v0.3.1`, of 2026-12-14, and that of 0.1.0, whose tag `v0.1.0` names the merge of the branch `installer` into `main` on 2026-12-13; to merge, to publish and to give the tag of a release are the owner's. The repository is on GitHub since 2026-12-13, and is https://github.com/nighttware/aildb-desktop since 2026-12-14, when it was transferred with aildb to the organization nighttware; it was `CristianosLeite/aildb-desktop` before, an address that GitHub still redirects and that the installers of the release `v0.1.0` have in them. The website of aildb and of this client, with the installers of a release and the documentation for a person who uses them, is a repository of its own since 2026-12-14, aildb-site (https://github.com/nighttware/aildb-site), served at https://aildb.org: no page of it is here. `docs/TODO.md` has what is left and `docs/BACKLOG.md` what is done. What was chosen by the agent waits for review: `.agents/knowledge/status/open-items.md` lists it.

The engine is named by its address and its tag, `git = "https://github.com/nighttware/aildb"` and a tag: cargo fetches it, and no checkout of aildb is needed beside this repository. Since 2026-12-15 it is named by a revision of what is to be aildb 0.4.0, which has no tag yet: since 2026-12-18 by `64a8764`, the head of the branch `audio-and-video` of aildb, which reads recordings and videos and waits in the pull request 69 of that repository, and before by `b7be52b` and by `6b4755c`, of the branches that it stands on. The tag `v0.4.0` takes its place when it is given. The tag was `v0.3.2` from 2026-12-15, the day it was given, which names the merge `c4056b3` of the branch `version-0.3.2` of aildb; while that branch was written the engine was named by a revision of it, `839021f` at the last. The tag `v0.3.1` was named from 2026-12-14 and `v0.3.0` from 2026-12-13. A change of the engine reaches the window when the tag that `Cargo.toml` names is another.

The installer, `aildb-installer`, is the package of `installer/`, a member of this workspace since 2026-12-13: it puts the window and the command `aildb` on a machine, in a variant that was compiled for its graphics card, and has no engine in it. It was run on Linux alone.

The documents the code follows, each changed in the commit that changes what it describes:

- `docs/desktop.md`: the window: how it is started, the targets and `gui.json`, the five views, the engine in it and the command `aildb` that the MCP view names, how it is built, what was checked.
- `docs/install.md`: the installer: its window and the licences that are agreed to, the MCP server, the payload and its variants, the model, where things go on Linux, macOS and Windows, the manifest and the removal, `--silent`, how the installers of a release are built, what was checked.

How it is built and tested:

- `make` is `cargo build --release`, which writes `target/release/aildb-desktop`. It compiles the library of aildb, which cargo fetches, and with it llama.cpp, which the crate `llama-cpp-2` compiles from its sources: a build needs CMake, a C++ compiler and libclang. The engine of speech of aildb, whisper.cpp, and its decoders of video, OpenH264 and the decoder of VP9 of libvpx, are compiled with it, by a C and a C++ compiler (the features `whisper` and `video`, which are on unless they are turned off). The features `cuda`, `vulkan`, `metal` and `static-stdcxx` are those of aildb too, passed on.
- `make test` is `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` twice and `cargo test` twice, once as the executable is distributed and once with `--features fake-embedder`, the engine of the tests of aildb (a model named `fake:<dimension>`), with which the tests of the state and of the views are compiled. It needs no model file, no network and no display.
- `make shots [DIR=build/shots]` runs `tests/window.rs` and `tests/window_preview.rs` with `AILDB_GUI_SHOTS`, which writes every view as a PNG file for a person to look at.
- The tests of the installer are compiled without its window, the feature `window` (`cargo test -p aildb-installer --no-default-features`), but `wizard` and `window`, which are of it. `make test` runs both, and `make shots` writes the steps of the installer too.
- `make dist` runs `tools/dist.sh`: the sources of `REV=` taken out of git into `build/dist/src`, the window and the command built for each variant of `VARIANTS=` and packed as payloads, and the installer built with them in it, as `build/dist/aildb-installer-<version>-<machine>-<system>` with the extension of the system and a `.sha256`. On Linux it is built by podman or docker in `Containerfile`, on AlmaLinux 8; `NATIVE=1`, and every other system, builds with the cargo of the machine. `make dist-check [MODEL=FILE]` runs `tools/dist-check.sh`, the installer in a container without Rust, git and network. Neither is a part of `make test`.

Where things are:

- `src/main.rs` is the entry point: without an argument it opens the window, and it prints its version or its usage. On Windows it is a program of the desktop, which is given no console.
- `src/lib.rs` is the state `App`, the messages and `update`, and `run`, which opens the window. `src/view.rs` draws it. `src/work.rs` is what the window has the library of aildb do, with no widget in it, and `engine`, the command `aildb` that the MCP view names. `src/settings.rs` is `gui.json`. Work is started on a thread when its task is run, so a test lets the task go and calls `work` itself.
- `tests/flow.rs` and `tests/pages.rs` give the state the messages that clicks and keys send; `tests/window.rs` draws every view with the simulator of `iced_test`, `tests/window_preview.rs` the previews of a picture, a sheet and a document, and `tests/window_score.rs` a score below the least score of its search: a test that draws the window is alone in its file, so that no process has two renderers at a time; `tests/preview.rs` has what a preview reads from the index and what the window lets go of, with the files that `tests/common/mod.rs` writes; `tests/settings.rs` is of `gui.json`; `tests/command.rs` starts the executable with an argument.
- `installer/src/main.rs` is the entry point of the installer and all of it that prints. `install.rs` is an installation and its removal, `payload.rs` the archive of a variant, `manifest.rs` the list of what was written and how each entry is undone, `detect.rs` the graphics card and the variant, `fetch.rs` and `model.rs` the model, `licences.rs` the texts and what was agreed to, `mcp.rs` the clients of MCP. `system/` is what each system has another form of, one file each (`linux.rs`, `macos.rs`, `windows.rs`, and `unix.rs` for what the first two share), and nothing outside it asks which system it is. `wizard.rs` is the state of the window and `view.rs` draws it, both of the feature `window`. `installer/build.rs` puts the payloads into the executable and writes `THIRD-PARTY` from `cargo metadata`. The tests are `installer/tests/`, each named for what it tests.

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
