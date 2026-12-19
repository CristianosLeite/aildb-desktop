# BACKLOG

What is done, newest last. What is left is in [TODO.md](TODO.md).

- [x] The window as a program of its own (2026-12-06): the sources
  of `src/gui` of aildb at its revision `808d5c6`, with its tests,
  as the package `aildb-desktop`, which names aildb as a dependency
  and calls its library. The executable takes no command and opens
  the window; on Windows it is a program of the desktop. The MCP
  view names the command `aildb`, the one beside the executable or
  the name alone. What the window did before that day is in
  `docs/BACKLOG.md` of aildb, under its step 8.
- [x] AI-harness interface redesign (2026-12-13): warm dark and light
  custom theme (`src/theme.rs`), vector icon library drawn on iced's
  `canvas` (`src/icons.rs`), collapsible sidebar with icon actions and
  tool navigation, always launching directly onto the text interaction
  screen (`Search`) with a centered welcome state, floating rounded
  composer, collapsible search options, conversational query-and-results
  feed, collapsible document preview panel, and card-based Index,
  Browser, Build, and MCP views.
- [x] An installer (2026-12-13): the package `aildb-installer` of
  `installer/`, which puts the window and the command `aildb` on a
  machine for its user in the variant that fits the graphics card
  (the processor, Vulkan, CUDA, Metal), found by running
  `aildb devices` of a payload; fetches nomic-embed-text v1.5 and
  names it to the window, so that a first index asks for nothing;
  makes the commands found by their names and the window a
  shortcut; adds the MCP server of a directory to Claude Code and
  Codex; and takes everything away by the list it kept. Nothing is
  written before the licences of aildb, llama.cpp, the crates, the
  libraries of NVIDIA and the model are agreed to. It has a window
  of five steps in the style of aildb-desktop and installs without
  one by `--silent`. `make dist` builds the installer of a system
  with its variants in it, on Linux in a container of AlmaLinux 8,
  and `make dist-check` runs it in a container without Rust.
  [install.md](install.md) has it all, and what was not run.
- [x] The engine named by its address and its tag (2026-12-13):
  `Cargo.toml` names aildb as `git` and `tag = "v0.3.0"`, and
  `Cargo.lock` has its revision; no checkout of aildb is beside this
  repository for a build, for `make dist` or for the workflows.
- [x] The version 0.1.0 released (2026-12-13): the tag `v0.1.0`
  names the merge `644aa64`, and its release has the five
  installers and the two payloads of CUDA that the workflow
  `release` built for that merge, each with its SHA-256. The
  installer for Linux x86-64 of the release fetched the variant of
  CUDA from it ([install.md](install.md)).
- [x] The engine at its tag `v0.3.1` (2026-12-14): `Cargo.toml`
  names the tag and `Cargo.lock` has its revision, `38814ca`. The
  engine reads a PDF file page by page and takes a file of any
  length. `make test` passed with it on Linux x86-64.
- [x] The version 0.1.1 released (2026-12-14): the tag `v0.1.1`
  names the merge `2131228`, which has the engine at its tag
  `v0.3.1`, and its release has the five installers and the two
  payloads of CUDA that the workflow `release` built for that
  merge, each with its SHA-256.
- [x] The version 0.1.2 released (2026-12-15): the tag `v0.1.2`
  names the merge `434d302`, which has the engine at its tag
  `v0.3.2`, and its release has the five installers and the two
  payloads of CUDA that the workflow `release` built for that
  merge, each with its SHA-256.
