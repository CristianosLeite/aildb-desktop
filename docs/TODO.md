# TODO

What is left to do. What is done is in [BACKLOG.md](BACKLOG.md).

## The model

- [ ] A file of Qwen3-Embedding-0.6B of 4 bits compared with the one
  of 8 bits that the installer fetches for a card, 639150592 bytes
  (`docs/TODO.md` of aildb, step 9).
- [ ] The installer run with the window on a machine with a card,
  to the fetch of Qwen3-Embedding from its address and a first
  index with it: `tests/` fetch from a server of their own.

## The window

- [ ] The window used by a person, on Linux, on Windows and on macOS:
  the dialogs of the system, the clipboard, and on Windows the
  executable started from the desktop and from a console.
- [ ] `tests/window.rs` on the machines of the workflow, which have
  no display and may have no renderer.

## Distribution

- [ ] The release of 0.1.2: the engine named by `tag = "v0.3.2"`
  in the two `Cargo.toml`, in the place of the revision of its
  branch, once aildb has that tag; then the merge, the tag `v0.1.2`
  and the installers of the workflow, which are the owner's.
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

## Search evidence and release diagnostics

- [ ] Verify that the composer is painted again both on a regular
  desktop and with noVNC and tiny-skia. The steps of a package tried
  by hand, with the window manager that a display of VNC needs, are
  in `docs/desktop.md` since 2026-12-15.
- [ ] `Open file` of the preview opens the file and not its line:
  the programs that open a file by its kind take no line. To be
  tried by a person on each system.

## The pass over the window of 2026-12-14

What the second pass of `REVIEW.md` found and no item above has.

- [ ] Find why the composer keeps residue of earlier frames and why
  a frame can stay as it was after a click on a tool or a turn of
  the wheel. Try the same steps on a regular display, and with
  `ICED_BACKEND=tiny-skia` there, to tell the renderer from
  Xtigervnc.
- [ ] The texts of the window in Portuguese and Spanish, as the
  site has them.
- [ ] Try what the pass left out by hand, in the window: a run of
  Build, Stop and the Copy buttons. `tests/` have each as the
  message it sends, and since 2026-12-15 a recall and a filter that
  are wrong and that are right (`tests/evidence.rs`).
