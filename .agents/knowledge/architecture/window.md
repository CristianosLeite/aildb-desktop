---
title: The window
last-verified: 2026-12-18
sources: docs/desktop.md, src/, tests/flow.rs, tests/window.rs, tests/evidence.rs, tests/work.rs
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
- **What a search found is said with what it is worth** (2026-12-15).
  A turn names the model and says that a score is a similarity of
  one model and one collection, since `docs/evaluation.md` of aildb
  found no least score that tells a question without an answer from
  one with it. A least score is therefore asked for in the options
  and has no default; the engine's `search::at_least` splits the
  results, and those below stay one click away. All waits for
  review.
- **The model of a new index** (2026-12-15) is the one the installer
  named, while its file is there, and otherwise that of the
  directory the window indexed last, which `gui.json` keeps as
  `last`; a line says which it is. Rejected: the last one first,
  which would keep a model that an installation has just replaced.
  Waits for review.
- **The questions of a source are kept in the memory of the window**
  (2026-12-15), by its path, with the place of the feed; they are
  written to no file, so a window that is opened again begins with
  none. Waits for review.
- **Each child of the window keeps its place in the tree**
  (2026-12-15): iced keeps the state of a widget by its position,
  so the sidebar that is collapsed leaves two empty children where
  it was, and the composer is one child of the search view whether
  it has turns or none. Without it the feed lost its place and the
  composer its focus.
- **A day is said in UTC, and a file is opened without its line**
  (2026-12-15). The window has no crate for the zone of the system,
  and the programs that open a file by its kind (`xdg-open`, `open`,
  `explorer.exe`) take no line. Both wait for review.
- **A line of prose goes on in the next when it is long**
  (2026-12-15), 48 characters or more, in a text of Markdown, of
  plain text or of a PDF file: a short line is one its writer
  ended. Code is shown as it is and scrolled. The number waits for
  review.
- **The model used last is read from the index** (2026-12-15). The
  inputs of Index were kept as `last` when a run ended, and a run
  has the inputs as they were when it began: a model written in
  meanwhile, or the one of a run that was stopped before it
  published, was offered to the next directory though it had
  indexed none. The inputs are read from the index first, and kept
  only if they are of it.
- **A device is chosen without waiting for a search** (2026-12-15).
  The model was let go under the lock that a search holds while it
  loads, refreshes and embeds, so the window stood still for a long
  refresh. It is let go only if no search has it; a search compares
  the device of the model it finds with its own and loads another.
- **A device that the engine has not is let go** (2026-12-15). The
  installer keeps `device` of `gui.json` when it installs another
  variant, and since that day it takes the processor for a card of
  less than 4 GiB: a `Vulkan0` that was chosen then met an engine
  that has the processor alone, and every search and run failed
  with `this aildb has no device Vulkan0` until Index was opened and
  another chosen. The window asks `work::unavailable` before a
  search of a directory, before a run and when Index is shown; it
  has the rule of the engine (a name in either case, `cpu`, a kind),
  so what the engine takes stays, also a name written by hand. A
  device that is let go is written out of the file, and a line says
  so under the question and in Index until one is chosen. An engine
  that does not list its devices lets nothing go. Rejected: the
  installer taking `device` out of the file, since it knows the
  variant and not what the engine lists on the machine, and a
  window of an older installer would still meet the name; and a
  fall to the processor, since the choice of the engine is what a
  window without a choice has. That the choice is written out, and
  not kept for a card that comes back, waits for review.
- **One test that draws the window in a file** (2026-12-15). A second
  test with a simulator in `tests/window.rs` ran beside the first,
  and the process ended with signal 11 in runs of two threads on
  one machine (Ubuntu 26.04, Rust 1.99, tests built without debug
  information); seven such runs on another did not. The cause was
  not found. Each such test is a file, which cargo runs as a process.
- **The projector is an input of the Index view** (2026-12-16). A
  run of the window named the projector of the index again for the
  model it was of, and had no input for one, so an index that was
  made in the window had no picture. The input is under the model
  and a run names what it has, as the command does with
  `--projector`: an empty one is a model without a projector. It is
  not emptied when another model is named, since the window cannot
  tell whether the file fits the model, and the engine says so when
  it does not. Rejected: to keep naming the projector only for the
  model the index has, which leaves a person no way to take the
  pictures out or to put them in. `gui.json` keeps the projector with
  the model of the directory that was indexed last, and since
  2026-12-16 with the model that the installer wrote, where that is
  the one that embeds pictures: a directory that has no index is
  offered the projector of the model its inputs begin with, while
  the file is there, and the line over the inputs says that the
  installer fetched the pair (`tests/settings.rs`). Waits for
  review.