- [x] What the validation of 0.1.1 found in the window (2026-12-15),
  with the engine of aildb 0.3.2:
  - A search of a directory whose index another writer has is made
    on the index as it was published last, and its turn says so.
  - The device that computes is chosen in Index, of those the engine
    finds, and kept in `gui.json`.
  - A turn names the model and says how a score is read; the preview
    copies a text under its file and its lines or page, and opens
    the file with the program of the system.
  - The pages of a PDF file that were not read are in the sentences
    of a run and on a result of that file.
  - `--version` and the sidebar say the version of the window, that
    of the engine and the revision of each; `docs/desktop.md` has
    the steps of a package tried by hand.
  - The feed goes to a new turn from its end alone, and keeps its
    place through another tool and a collapsed sidebar.
  - A least score in the options: a turn that nothing reaches says
    so, and shows the ranked results when it is asked to.
  - The label at the top right counts "1 record", and is shown in
    the view of its tool alone; a failure is gone when Index opens.
  - The questions of a source stay with it and come back with it.
  - What is set in the options is shown beside the composer, with
    one action that clears it, and the button is named for it. The
    composer stays at the bottom and has the focus.
  - A result has its lines or page and its language, without what
    its title has; a run of Index is said in sentences with its day.
  - Browser names the model and the prefixes, its figures in plain
    words, and why an index has no groups.
  - The JSON of the MCP view is indented, and the view says when no
    `aildb` is beside the executable or in `PATH`.
  - The preview joins the lines that a file wrapped and scrolls
    code.
  - A directory without an index opens on Index, which offers the
    model of the installer or of the directory indexed last and
    says which; a question asked of it is answered by the window,
    with a button to Index.
- [x] The model by the device (2026-12-15): the installer fetches
  Qwen3-Embedding-0.6B of 8 bits with a variant for a card and
  nomic-embed-text v1.5 with that of the processor, each at a
  revision and by its SHA-256, shows the licence of the one it
  fetches, and names it to the window with its prefixes, its name
  and whether it is for a card. The prefixes of a file that is
  named are those of the model the file says it is
  (`general.architecture`, `general.name`), not of its name. The
  Index view of a directory without an index says which model it
  offers and why (`docs/install.md`).
- [x] A prefix on one line (2026-12-15): the inputs of Index have a
  prefix as one line, a line feed written `\n`, a carriage return
  `\r`, a tab `\t` and a backslash `\\`, and the index is given the
  prefix that the text says. The prefix that Qwen3-Embedding asks
  before a query has a line feed in it, which the input drew as
  two lines cut by its border, in the window of 0.1.2.
- [x] A card of less than 4 GiB is not taken (2026-12-15): the
  installer takes the variant of CUDA or of Vulkan without a choice
  only for a card of 4294967296 bytes of memory or more, which
  `nvidia-smi` and `aildb devices` say; a card of less is offered
  with a line that says so, can be chosen or named with
  `--variant`, and the processor is taken with its model. A person
  reported that the variant of Vulkan ran no model on a notebook
  with a GeForce MX110 (`docs/install.md`). A line of `nvidia-smi`
  that is no name and memory, as a warning of the driver, is of no
  card, and the line of a small card says its memory and not what
  is taken.
- [x] A device that the engine has not (2026-12-15): a device of
  `gui.json` that the engine of the executable does not take, as
  `Vulkan0` after an installation of the variant of the processor,
  is let go before a search and a run of the index, with a line
  that says why; one that it takes stays (`docs/desktop.md`).
- [x] The preview of a record chosen by its source (2026-12-15): a
  row has the file and the place that the library of aildb 0.4.0
  says of its record (`index::source`), the lines of a text, the
  page of a PDF file, the cells of a sheet, the blocks or the rows
  of a table of a document of Word under their heading, or the size
  of a picture, and `Row::kind` says which preview it has. The
  title, the place and the tags of a card are written from it, and
  the previews of prose, code and PDF passages are as they were
  (`docs/desktop.md`).
- [x] What a preview shows read from the index, apart
  (2026-12-15): the picture, the cells of a sheet and the rows of a
  table of a record are read from the copy of its file that the
  index keeps, on a thread of their own, the rows of the record
  with five before and twenty after them and at most forty columns. What
  was read for a record that is not in view any more is let go,
  and where the index keeps no copy or it cannot be read a line
  says why over the text and the place of the record
  (`docs/desktop.md`).
