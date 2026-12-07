# The window

`aildb-desktop` opens a window. The engine of aildb is in the
executable, which calls its library: it starts no other program and
asks no server, and what it writes is what the commands of `aildb`
write, the file of an index. The documents of aildb say what an
index, a search, a filter and a model are
(https://github.com/CristianosLeite/aildb, `docs/`). The window is
drawn by iced.

`aildb-desktop --version` prints the version and `--help` the usage;
anything else is a usage error, with status 2: the executable has no
command.

## The targets

At the left are the targets: a directory, which `aildb index` indexes
and a search finds by words, or the file of an index, which a search
finds by a vector. A path is typed and opened, or chosen with
`+ Dir` and `+ File`, the dialogs of the system. A target in the list
is marked `DIR` or `IDX`, is opened by a click, kept at the top with
`Pin` and taken off the list with `Del`, which removes nothing from
the disk.

The list, the target in use, the view in use and the theme are kept
in `gui.json`:

| System | File |
|---|---|
| Linux | `$XDG_CONFIG_HOME/aildb/gui.json`, or `~/.config/aildb/gui.json` |
| Windows | `%APPDATA%\aildb\gui.json` |
| macOS | `~/Library/Application Support/aildb/gui.json` |

The pinned targets are kept, and the twelve others that were opened
last. A file that is not what the window wrote is taken for a first
run. It is written by a file beside it that takes its name.

## The views

**Search.** For a directory, a query in words: the index is refreshed
first, as `aildb search DIRECTORY --text` does, unless `As it is, no
refresh` is on, and the model stays loaded between two searches of
the same directory. For a file, a query vector, numbers with commas.
Both take a number of results, the filters of `aildb search` with
spaces between them, and a recall for an approximate search. The records are listed with their scores, and the one that is
clicked is shown whole at the right: its name, its fields and its
text.

**Index.** For a directory: the model file, typed or chosen, the two
prefixes, the limits of a chunk, and whether the text is kept, groups
are written and integers of 8 bits are written, as `aildb index`
takes them. The inputs show what the index has. The
button runs what `aildb index` runs, a bar shows how many files are
done, and at the end the numbers of the run are listed. **Stop** ends
a run before its next part: a run publishes after each 1024 chunks
or so, and what it published is the index, whole; the chunks of the part it was in are embedded
again by the next run, which does what was left.

**Browser.** The file of the target checked whole, as `aildb check`
does, with what it says, and the records of the file, 200 a page,
with the one that is clicked shown whole. **Previous** and **Next**
turn the pages; a page is read without the file being checked again.

**Build.** What `aildb build` takes: the file of the records, a file
of vectors if they have none, the file to write, the dimension, the
measure, integers of 8 bits and groups. The file that was built
becomes the target in use.

**MCP.** How the server of the target is added to a client: the line
for Claude Code, the lines for Codex and the object of JSON that
other clients take, each with a button that copies it. The command
they name is `aildb`, whose `mcp` is the server: the executable of that name in the directory of this one, if one is
there, and otherwise the name alone, which the client then looks for
where it looks for commands. This executable is no server.

A line at the foot says what is being done, what was done, or the
error of a command with its exit status. While something is being
done the buttons that start work do nothing.

## On Windows

The executable is a program of the desktop: started from it, it is
given no console, and started from a console it prints nothing there.
This was not tried on Windows.

## How it is built

`make` is `cargo build --release`, which writes
`target/release/aildb-desktop`. The engine is compiled with it, from
a checkout of aildb beside this repository, `../aildb`, and so is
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
built and searched by a vector, the lines of the MCP view, and the
settings read back by a second window. `tests/pages.rs` stops a run
of the index and turns the pages of the browser. `tests/window.rs`
draws every view without a display, with the simulator of iced, finds
the buttons and the inputs by their text, clicks them and types into
them; `make shots` has it write each view as a PNG file.
`tests/settings.rs` is of `gui.json`, and `tests/command.rs` starts
the executable with an argument. The first three use the engine of
the tests.

On 2026-12-06 `make test` passed on Linux (Ubuntu, x86-64), against
the engine at the revision that has no window. The window itself was
not opened from this repository, no person clicked through it, the
dialogs of the system were not opened by a test, and nothing was run
on Windows or macOS.
