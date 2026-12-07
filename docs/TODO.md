# TODO

What is left to do. What is done is in [BACKLOG.md](BACKLOG.md).

## The engine

- [ ] aildb named by its address and the tag `v0.3.0`, with its
  revision in `Cargo.lock`, once that tag is given: until then
  `Cargo.toml` names the path `../aildb`, a checkout beside this
  repository, and `Cargo.lock` has no revision of the engine.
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

- [ ] The workflow `.github/workflows/test.yml` was never run: the
  repository has no remote.
- [ ] An archive of a release for each system, with the executable,
  `LICENSE` and `NOTICE`, and a check of it on a machine without
  Rust. Whether the archive also has the command `aildb`, which the
  MCP view names, is to be decided.