- [x] A picture in the preview and on its card (2026-12-15): a
  result of PNG or of JPEG is drawn in the pane by the image widget
  of iced, fitted with its proportions, and `Zoom` makes it one
  that the wheel zooms and the pointer pans, `Fit` the fitted one
  again; its card has it small. The points are made by the crate
  `image` on the thread that reads the copy of the index, a side of
  at most 2048 points in the pane and 96 on a card
  (`docs/desktop.md`).
- [x] The rows of a workbook as a grid (2026-12-15): the preview of
  a record of a sheet draws its rows and the five before and the twenty
  after them under the name of the sheet and the cells, with the
  letters of the columns and the headings kept in view over the
  rows that are scrolled, the number of each row, and the rows of
  the record marked (`docs/desktop.md`).
- [x] A passage and a table of a document of Word in the preview
  (2026-12-15): a passage is drawn under the heading of its
  section, each paragraph wrapped, and the rows of a table by the
  grid of a workbook, in the order of the document, under the
  heading and the number of the table, the rows of the record
  marked (`docs/desktop.md`).
- [x] The previews drawn by the simulator and written by `make
  shots` (2026-12-15): `tests/window_preview.rs` draws a picture of
  more points than the pane, fitted and zoomed, a sheet of more
  columns and rows than a grid shows, a passage and a table of a
  document, one result after another, an index that was moved from
  its directory, and an index that keeps no file. A grid has the
  five rows before those of the record and not twenty, so that they
  are in view when it is drawn, and its lines are of one height
  (`docs/desktop.md`).
- [x] The projector of a model of images chosen in the window
  (2026-12-16): the Index view has an input for it under the model,
  with a dialog of the system, and a run names what the input has,
  so a new index made in the window has its pictures and an input
  that was emptied asks for an index without them. `gui.json` keeps
  the projector of the directory that was indexed last, which a
  directory without an index is offered while its file is there
  (`docs/desktop.md`).
- [x] The whole of a cell of a grid that is cut (2026-12-16): a cell
  of more than 10 characters, or of more than one line, says the
  whole of it in a tip under the pointer, up to 1200 characters
  (`docs/desktop.md`).
- [x] The whole of a cell of many lines (2026-12-16): a tip is drawn
  within the window and is not scrolled, so a cell of 75 lines ended
  at the edge of the window with no sign. A tip says the first 8
  lines and 600 characters of a cell and then `…`, and a press of
  the cell has its whole text under the grid, in a pane that is
  scrolled (`docs/desktop.md`).
- [x] The files that a run could not read, said with why
  (2026-12-16): since the engine goes on after a picture that it
  cannot read, a run that ended well said nothing of the file. The
  sentences of a run count the files of which a reader read nothing,
  and the Index view lists each under them as its path and the
  reason the engine gives, after a run that changed nothing too
  (`docs/desktop.md`).
- [x] The files that the refresh of a search could not read
  (2026-12-16): a search refreshes the index of its directory, and
  a picture that could not be read then left a turn with no record
  and no word of why, while the Index view still had what its last
  run said. The turn of a search says the files and the reasons that
  the index it searched names, and the report of the Index view is
  put away when a search wrote the index since (`docs/desktop.md`).
- [x] The pictures left out, said on a search (2026-12-16): a
  directory of pictures indexed with a model of images and no
  projector has no record, and a search of it said that nothing
  matched and no more. The turn says how many pictures were left
  out for the lack of a projector and where one is named
  (`docs/desktop.md`).
