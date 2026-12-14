# TODO

What is left to do. What is done is in [BACKLOG.md](BACKLOG.md).

## The engine

- [ ] A search of a directory whose index is locked by a writer is
  made on the index as it is, and the window does not say that the
  refresh was left out (`work::search_directory`).
- [ ] The window has no input for the device of the engine
  (`aildb devices`, `--device` of the commands): llama.cpp chooses
  among the devices of the executable.

## The window

- [ ] The window used by a person, on Linux, on Windows and on macOS:
  the dialogs of the system, the clipboard, and on Windows the
  executable started from the desktop and from a console.
- [ ] `tests/window.rs` on the machines of the workflow, which have
  no display and may have no renderer.
- [ ] The lines of the MCP view when no `aildb` is beside the
  executable and none is where the client looks for commands: the
  window does not look for one and says nothing.

## Distribution

- [ ] The installer used by a person on Windows and on macOS: the
  workflow `release` installs each variant there without a window,
  runs what it installed and removes it
  ([install.md](install.md)), and nothing looked at the entry of
  the registry, the shortcut of the Start menu, the bundle among
  the applications, or the window of the installer on either.
- [ ] The dialogs of the system in the window of the installer on
  Linux, for a directory and for a file of a payload or of a model:
  a person installed with the window on 2026-12-13
  ([install.md](install.md)), and nothing says they were used.
- [ ] The installers signed, and the one of macOS notarized, with
  the certificates of the owner: until then Windows and macOS warn
  of them. The bundle of macOS has no icon.
- [ ] The file of the agreement of NVIDIA given to the build
  (`CUDA_LICENCE`).
- [ ] An installation over one whose window is open: on Windows the
  executable that runs cannot be written.
- [ ] The MCP server added to a client that runs on Windows for an
  executable of Linux, through `wsl.exe`, which `docs/mcp.md` of
  aildb has by hand.
- [ ] The engine at its tag `v0.3.1`: `Cargo.toml` names the tag,
  which is not given yet. When it is, `cargo update -p aildb` writes
  `Cargo.lock`, and `make test` and the workflows build again.
- [ ] The release of 0.1.1, with the engine 0.3.1: the tag on the
  merge into `main`, the five installers and the two payloads of
  CUDA of the workflow.
