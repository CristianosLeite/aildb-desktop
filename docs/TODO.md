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
- [ ] The workflow `.github/workflows/release.yml` was never run
  either: the variant of Vulkan for the processor of ARM, the
  variant of CUDA in a container, the SDK of Vulkan and the toolkit of CUDA on the runner of
  Windows, and `hdiutil` on those of macOS are what it assumes.
- [ ] The installer run on Windows and on macOS: the registry, the
  shortcut of the Start menu, the removal of a program that runs,
  the bundle, and the window of the installer on each.
- [ ] The window of the installer used by a person on Linux: the
  dialogs of the system and the button that starts the window.
- [ ] The installers signed, and the one of macOS notarized, with
  the certificates of the owner: until then Windows and macOS warn
  of them. The bundle of macOS has no icon.
- [ ] The payload of CUDA attached to a release under the name the
  installer fetches it by, and the file of the agreement of NVIDIA
  given to the build (`CUDA_LICENCE`).
- [ ] An installation over one whose window is open: on Windows the
  executable that runs cannot be written.
- [ ] The MCP server added to a client that runs on Windows for an
  executable of Linux, through `wsl.exe`, which `docs/mcp.md` of
  aildb has by hand.