- [x] A model that embeds pictures, offered by the installer
  (2026-12-16): the installer fetched a model of texts alone, so
  the pictures of a directory were found only by whoever had the two
  files of a model of images. The step of the options offers
  Qwen3-VL-Embedding-2B with its projector in the place of the model
  of texts of the variant, and `--picture-model` does without a
  window; each model has about what is fetched for it said before it
  is, from the bytes of its files, as `about 1.9 GB, in two files`.
  Both files are fetched, checked by their SHA-256, kept and taken
  away as the one file of a model of texts is, the licence of the
  pair is agreed to apart, and `gui.json` names the model with its
  projector, which the Index view offers a directory that has no
  index (`docs/install.md`, `docs/desktop.md`).
- [x] The model asked for as what will be indexed (2026-12-16): the
  step of the options had the models as a row of four badges with
  the model of texts taken, so a person went on without saying what
  they would index, and a row grows too wide with a further kind.
  The step asks `What will you index?`: texts and documents always,
  and pictures as a question that is answered yes or no, from which
  the model follows; a line says what is fetched and about how much,
  for both models before the answer; `Install` waits for the answer
  and a line beside it says what is missing; a file on the disk and
  no model are a small line under the question, with a way back
  (`docs/install.md`).
- [x] The files of a model looked at again when their turn comes
  (2026-12-16): whether a file was the installation's to fetch was
  asked of both files of a model before the first was fetched, so
  a file that was put under the name of the projector meanwhile was
  written over, listed and taken away with the installation, and a
  projector of someone else that was moved away was named in
  `gui.json`. Each file is asked again right before it is fetched,
  a file that is fetched as a new one takes its name only while no
  file has it, and both are read for their sums before the settings
  are written (`docs/install.md`).
- [x] A file of a model that is another by the end is not listed
  (2026-12-16): the model that was fetched was listed in the
  manifest at once, and stayed listed when the last look at the two
  files found another file under its name, put there while the
  projector was fetched: no settings were written, and the removal
  took that file of someone else away. When a model is not installed
  each file of it that the manifest lists is read, and one that is
  gone or is another is taken out of the manifest before it is
  saved; one that is still the file that was fetched stays
  (`docs/install.md`).
- [x] The part of a fetch that left none is not listed
  (2026-12-16): the name `<name>.part` was put in the manifest
  before a file was fetched and stayed there when the fetch failed,
  also where the server answered 404 before anything was written or
  the bytes were not the file and were taken away: a file that
  someone wrote under that name later went with the installation.
  A fetch says whether its part is there when it ends
  (`fetch::tried`), and the name is taken out of the manifest where
  it is not; the part of a fetch that was stopped or interrupted
  stays listed (`docs/install.md`).
- [x] A part that someone began before the first byte is left
  (2026-12-16): the name of the part was looked at before the server
  was asked, and the part was opened to be made or emptied once the
  server answered, so a fetch of someone else that began under that
  name in between was written over, given the name of the file and
  said to be installed. A fetch is told whether a part that is there
  is its own (`fetch::How`), which the installation says of one that
  a manifest lists; any other part is made with `create_new`, and a
  name that is taken is an error that leaves the file and lists
  nothing, for the one file of a model as for a projector
  (`docs/install.md`).
- [x] A part that was moved while it was fetched is not listed
  (2026-12-16): a fetch that was stopped or interrupted said that
  it left its part once it had opened one, also where the file it
  wrote had been moved away by then: the name stayed in the manifest
  with no file, or with another, and a removal took away what had
  it. A fetch keeps the file it opened and says that it left a part
  only while the name of the part is the one of that file (the
  crate `same-file`); a fetch that came to its end looks before and
  after it reads the sum, and gives the name of the model to nothing
  else (`docs/install.md`).
- [x] A file of a model that is released unread is named
  (2026-12-16): a file of a model that could not be read when the
  model was not installed was taken out of the manifest, and the
  installation said only why the model failed: more than a gigabyte
  stayed that no removal takes away, and nothing said where. A
  line names the file and says that a removal leaves it
  (`docs/install.md`).
