# BACKLOG

What is done, newest last. What is left is in [TODO.md](TODO.md).

- [x] The window as a program of its own (2026-12-06): the sources
  of `src/gui` of aildb at its revision `808d5c6`, with its tests,
  as the package `aildb-desktop`, which names aildb as a dependency
  and calls its library. The executable takes no command and opens
  the window; on Windows it is a program of the desktop. The MCP
  view names the command `aildb`, the one beside the executable or
  the name alone. What the window did before that day is in
  `docs/BACKLOG.md` of aildb, under its step 8.
- [x] AI-harness interface redesign (2026-12-13): warm dark and light
  custom theme (`src/theme.rs`), vector icon library drawn on iced's
  `canvas` (`src/icons.rs`), collapsible sidebar with icon actions and
  tool navigation, always launching directly onto the text interaction
  screen (`Search`) with a centered welcome state, floating rounded
  composer, collapsible search options, conversational query-and-results
  feed, collapsible document preview panel, and card-based Index,
  Browser, Build, and MCP views.
- [x] An installer (2026-12-13): the package `aildb-installer` of
  `installer/`, which puts the window and the command `aildb` on a
  machine for its user in the variant that fits the graphics card
  (the processor, Vulkan, CUDA, Metal), found by running
  `aildb devices` of a payload; fetches nomic-embed-text v1.5 and
  names it to the window, so that a first index asks for nothing;
  makes the commands found by their names and the window a
  shortcut; adds the MCP server of a directory to Claude Code and
  Codex; and takes everything away by the list it kept. Nothing is
  written before the licences of aildb, llama.cpp, the crates, the
  libraries of NVIDIA and the model are agreed to. It has a window
  of five steps in the style of aildb-desktop and installs without
  one by `--silent`. `make dist` builds the installer of a system
  with its variants in it, on Linux in a container of AlmaLinux 8,
  and `make dist-check` runs it in a container without Rust.
  [install.md](install.md) has it all, and what was not run.
- [x] The engine named by its address and its tag (2026-12-13):
  `Cargo.toml` names aildb as `git` and `tag = "v0.3.0"`, and
  `Cargo.lock` has its revision; no checkout of aildb is beside this
  repository for a build, for `make dist` or for the workflows.
- [x] The version 0.1.0 released (2026-12-13): the tag `v0.1.0`
  names the merge `644aa64`, and its release has the five
  installers and the two payloads of CUDA that the workflow
  `release` built for that merge, each with its SHA-256. The
  installer for Linux x86-64 of the release fetched the variant of
  CUDA from it ([install.md](install.md)).
- [x] The engine at its tag `v0.3.1` (2026-12-14): `Cargo.toml`
  names the tag and `Cargo.lock` has its revision, `38814ca`. The
  engine reads a PDF file page by page and takes a file of any
  length. `make test` passed with it on Linux x86-64.
- [x] The version 0.1.1 released (2026-12-14): the tag `v0.1.1`
  names the merge `2131228`, which has the engine at its tag
  `v0.3.1`, and its release has the five installers and the two
  payloads of CUDA that the workflow `release` built for that
  merge, each with its SHA-256.