- **A cell that is cut has a tip** (2026-12-16). A grid cuts the
  text of a cell at its 150 points. A cell of more than 10
  characters, about what fits of the widest letters, or of more
  than one line says the whole of it under the pointer, wrapped at
  420 points and up to 1200 characters, so that the tip of a cell of
  a whole page stays within the window. Rejected: columns as wide as
  their longest cell, which push the other columns out of the pane
  for one long cell. The numbers were chosen and not measured, and
  the simulator of the tests moves no pointer, so the tip was drawn
  by no test. Waits for review.
- **A cell that is pressed has its whole text under the grid**
  (2026-12-16). A tip is drawn within the window and is not
  scrolled: of a cell of 75 lines it ended at the edge of the window
  with no sign, well under its 1200 characters. A tip now says the
  first 8 lines and 600 characters and then `…`, and a press of a
  cell that has a tip shows its whole text under the grid, under the
  name of the cell (`B2`, or the row and the column of a table), in
  a pane of 180 points at the most that is scrolled. The window
  keeps the cell by the number of its row and its column, and lets
  it go with the preview of another record. Rejected: a tip that is
  scrolled, which the pointer cannot reach since the tip follows it.
  The numbers were chosen and not measured. Waits for review.
- **An interval is said in seconds** (2026-12-18). A record of a
  recording or a video has `speech` or `scene` and two times of
  hours, minutes and seconds where another has its lines, and a
  scene the time of its frame as a tag of its own. The thousandths
  that the library gives are left out: the beginning is the second
  it is in and the end the one by which the interval has ended, so
  an interval within one second still has two times. A scene is
  called so, and not `visual` as the record has it, since that is
  what a person looks for. Rejected: the thousandths on every card,
  which a person does not seek by; they come back with a player,
  which seeks by them.
- **The model of speech is an input beside the projector**
  (2026-12-19). A run names what the input has, as for the
  projector, so an emptied one is an index that hears nothing. It
  is kept as `speech_model` of `last` in `gui.json` and offered to a
  directory without an index whichever model its inputs begin with,
  since it is of no model of texts; the installer writes none. An
  executable without the engine of speech draws no input and asks
  for none, so it does not take the model of an index away. The two
  inputs share a row: one more row put the options of the view
  below a window of 780 points. Rejected: the model of speech among
  the options of chunking, where a person who has a recording does
  not look for it.
- **A track that was not read whole is listed apart** (2026-12-19),
  after the files that could not be read and under its own sentence,
  in the Index view and on a turn of a search: the file has records,
  so it is none of those.
- **The frame of a scene is read from the index, and from the
  directory where the index keeps no copy** (2026-12-19). At first
  it was read from the directory alone, by the path of the video,
  after the file of that path was summed: an index that was moved
  had no frame, the file that was summed and the one that was
  decoded could be two, and nothing ended the reading of a record
  that was not in view. Since the revision `84c50e6` of the engine
  the library reads a video from the bytes that an index keeps
  (`Video::kept`), so that is tried first, as every other preview
  is read. Where the index keeps none, the file of the directory is
  opened once, summed by `index::sum_until` against the SHA-256 of
  the manifest, and decoded from the same open file (`Video::of`);
  its length and its time before the sum and after the frame are
  compared, and a file that was written between the two is refused.
  The window sets a flag of the preview when the record in view is
  another or the pane is closed, which the sum and
  `Video::next_until` look at; the thread ends with nothing and the
  record in view is read, one at a time as before. The frame is the
  one of `frame_ms`, made a file of PNG by `index::scene::png` as
  the model was given it. It is decoded from the beginning of the
  video, for the library seeks none: no card has a small picture of
  a scene. Rejected: a decoder in the window, which is of the
  engine; a thread for each preview, which would decode as many
  videos at once as records were selected.
- **What an index says of itself is read where its records are**
  (2026-12-19): the tracks that were not read whole were read by
  the search of a directory alone, and an index opened as a file
  said none. `rows` reads them for both, of the root it searched.