- [x] A model that was changed since it was installed stays
  (2026-12-16): the removal took away whatever file was under the
  name of a model that the manifest listed, and an installation
  over another wrote over it where it was not the file that is
  fetched, so a model that a person had changed, or put there in
  the place of the other, was lost. The manifest keeps the SHA-256
  of each file of a model (`sums`), and the file is removed or
  written over only while it has that sum; otherwise it stays, is
  listed no more, and a line names it. A manifest of before, which
  has no sum, has its model taken away where it is one that the
  installer offers, and an installer of 0.1.0 reads the new
  manifest as it read its own (`docs/install.md`).
- [x] A revision that cannot be fetched leaves the one that was
  installed (2026-12-16): an installation that fetched another
  revision of a model over the one that was installed, and whose
  fetch failed, compared the file that stayed with the sum of the
  revision it asked for, took it out of the manifest with its sum,
  and the next installation found a file of someone else under the
  name and asked no server. A listed file that has the sum the
  manifest kept of it stays listed, and the model is named in the
  settings only where every file has the sum that was asked for. A
  model of two files whose first file is of the next revision and
  whose second is not is named in the settings no more, with a note.
- [x] The part of a fetch is known again by what it begins with
  (2026-12-16): a part that a stopped fetch left was gone on with by
  the next installation, and taken away by a removal, by its name
  alone, so a file that someone put under that name after the
  installation returned was written to or lost. The manifest says
  what each part that it lists begins with, a number of bytes and
  their SHA-256 (`parts`): the first bytes when the fetch begins it,
  the whole part when the installation returns with it. The part is
  gone on with and taken away only while the file begins with them
  or has no byte; any other stays, is listed no more, and a note or
  a line names it. A part that a manifest of before lists is left
  too (`docs/install.md`).
- [x] The part of a fetch in a directory of its own (2026-12-16):
  the part of a file of a model was `<name>.part` beside the file,
  a name that another fetch of that file takes too, and the manifest
  knew it by what it began with. A part that was left with no byte
  was known again in every file, and a file that began as the part
  of an installer that was ended and went on otherwise was a part
  too: both were added to and taken away. The part is written in
  `models/fetching`, under a name with the start of the sum of its
  file, and the manifest says whether what it knows is the whole
  part, which is then that file only with that length and sum, or
  what the part began with, which is asked only of a file in that
  directory. A part beside its file is left where it is, listed no
  more and named in a note, and is not in the way of the fetch
  (`docs/install.md`).
- [x] A revision of a model fetched beside the one that is
  installed (2026-12-16): the file of a model had the name its
  authors give it, so another revision was fetched over the one
  that was installed, the model first and its projector after it,
  and the settings named both files all along. An installer that
  was ended between the two left the settings naming a model of
  one revision and a projector of another. A file of a model is
  kept as `models/<12 of its SHA-256>/<file>`: every file of
  another revision is fetched under its own name, each is read for
  its sum, the settings are written once, and the files of the
  revision before are taken away after that, each while it has the
  sum that was kept of it. No file of a model is written over any
  more. A model under its name alone, of an installer of before, is
  kept where it is while it is the one that is asked for, and goes
  as the file of a revision before otherwise (`docs/install.md`).
- [x] The model that is said to be fetched, said once it is known
  (2026-12-16): without a window the installer printed which model
  is fetched and about how much before it installed, and a variant
  for a card that lists none here then fetched the model of the
  processor: the line said Qwen3-Embedding-0.6B, about 0.6 GB,
  where nomic-embed-text v1.5, about 84 MB, was fetched. The
  installation says the model it fetches right before the fetch,
  and the command line and the step of the installation in the
  window show that (`docs/install.md`).
- [x] A part that is gone on with is said to be begun, before a
  byte is added (2026-12-16): an installation that returned with a
  part said its whole length and sum, and the next went on with it
  and added bytes while the manifest still said that length. An
  installer that was ended then left a part that was longer than
  the manifest said, which the installation after it took for the
  file of someone: it asked for the part to be moved away and
  fetched nothing. Before the first byte is added the manifest now
  says that the part begins with what was left, as it says of a
  part that is begun, and an installation that returns says the
  whole of it again (`docs/install.md`).
