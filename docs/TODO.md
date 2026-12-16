# TODO

What is left to do. What is done is in [BACKLOG.md](BACKLOG.md).

## The model

- [ ] A file of Qwen3-Embedding-0.6B of 4 bits compared with the one
  of 8 bits that the installer fetches for a card, 639150592 bytes
  (`docs/TODO.md` of aildb, step 9).
- [ ] The installer run with the window on a machine with a card,
  to the fetch of Qwen3-Embedding from its address and a first
  index with it: `tests/` fetch from a server of their own.

- [ ] The variant of Vulkan on a card of less than 4 GiB, as the
  GeForce MX110 of the report of 2026-12-15, with what
  `aildb devices` and the run of a model print kept: the limit of
  the installer stands on that report and has no figure of it
  ([install.md](install.md)). And whether nomic-embed-text, a file
  of 84106624 bytes, runs on such a card.

## File previews for v0.2.0

Show what matched a search in the format of the source. Use the same
preview in Search and Browser so a record can be inspected in either
view without opening another program.

- [ ] Name the engine by the tag `v0.4.0` once it is given: it is
  named by the revision `87bf322` of the branch `version-0.4.0`.
- [ ] Choose the projector of a model of images in the window: a run
  of the index that names a model there names no projector, so an
  index that was made with one by the command is made anew without
  it.
- [ ] Show a thumbnail for a PNG or JPEG result and the image in the
  preview panel. Try the image widget of iced, fitting the picture
  to the panel without changing its proportions. Allow zooming,
  panning and a return to the fitted view.
- [ ] Draw the matching rows of an Excel workbook (`.xlsx`) as a
  scrollable grid. Show the sheet name and cell range, keep column
  headings visible and highlight the range that produced the result.
- [ ] Show a Word passage (`.docx`) under its section heading. Reuse
  the grid for a table, keeping the rows and columns in document
  order and marking the matching rows.
- [ ] Load previews off the UI thread and discard late results when
  the selection changes. If the original was not stored or cannot
  be read, show the available text and location and explain why
  the preview is unavailable.
- [ ] Exercise both views with `iced_test` and include them in
  `make shots`. Check a wide table, a large image, a missing attachment
  and a switch between results. Verify that stored previews still
  work after moving the index away from the source files.

## File previews after v0.2.0

- [ ] Add a local player for video and audio when aildb returns the
  start and end times of a match. Open at the start of the matching
  scene or passage, mark the interval on the timeline and let the
  reader play, pause, seek and replay that interval.
- [ ] Show the matching video frame or audio transcript on the result
  card when available. Let the reader jump between matches in the
  same file and stop playback when another file is selected.

## The window

- [ ] The window used by a person, on Linux, on Windows and on macOS:
  the dialogs of the system, the clipboard, and on Windows the
  executable started from the desktop and from a console.
- [ ] `tests/window.rs` on the machines of the workflow, which have
  no display and may have no renderer.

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
