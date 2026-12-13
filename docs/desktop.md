# The window

`aildb-desktop` opens a window. The engine of aildb is in the
executable, which calls its library: it starts no other program and
asks no server, and what it writes is what the commands of `aildb`
write, the file of an index. The documents of aildb say what an
index, a search, a filter and a model are
(https://github.com/CristianosLeite/aildb, `docs/`). The window is
drawn by iced with a warm dark and light palette and vector icons
rendered on iced's canvas.

`aildb-desktop --version` prints the version and `--help` the usage;
anything else is a usage error, with status 2: the executable has no
command.

## Layout and startup

The window always opens on the text interaction screen (`Search`),
whether or not a target is selected and regardless of which tool was
open in a previous run. When no queries have been sent yet, the main
canvas presents a centered welcome view with a rounded text composer.
When no target is open, pasting an existing directory or index file
path into the composer opens it directly, or quick action buttons open
the system dialogs.

A collapsible sidebar sits on the left with a brand header, a
`New search` action that returns to the fresh text canvas, the list of
sources, icon-driven navigation for the five tools (`Search`, `Index`,
`Browser`, `Build`, `MCP`), and a footer toggle between dark and light
modes. A slim top bar shows the sidebar toggle when collapsed, the
active source breadcrumb, a compact status pill for running, finished,
or failed work, and a quick `New search` icon button once a session has
results.

## The sources

Under `SOURCES` in the sidebar are the targets: a directory, which
`aildb index` indexes and a search finds by words, or the file of an
index, which a search finds by a vector. Icon buttons open a folder or
an index file through the system dialogs, or toggle an inline path
input. Each source shows a folder or database icon, opens on click,
pins to the top via its pin icon, and leaves the list via its close
icon, which removes nothing from disk.

The source list, the active source, the theme and the model of a
new index are kept in `gui.json`:

| System | File |
|---|---|
| Linux | `$XDG_CONFIG_HOME/aildb/gui.json`, or `~/.config/aildb/gui.json` |
| Windows | `%APPDATA%\aildb\gui.json` |
| macOS | `~/Library/Application Support/aildb/gui.json` |

The pinned targets are kept, and the twelve others that were opened
last. A file that is not what the window wrote is taken for a first
run. It is written by a file beside it that takes its name.

`model` in it is a file of GGUF with its `document_prefix` and its
`query_prefix`. The window has no input for it: the installer of
aildb writes it for the model it fetched (`docs/install.md`). The
inputs of the Index view begin with it for a directory that has no
index yet, while the file is there; a directory that has an index
shows what the index has.

## The views

**Search.** The main text interaction view. For a directory, a query in
words refreshes the index first, as `aildb search DIRECTORY --text`
does, unless `No refresh` is on, and the model stays loaded between
searches of the same directory. For a file, a query is a vector of
comma-separated numbers. Inside the floating composer, icon buttons
attach a folder or index file, toggle the collapsible options row
(result limit, filters, recall, and `No refresh`), and submit the
query. Each submitted query appends a turn to the conversational feed:
the prompt bubble above clickable result cards with rank, score,
metadata, and text snippet. Clicking any card opens or updates the
collapsible document preview panel at the right, showing the full
record name, score, fields, and text. Re-submitting with an empty
composer after changing options re-runs the previous query.

**Index.** For a directory: card-grouped settings for the GGUF model
file (typed or chosen via `Browse`), document and query prefixes, chunk
line and byte limits, and checkboxes for keeping text, groups, and
8-bit integers, as `aildb index` takes them. The inputs reflect what
the existing index holds. **Index directory** runs `aildb index` with a
live progress bar and file/chunk counters, and lists the run summary in
a stats grid at the end. **Stop** ends a run before its next part: a
run publishes after each 1024 chunks or so, and what it published is
the index, whole; the chunks of the interrupted part are embedded again
by the next run. A run is of the target it was started for: when
another target is opened, or its own is taken off the list, the run is
stopped in the same way, since nothing would show it or stop it from
then on, and what it says after that is not shown.

**Browser.** Verifies the target index file whole, as `aildb check`
does, displays the report in a stats grid, and lists records 200 per
page beside a full document preview pane. Chevron icon buttons turn
pages without re-checking the file, and **Check file** re-runs the
full check.

**Build.** Form card for `aildb build`: JSON Lines records file,
optional binary32 vectors file, output `.aildb` path (each with a file
picker icon button), dimension, distance measure, 8-bit integers, and
groups. The built file becomes the active target.

**MCP.** Ready-to-copy cards for connecting AI clients to the active
target via `aildb mcp`: Claude Code, Codex (`~/.codex/config.toml`),
and JSON (`mcpServers`), each with a `Copy` icon button that confirms
with a check icon once copied. The line for Claude Code is one for
a shell: a path that has a space or another character a shell reads
is in single quotes: for a shell of POSIX, and on Windows for
PowerShell, where a path keeps its backslashes and a `$` in it is
no variable; a quote in the path is written as each of the two
reads one. The command prompt of Windows reads no single quotes, and
the line is not for it. The other two are text of TOML and of JSON.
The command named is `aildb`: the
executable of that name beside `aildb-desktop` if present, otherwise
the name alone. This executable is not a server.

While a job is running, buttons that start work are disabled.

## On Windows

The executable is a program of the desktop: started from it, it is
given no console, and started from a console it prints nothing there.
This was not tried on Windows.

## How it is built

`make` is `cargo build --release`, which writes
`target/release/aildb-desktop`. The engine is compiled with it, aildb
at the tag that `Cargo.toml` names, which cargo fetches, and so is
llama.cpp, from the sources that the crate `llama-cpp-2` carries: a
build needs CMake, a C++ compiler and libclang, and what a window
needs on the system. The features `cuda`, `vulkan` and `metal` are
those of aildb, for a graphics card
(`cargo build --release --features vulkan`); the window has no input
for the device, and llama.cpp chooses among those of the executable.

## What was checked

`tests/flow.rs` gives the state of the window the messages that
clicks and keys send, and does the work of each as the window's
thread does: a directory indexed, searched, filtered and browsed, a
file written between two searches, inputs that are wrong, a file
built and searched by a vector, the lines of the MCP view, harness
state transitions (sidebar, options, path entry, new session, opening
a path from the composer), and settings read back by a second window
that always opens on `Search`. `tests/pages.rs` stops a run of the
index and turns the pages of the browser. `tests/window.rs` draws
every view without a display at 1200x780 with the simulator of iced,
finds widgets by text and ID, clicks icon buttons and types into the
composer; `make shots` writes each view as a PNG file.
`tests/settings.rs` tests `gui.json`, and `tests/command.rs` starts
the executable with an argument. The first three use the engine of
the tests.

On 2026-12-13 `make test` and `make shots` passed on Linux (x86-64),
and every generated view screenshot (dark and light themes, welcome,
conversational search feed with preview, collapsed sidebar, Index,
Browser, Build, and MCP) was visually inspected. The native dialogs
of the system were not opened by a test, and nothing was run on
Windows or macOS.