- [x] The path of a model that an index was made with stays
  (2026-12-16): with the same bytes under the name alone and under
  the name of the revision, an installation of the same model took
  the file under the name alone, wrote the settings for it and took
  the file that was installed away, and an index that named that
  file could not be refreshed. The place that an installation
  listed is the place of the model while its file is there, and a
  copy under the other name is neither used nor removed. And the
  files of the revision before stay when another revision is
  installed, listed still, with a note that names them and says how
  much they are, since an index reads the model where it was made
  with it; `--drop-old-models` takes them away (`docs/install.md`).
- [x] A file of a model that is there is read twice (2026-12-16):
  an installation over a model that is there read each file for its
  SHA-256 when it chose its place, twice when it looked at what is
  its own to fetch, and before the settings, 1.9 GB each time for
  the model of pictures. The sum of the
  first read answers what is asked until the last, which is made
  anew right before the settings are written
  (`docs/install.md`).
- [x] The variant of CUDA is fetched into a directory of the
  installer (2026-12-16): the window and the command line fetched
  its archive to a name in the directory of temporary files, went
  on with whatever was under the name of its part, removed that
  when its sum was another, and wrote the archive over whatever had
  its name. It is fetched into `aildb-installer` among the caches
  of the user, with a record of the archive and of its part: a part
  is gone on with only while it is the one the record says was
  left, an archive is used only with its SHA-256, a file of someone
  under either name stays and is named in the error, and the
  archive takes its name only where nothing has it. A fetch has no
  way left to go on with a part by its name alone or to write over
  a file: `fetch` and `fetch_new` are gone (`docs/install.md`).
- [x] The record of a fetch of CUDA is written only where it is the
  installer's (2026-12-16): a file under the name of the record
  that could not be read as one, or that was of another archive,
  was taken for no record, written over by the next fetch and
  removed once the variant was installed. A record is made only
  where nothing has its name and written again only while it is
  the one that was read or written last; any other file there
  stays, the variant is not fetched, and the error names the file
  (`docs/install.md`).
- [x] What is taken away of the fetch of CUDA is what was fetched
  (2026-12-16): once the variant was installed the archive and the
  record were removed by their names, so a file that someone put
  under one of them while the files were written went with them.
  The installation keeps the file of the archive that it read, and
  the bytes of the record that it wrote, and takes each away only
  while the name is still of that file; another stays, with a note
  (`docs/install.md`).
- [x] The room on the disk asked before the files are written, with
  a margin (2026-12-16): the files of a variant, hundreds of
  megabytes for CUDA, were unpacked whatever room the disk of the
  installation had, and the fetch of a model was let go on a disk
  with exactly its bytes free. Before a file is written the disk
  is asked for the bytes of the files of the payload, which the
  archive says, the uninstaller and a margin of 32 MiB; too little
  is an error with the numbers and nothing is written. The same
  margin is asked for before a model or the archive of CUDA is
  fetched (`docs/install.md`).
- [x] What a fetch left is said, and is taken away when asked
  (2026-12-16): the part of a fetch that was stopped or cut stayed,
  hundreds of megabytes of the variant of CUDA or of a model, and
  nothing said where or how much, nor took it away. The note of
  the model, the error of the variant in the window and a line of
  the command line say the path of the part and its bytes.
  `aildb-installer --clean-cache [--dir DIRECTORY]` takes away the
  parts, the archives and the records that are the installer's by
  what a record or the manifest says of them, prints each file
  that it removed or left, and why, and touches no other file
  (`docs/install.md`).
- [x] The files of a revision before are said in one line
  (2026-12-16): every installation after a revision of a model was
  kept named each of its files again in a note, and neither the
  note nor `--help` said what `--drop-old-models` does to an index.
  One note says how many files stay and about how much they are on
  the disk, with their paths only in the installation that made
  them the files of before; it and `--help` say that the option
  takes away the files of the model that is installed, each while
  it is the file that was installed, and that an index of one is
  then given its model again (`docs/install.md`).
