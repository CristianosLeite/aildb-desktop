# The window

`aildb-desktop` opens a window. The engine of aildb is in the
executable, which calls its library: it starts no other program and
asks no server, and what it writes is what the commands of `aildb`
write, the file of an index. The documents of aildb say what an
index, a search, a filter and a model are
(https://github.com/nighttware/aildb, `docs/`). The window is
drawn by iced with a warm dark and light palette and vector icons
rendered on iced's canvas.

`aildb-desktop --version` prints two lines, the version of the window
and that of the engine in it, each with the revision of its sources,
and `--help` the usage;
anything else is a usage error, with status 2: the executable has no
command.

On Linux the window names itself `aildb-desktop` to the desktop,
which is the name of the desktop entry that the installer writes, so
that a shell shows it with the icon of that entry (`docs/install.md`).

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
modes, and under it the two lines of `--version`. A slim top bar shows the sidebar toggle when collapsed, the
active source breadcrumb, a compact status pill for running, finished,
or failed work, which is shown in the view of the tool whose work it
is of and in no other, and a quick `New search` icon button once a session has
results.

## The sources

Under `SOURCES` in the sidebar are the targets: a directory, which
`aildb index` indexes and a search finds by words, or the file of an
index, which a search finds by a vector. Icon buttons open a folder or
an index file through the system dialogs, or toggle an inline path
input. Each source shows a folder or database icon, opens on click,
pins to the top via its pin icon, and leaves the list via its close
icon, which removes nothing from disk.

The questions asked of a source and their results stay with it while
the window is open: a click on another source shows those of that
one, and a click back brings them again, at the place they were read.
A directory that has no index opens on Index.

The source list, the active source, the theme, the model of a new
index, the model of the directory indexed last and the device are
kept in `gui.json`:

| System | File |
|---|---|
| Linux | `$XDG_CONFIG_HOME/aildb/gui.json`, or `~/.config/aildb/gui.json` |
| Windows | `%APPDATA%\aildb\gui.json` |
| macOS | `~/Library/Application Support/aildb/gui.json` |

The pinned targets are kept, and the twelve others that were opened
last. A file that is not what the window wrote is taken for a first
run. It is written by a file beside it that takes its name.

`model` in it is a file of GGUF (`file`) with its `document_prefix`
and its `query_prefix`, and where the installer wrote them its `name`
and whether it was chosen for a graphics card (`card`), or, for the
model that embeds pictures, the file of its projector (`projector`)
and no `card`. The model of the directory that was indexed last may
have a model of speech too (`speech_model`), which the installer
writes none of. The window
has no input for it: the installer of aildb writes it for the model
it fetched (`docs/install.md`). `last` is the same three of the
directory that the window indexed last, as its index has them once
the run ended: what is written into the inputs while a run goes, or
for a run that is stopped before it publishes, is of no index and
is not kept. `device` is the name of the device that was chosen in
Index. An installation of another variant keeps it, and the engine
of that variant can be without the device: one for the processor has
no `Vulkan0`. Before a search of a directory and before a run of the
index, and when Index is shown, a device that the engine of the
executable does not take is let go and the file written without it:
the engine chooses, as where none was chosen, and a line says which
device is gone and which the program has, under the question of that
search and in Index until a device is chosen. A device that the
engine takes stays. The inputs of the Index view of a
directory that has no index yet begin with `model`, while its file
is there, and otherwise with `last`; a line above them says which of
the two it is and why. A directory that has an index shows what the
index has. The projector of a model of images has an input under
the model, with the file that the index was made with. A run names
what the input has: the pictures of the index stay while it is left,
a run whose input was emptied makes the index anew without them, and
its sentences say how many pictures were left out, why, and that
the input over them is where a projector is named, and
where the file that is named is gone the run fails and writes
nothing. The text of the input is the name as it is written, with a
space at its beginning or its end, as an index has it or a dialog
gave it, whether or not the file is there; blanks alone are no
projector. A directory that has no index is offered the projector of
the model its inputs begin with, while that file is there: the one
the installer fetched with the model that embeds pictures, which
`gui.json` keeps as `projector` of `model`, and otherwise the one of
the directory that was indexed last, as `projector` of `last`. The
line above the inputs then says that the installer fetched the model
with its projector because the model that embeds pictures as well as
texts was chosen. A projector that is gone is not offered, and the
model still is. The input is
not emptied when another model is named, which waits for review.
The model of speech has an input beside the one of the projector, a
file of whisper.cpp: with it what is said in the recordings and the
videos of the directory is indexed, and the scenes of a video are
with a model that embeds pictures. It is the one the index has, and
for a directory without an index the one of the directory that was
indexed last, while its file is there, whichever model the other
inputs begin with, since it is of no model of texts. A run names
what the input has, as it does for the projector: emptied, the
index hears nothing and its sentences say how many recordings and
videos were left out and where a model is named; another model
hears the recordings again and embeds no other file. An executable
that was built without the engine of speech has no such input, asks
for no model and leaves an index the one it has, and a line under
the inputs says what it does not index; the same line says that an
executable without the decoders of video indexes no scene. That the model of the installer comes before the one used
last waits for review.

## The views

**Search.** The main text interaction view. For a directory, a query in
words refreshes the index first, as `aildb search DIRECTORY --text`
does, unless `No refresh` is on, and the model stays loaded between
searches of the same directory. When another writer has the index,
the search is made on the index as it was published last and the turn
says so. For a file, a query is a vector of comma-separated numbers.
The composer is at the bottom of the view, in one place, and has the
focus when Search is opened. Its icon buttons attach a folder or
index file, toggle the options row (result limit, filters, recall, a
least score, and `No refresh`), and submit the query. What is set
there is shown as chips beside the button while the row is closed,
with one `Clear`, and the button is named for what is set. Each
submitted query appends a turn to the feed: the prompt bubble with
what was set for it, and clickable result cards with rank, score, the
file, its place and its language, and a text snippet. The place is
what the library says of the record (`index::source` of aildb): the
lines of a text, the page of a PDF file, the sheet and the cells of
a workbook, the heading and the blocks or the rows of a table of a
document of Word, the width and the height of a picture.
Under the last turn a line names the model and says how a score is
read: a similarity, which compares the results of one model and one
collection, and no probability; for the cosine, 1 is the most in
theory, and a score can pass it by a last digit, since its sums are
rounded. The feed goes to a new turn when it
was at its end and keeps its place when an older turn was being read;
it keeps it too when another tool is opened and when the sidebar is
collapsed. With a least score, a turn none of whose results reaches
it says that nothing was found above it, and `Show them anyway` lists
the ranked results below. A score is written with three decimals,
but where they would put it on the other side of the least score: a
record of 0.79961604 under a least score of 0.8 is written with all
its digits, and not as 0.800. A result of a PDF file some of whose pages
were not read says which. Clicking a card opens the preview panel at
the right, with the file, the score, the lines and the text: the
lines of prose that a file wrapped are joined, a line of 48
characters or more going on in the next, and code is not wrapped but
scrolled. Which preview a record has is chosen by that place
(`Row::kind`): its text for a text and a page, a picture, the cells
of a sheet, a passage of a document, whose paragraphs are wrapped
and not joined, or the rows of a table. A picture, the cells and
the rows are not in the record, which has their place alone: they
are read from the copy of the file that the index keeps
(`work::shown`, by `index::original` of aildb), on a thread of
their own, so an index that was moved from its directory shows them
still. A line says that the preview is being read, and what was
read for a record that is not in view any more is let go. What is
read is of a state of the index, a number that the window counts up
when a target is opened, a search is done, which refreshes the index
of a directory, a run of the Index view ends or a file is checked:
the preview and the small pictures that the window has are let go
then and read again, and what was read of a state before comes to
nothing, so a file that was written again is not shown as it was.
A record has the version of its file, the SHA-256 that the manifest
of the index said of it when the record was read, and its preview
and its small picture are read from a copy of that version alone:
a result of an earlier search, selected after its file was written
again and searched, has a line that says so over its excerpt as it
was found, which is what `Copy` takes, and not the cells of now
beside it; a small picture that was made stays that of its version,
and is held while a result has it, in the turns in view or in those
put away for a source: a session that is cleared and a source that
is removed let go of theirs, and one that is made after its result
went is not kept.
A search that refreshed the index of a directory has the browser
let go of the page and the record it had read, which are of the
index of before: it reads the index again at once if it is in view
when the search ends, and when it is opened next otherwise.
It reads the page it had and has the record that was selected
selected again, by its name, if the page has it still: a search that
changed nothing of the page changes nothing of what is selected.
A search whose session was cleared by `New search` while it was
under way shows nothing of what it found and has refreshed the index
all the same: when it ends, the window does the same for the browser
if the index of the source of the search is that of the one in use,
as it is where one is a directory and the other the file of its
index or another name of that file, a symbolic link or a hard link
(the crate `same-file` asks the system whether two paths are one
file: it is asked when the search ends and when a source is opened
while the search is under way, since a run that takes records out
of the file and then writes the index again as a new file leaves a
hard link with the file it wrote before), lets go of a page that
is being read then and reads it again, and leaves the turns and the
status of the new session as they are; a search of another source
changes nothing of the browser.
One preview is read at a time, and one set of small pictures made:
of records that are selected one after another while one is read,
the one in view when it ends is read then and those between never,
so that no more than two pictures are made their points at once. Where the
index keeps no copy, as one made with the store off, or the copy
cannot be read, a line says why, over the text and the place that
the record has in any case. A picture is drawn in the pane, fitted
to it with its proportions and never larger than it is; `Zoom`
makes it one that the wheel zooms, up to sixteen times, and the
pointer pans, and `Fit` the fitted one again, as another record
does, in the search and in the browser alike. A record of a
recording or of a video has an interval where another has lines:
`speech, 0:01:05–0:01:20` for what is said in it, with what was
heard as its text, wrapped as prose, and `scene, 0:02:00–0:02:30`
with `frame at 0:02:01` for what a video shows, which has no text. A
time is hours, minutes and seconds, the thousandths left out: the
second an interval begins in and the one by which it has ended. The
tags of the preview go on in a second line where the pane is
narrow, beside its buttons. The preview of a scene draws its frame,
as the model was given it, which `Zoom` zooms as a picture. It is
read from the copy of the video that the index keeps, as every
other preview is, so an index that was moved from its directory
draws it, and so does one whose video was written again or is
gone. Of an index that keeps no copy, it is read from the video in
the directory of the index, and only if the file there has the sum
that the index says of it: the file is opened once, summed, and
read for its frames as it is open, so a file that takes its name
meanwhile is not the one that is drawn, and one that is written
on the way is refused. An index that is not in its directory, a
video that is gone, one of other bytes and one that was written
while it was read each have a line that says so, over the
interval, which the record has in any case. Every frame before it
is decoded, so the frame of a late scene of a long video takes as
long as the video up to it; a card has no small picture of a scene
for that reason. A preview whose record is not in view any more,
or whose pane was closed, is told to end, while the video is
summed and before each packet of it is decoded, and the record in
view is read when it has: one preview is read at a time still. An
executable without the decoders of video draws no frame and says
so. Its points are made on the thread that reads it, by the crate
`image` with the readers of PNG and of JPEG alone, a side of more
than 2048 points made smaller, and a picture that would take more
than 512 MiB to make is not drawn, with a line that says so. The
card of a result that is a picture has it small at its left, 96
points a side at the most, made the same way once the results are
there. The rows of a sheet are drawn as a grid under the name of the
sheet and its cells: the letters of the columns and the first row
of the sheet, the headings, stay in view while the rows under them
are scrolled, and go sideways with them; each row has its number at
its left, the rows of the record are marked, a cell is 150 points
wide and its text is cut at that, a cell of more than 10 characters
or of more than one line, or with a tab or another control
character, which is drawn wider than a letter, says its beginning in
a tip under the
pointer, up to 8 lines and 600 characters, and a press of such a
cell has its whole text under the grid, under the name of the cell,
in a pane of 180 points at the most that is scrolled, until the
cell is pressed again, **Close cell** is, or another record is in
view, and a line says so where the
sheet has more rows or columns than are shown. Until the cells are
read, and where they cannot be, the pane has the text of the
record. A passage of a document of Word is drawn under the heading
of its section, in larger letters, which is written once also where
the text of the record begins with it, and each of its paragraphs
is wrapped at the width of the pane. The rows of a table of a
document are drawn by the same grid, in the order of the document,
under the heading and the number of the table, with the first row
of the table as the headings and no letters over the columns.
`Copy` there copies the text under its file and its lines
or page, and `Open file` opens the file with the program of the
system, which is not told the line. Re-submitting with an empty
composer after changing options re-runs the previous query. A
question asked of a directory that has no index is answered by a card
that says so, with a button that opens Index.

**Index.** For a directory: card-grouped settings for the GGUF model
file (typed or chosen via `Browse`), document and query prefixes, each
on one line, with a line feed written `\n`, a carriage return `\r`, a
tab `\t` and a backslash `\\`, as the prefix of Qwen3-Embedding has a
line feed before `Query:`, the
device that computes (`Computed on`: those that the engine of the
executable finds, as `aildb devices` lists them, or the one llama.cpp
chooses), chunk line and byte limits, and checkboxes for keeping
text, groups, and 8-bit integers, as `aildb index` takes them. The
device is that of the runs and of the questions of every directory.
It can be chosen while a search goes: the window does not wait for
the model that the search has, which goes when the next search finds
it on another device than its own.
The inputs reflect what the existing index holds. **Index directory**
runs `aildb index` with a live progress bar and file/chunk counters,
and says at the end what it did in sentences: the day and the hour
of the run in UTC, the passages and the files of the index and its
size, the files that were new, changed and gone, what the model
embedded, and the PDF files some of whose pages were not read, each
with those pages. The files that a reader could read nothing of, a
picture that the engine could not read among them, are counted in
the last sentence and listed under it, each as its path and why, in
a list of 168 points at the most that is scrolled where they are
more; a run that found nothing changed lists them still, since the
index says them, and a file that is read again is listed no more.
A search of a directory refreshes its index first, and may meet such
a file with no run of this view: its turn says the same count and
list, read from the index that was searched, where it found nothing
too. The turn says as well how many pictures the refresh left out
because the model of the index was given no projector, and that one
is named in this view, how many recordings and videos it left out
because the index has no model of speech, and the tracks of
recordings and videos that the index has a part of alone, each with
its path, `sound` or `pictures` and why; a search that was told not to refresh says
neither count. What the last run of this view said is put away when a search
wrote the index since, or failed and may have, since the index is
not as that run left it.
While a recording is heard the line of the progress says how much
was, as `1:02:05 heard`, which goes on where the files and the
chunks stay. A run that heard says for how long, and the tracks of
recordings and videos that have records and were not read whole,
whichever run read them, follow the files that could not be read,
under a sentence of their own and in a list as theirs. A search
says them of the index it searched, of a directory or opened as a
file.
**Stop** ends a run before its next part: a
run publishes after each 1024 chunks or so, and what it published is
the index, whole; the chunks of the interrupted part are embedded again
by the next run. A run is of the target it was started for: when
another target is opened, or its own is taken off the list, the run is
stopped in the same way, since nothing would show it or stop it from
then on, and what it says after that is not shown.

**Browser.** Verifies the target index file whole, as `aildb check`
does, displays the report in a stats grid (the model and what is put
before a document and a question, the lines and bytes of a passage,
the numbers of a vector, how a score is read, the records, and why an
index has no groups: a part is cut into them from 1024 records on),
and lists records 200 per
page beside a full document preview pane. Chevron icon buttons turn
pages without re-checking the file, and **Check file** re-runs the
full check.

**Build.** Form card for `aildb build`: JSON Lines records file,
optional binary32 vectors file, output `.aildb` path (each with a file
picker icon button), dimension, distance measure, 8-bit integers, and
groups. The built file becomes the active target.

**MCP.** Ready-to-copy cards for connecting AI clients to the active
target via `aildb mcp`: Claude Code, Codex (`~/.codex/config.toml`),
and JSON (`mcpServers`), indented, each with a `Copy` icon button that confirms
with a check icon once copied. The line for Claude Code is one for
a shell: a path that has a space or another character a shell reads
is in single quotes: for a shell of POSIX, and on Windows for
PowerShell, where a path keeps its backslashes and a `$` in it is
no variable; a quote in the path is written as each of the two
reads one. The command prompt of Windows reads no single quotes, and
the line is not for it. The other two are text of TOML and of JSON.
The command named is `aildb`: the
executable of that name beside `aildb-desktop` if present, otherwise
the name alone; when none is beside it and none is in a directory of
`PATH`, a line above the cards says that a client will not find the
command. This executable is not a server.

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
needs on the system. The engine of speech of aildb, whisper.cpp, and
its decoders of video, OpenH264 and the decoder of VP9 of libvpx, are
compiled with it by a C and a C++ compiler: the features `whisper`
and `video`, those of aildb, which are on unless they are turned off
(`cargo build --release --no-default-features --features llama` has
neither). The features `cuda`, `vulkan` and `metal` are those of
aildb too, for a graphics card
(`cargo build --release --features vulkan`). `build.rs` gives the
executable the revision of its sources, from the variable
`AILDB_DESKTOP_REVISION`, from a file `REVISION` beside `Cargo.toml`,
which `tools/dist.sh` writes, or from git, and that of the engine
from `Cargo.lock`.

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
`tests/window_score.rs` draws a search whose nearest record is below
its least score. Each test that draws the window is a file of its
own, and so a process of its own: two renderers at a time in one
process ended with a fault of the memory in a run of two threads,
whose cause is not known.
`tests/settings.rs` tests `gui.json` and which model a new index is
offered, and `tests/command.rs` starts the executable with an
argument. `tests/work.rs` has what the window says of a record, of a
run and of a number, the joined lines of a preview, the place and
the kind of preview of a record of each format, and which
devices an engine takes and why it has not another.
`tests/preview.rs` has what a preview reads from the index, with a
workbook, a document of Word and a picture that `tests/common`
writes: the headings, the rows of a record and the five before
and the twenty after them of a sheet of 61 rows, the rows of a table, the
bytes of a picture, the same from an index that was moved and whose
directory is gone, a passage under its heading, a picture made small with its proportions, the
small pictures of a target that was closed let go, a picture zoomed
and fitted again by another record, the line of an index that keeps
no file, and a
window that is given what was read for a record after another was
selected or the preview was closed, in the search and in the
browser. It has a run of the Index view with the inputs as the index gave
them, after which the picture is found and drawn as before, a run
with another model, which says the picture that was left out, and
one whose projector is gone, which leaves the file as it was.
It has a picture written again between two searches of the same
question, of the same size and of another, with what was read
before given to the window last, and four records selected while
the first is read, of which the first and the last alone are.
It has two searches of a workbook with a quantity written again
between them, after which the result of the first has its excerpt
and the line and that of the second its grid, and a picture
written again and searched while the browser has it selected, after
which the browser reads again by itself and has the new size in
its record and in its picture.
`tests/window_preview.rs` draws them with the simulator: a picture
of 2600 by 1300 points, which a line says is being read, then made
2048 by 1024 and fitted, zoomed by its button and fitted again; a
sheet of 60 columns and 81 rows, of which forty columns are shown
with the line that says so; a passage that is drawn after what was
read for the table before it came late; the table; the picture and
the cells from an index that was moved and whose directory is gone,
in the browser; and the line of an index that keeps no file.
`tests/media.rs` has the interval, the kind and the text of a record
of a recording and of a video, from a search and from the records
of the file, with a recording and a video of `tests/media`, which
`tools/media-fixtures.sh` of aildb wrote, and `tests/window_media.rs`
draws a result of each. `tests/media.rs` has also a run without a
model of speech and with one, named in the window and kept for the
next directory, and a video whose sound is of Opus, of which the run
and a search say the track; `tests/window_index_media.rs` draws the
Index view of such a directory, with the line of a run that hears.
`tests/media.rs` has the frame of each scene too, of its colour,
from an index that keeps the bytes of its files and from one that
does not, and what is said of an index that was moved, of a video
that is gone and of one of other bytes.
`make
shots` writes each as a PNG file. A view is drawn twice there: the
renderer gives a picture of 2 MiB of points or more to a thread of
its own and draws it in the frame after, which a window is told to
draw. `tests/evidence.rs` has the questions that come back with their
source, a least score and what is below it, a refresh that another
writer leaves no room for, a directory without an index, the status
of each tool, the feed that follows a new turn from its end alone,
and a device of the settings that the engine has not, before a
search with Index never shown and before a run, beside one that it
takes and that stays; these two are of a build with `llama`, whose
engine lists its devices, and a build without it has in their place
that the device stays where nothing is listed
(`cargo test --no-default-features --features fake-embedder`, which
`make test` does not run).
All but the two of `gui.json` and of the command use the engine of
the tests.

On 2026-12-15 `make test` and `make shots` passed on Linux (x86-64),
and the views that `make shots` wrote were looked at, those of the
previews among them. No preview was looked at in a window on a
screen: the wheel and the pointer on a zoomed picture, and the two
scroll bars of a grid, were moved by nobody, and the tip of a cell,
which is of 2026-12-16, was shown by no test of the repository. The
pane of a cell that was pressed is drawn by `make shots`, and was
looked at there on 2026-12-16; its scroll bar was moved by nobody. The native
dialogs of the system were not opened by a test, `Open file` started
no program in one, and nothing was run on Windows or macOS.

## A package tried by hand

What is done with the package of a release before it is published,
on each system it is for:

1. `aildb-desktop --version` says the version of the window, that of
   the engine and the two revisions, and the window says the same
   under its sidebar.
2. A directory that has no index is added: Index opens, with the
   model of the installer or the one used last, and the line that
   says which.
3. **Index directory**, then the sentences of the run; a PDF file
   with a page that is not read is named with that page.
4. A question in Search: the model and the line of the score, a
   result opened, `Copy` and `Open file`.
5. A least score that nothing reaches, and `Show them anyway`.
6. Another source and back: the questions of the first are there.
7. MCP: a line copied and given to a client.

On a display that is served by VNC (Xvfb or Xtigervnc), a window
manager of X11 runs beside the window: without one the window is
not given the focus, and the composer takes no key.
