---
title: The window
last-verified: 2026-12-13
sources: docs/desktop.md, src/, tests/flow.rs, tests/window.rs
status: current
---

# The window

What was chosen for the window on 2026-12-06, when it was a part of
the executable of aildb, and holds here. It waits for review.

- **iced 0.14, with `wgpu`, `tiny-skia`, `thread-pool`, `x11`,
  `wayland`, `advanced-shaping`, and `canvas`,** and not its default
  features: the thread pool of `futures` is its executor, so no other
  asynchronous runtime comes with it. The `canvas` feature draws the
  vector icon library (`src/icons.rs`) without pulling an SVG parser
  dependency (`resvg`/`usvg`). The dialogs of the system are the crate
  `rfd`.
- **The window calls the library; it starts no process.** The
  window of aildb in AIL ran the command for each action and read
  its lines.
- **State, drawing and work are three files.** `work.rs` has no
  widget and no message: each function blocks and returns what is
  shown, with an error as a line and its exit status. So a test
  calls the same function that the thread of the window calls.
- **Work starts when its task is run.** `update` returns a task
  whose future starts the thread. A test drops the task and nothing
  ran; when the thread was started in `update` itself, a test and
  that thread both indexed the same directory.
- **One job at a time**: while the status is `Working` the buttons
  that start work give no message.
- **The model of the directory searched last stays loaded**
  (`Engines`), behind a lock, as the MCP server keeps it.
- **A test without a display.** `iced_test` draws a view with the
  renderer without a window, finds a widget by its text, clicks and
  types. Its pictures are not compared with kept ones, which would
  differ by renderer and font; they are written only when
  `AILDB_GUI_SHOTS` names a directory.
- **`gui.json` is read with `serde_json` by hand**, and a file that
  is not what the window wrote is a first run, not an error.
- **A run is stopped by a flag, and ends well** (2026-12-06). The
  flag is in the options of the library's run, which reads it
  before each part and before each call of the engine; a run that
  finds it set returns its summary with `stopped`, not an error,
  since the index is whole as it was published last. The command
  line sets no flag: a signal ends its process, which leaves the
  same index. Rejected: ending the thread of the run, which Rust has
  no call for, and a progress function that answers whether to go
  on, which every caller would have to answer.
- **A page of the browser is read without a check** (2026-12-06):
  the check reads the whole file, and the first page did it.
- **AI-harness layout, warm palette, and canvas vector icons**
  (2026-12-13). `App::new` always opens on `Tab::Search` so the window
  starts on a text interaction screen regardless of what `gui.json`
  last stored. Queries accumulate as `Turn` items in a conversational
  feed paired with a collapsible document preview pane; submitting an
  empty composer re-runs the previous turn's query when options were
  adjusted, and pasting an existing path with no target open opens it
  directly. Styling lives in `src/theme.rs` (warm dark charcoal and
  alabaster light palettes with terracotta accent) and icons live in
  `src/icons.rs` (24x24 stroke geometry on `canvas`). Icon-only
  buttons carry stable `widget::Id` wrappers and hover tooltips so
  `iced_test` can click them by ID. Rejected: adding `iced`'s `svg`
  feature (pulls `resvg`/`usvg` and extra crates) and emoji/unicode
  glyph buttons (inconsistent metrics across platforms and fonts).