- [x] What an installer and a window of 0.1.0 do with an
  installation of this version is written (2026-12-16): a second
  copy of the model under its name alone, a manifest without sums,
  settings of a model of pictures saved without `projector` and
  `name`, and a changed model removed without a line, as they were
  seen on Linux, and what is to be done before going back
  (`docs/install.md`).
- [x] The room on the disk asked before a model is fetched
  (2026-12-16): a model was fetched whatever room the disk had, and
  a disk that filled ended the fetch of 1.9 GB with the error of
  the write. The installer asks the system what the user can still
  write where the models are, and fetches nothing where that is
  less than the files that are missing, less what their parts have:
  the note says both numbers. A disk that fills during a fetch is
  said to be full, and the part stays for the next time. The
  variant of CUDA is asked for in the same way
  (`docs/install.md`).
- [x] What is said to be fetched is what is missing: over an
  installation that has the files of the model, the step of the
  options said `Download:` and the size of the whole model, the
  step of the installation ran `Fetching the model` while it read
  the files, and the command line printed that the model is
  fetched. The installation says the model once the files that are
  there were read, with the size and the names of those that are
  missing, or that the model is installed already and nothing is
  fetched, under the part `Checking the model that is installed`;
  the step of the options says the same from the manifest and the
  length of each file, without reading one (2026-12-17,
  `docs/install.md`).
- [x] A record of a recording or of a video says its interval
  (2026-12-18): the engine is followed at a revision that has timed
  results, `64a8764`, and Search and Browser say of such a record
  whether it is of what is said or of a scene, from which second to
  which, and the time of the frame of a scene, as the library says
  them; what was heard is the text of the record
  (`docs/desktop.md`).
- [x] The Index view names a model of speech (2026-12-19): an input
  beside the one of the projector, kept in `gui.json` for the next
  directory, by which what is said in recordings and videos is
  indexed. The line of a run says how much was heard, a run and a
  search say the recordings that were left out for the lack of a
  model and the tracks that were not read whole, and an executable
  without the engine of speech or the decoders of video says what
  it does not index. **Stop** ends such a run as any other
  (`docs/desktop.md`).
- [x] The preview of a scene draws its frame (2026-12-19): read
  from the video in the directory of the index, off the thread of
  the window and let go of when another record is in view, as every
  preview is, if the file there is the one that was indexed; where
  it is not, a line says why and the interval stays
  (`docs/desktop.md`).
- [x] A search of an index opened as a file says the tracks that
  were not read whole, as a search of its directory does
  (2026-12-19).
- [x] The frame of a scene is read from the copy of the video in
  the index, so an index that was moved draws it; from the
  directory, the file is opened once for its sum and its frames;
  and the preview of a record that is not in view is told to end
  (2026-12-19, the engine at `84c50e6`, `docs/desktop.md`).
- [x] The window of the installer has an icon on Linux, by a
  desktop entry that is there while the window is open
  (2026-12-19, `docs/install.md`).
- [x] The installer offers a model of speech (2026-12-19): a line
  of the step of the options and `--speech-model`, Whisper small
  for the processor and Whisper large-v3-turbo of 5 bits for a
  card, each with its size, what it asks of a machine and its
  licence, agreed to by itself; fetched beside the model and kept
  in the settings as its `speech_model` (`docs/install.md`).
- [x] The note of a model that was not fetched names the parts of
  its own files alone (2026-12-19, `docs/install.md`).
- [x] A fetch that was ended asks no server, and the model of
  speech is not begun after it: its note says that it was stopped
  (2026-12-19, `docs/install.md`).
- [x] The models are a step of the installer, before the options:
  no step is longer than the window, which is 900 by 720 again
  (2026-12-19, `docs/install.md`).
