---
title: The installer
last-verified: 2026-12-19
sources: docs/install.md, installer/, tools/dist.sh, Containerfile, .github/workflows/release.yml
status: current
---

# The installer

`aildb-installer`, the package of `installer/`, puts the window and
the command `aildb` on a machine in the variant that fits its
graphics card, fetches an embedding model, makes the shortcuts, adds
the MCP server to the clients and takes all of it away again. What
follows was chosen on 2026-12-13 and waits for review.

- **In this repository, a package of its own.** The installer
  installs the window and the command together, and draws its window
  with the palette, the styles and the icons of aildb-desktop, so it
  is a member of this workspace, which names aildb as a dependency.
  It has no embedding engine in it, and the feature `window` keeps
  the libraries of a window out of the tests of what needs none: a
  test executable is 80 MB with it off and 370 MB with it on.
  Rejected: in the repository of aildb, which has no window and no
  dependency of one.
- **Nothing is compiled on the machine of the user.** llama.cpp is
  compiled when a release is built, once for each system and card,
  and the installer takes the variant that works. A build on the
  machine would need CMake, a C++ compiler, libclang and the toolkit
  of the card, minutes of a processor, and would fail in ways an
  installer cannot mend.
- **The variant is found by trying it.** The payload of Vulkan is
  unpacked to a temporary directory and its `aildb devices` is run:
  a card it lists is a card it computes on. `nvidia-smi` says
  that a card is of NVIDIA. The order is metal, cuda, vulkan, cpu,
  the person can take another, and a variant that does not start
  after it is installed gives way to the one of the processor.
  Rejected: reading the loader of Vulkan or the driver, which says
  what is installed and not what works.
- **A variant for a card is taken only for a card of 4 GiB**
  (2026-12-15). `cuda` and `vulkan` are the variant taken without a
  choice only where a card has 4294967296 bytes of memory or more:
  `nvidia-smi` is asked for the name and the memory of each card
  (`--query-gpu=name,memory.total`) in the place of `-L`, and
  `aildb devices` of the payload of Vulkan says the memory of what
  it lists. A card of less is offered, said to have less than
  4 GiB, and can be chosen or named with `--variant`; the processor
  is taken, and with it the model of the processor. The reason is a
  report of that day: on a notebook with a GeForce MX110 the variant
  of Vulkan did not run a model for the memory of the card. What it
  printed was not kept, so the limit stands on the report and on the
  length of the model for a card, 639150592 bytes, and not on a
  measurement; the run is to be made again with its output kept
  (`docs/TODO.md`). A card that says no memory (0) and the variant
  of Metal are taken as before. Rejected: refusing the variant for
  such a card, since a smaller model that a person names may fit it.
  Waits for review. A line of `nvidia-smi` is a card only where it is
  a name, a comma and a memory that is a number or `[N/A]`: a line
  without a comma was a card that says no memory, so a warning of
  the driver before the answer had CUDA taken for a card of 2 GiB.
  The line of a small card says its memory and not that the
  processor is taken, which was false beside a large card that
  Vulkan lists; the mark of a variant says what is taken. It is
  said after the name of each small card, in brackets: said once
  after all the names, it was also of a part of the processor that
  Vulkan lists beside the card, whatever its memory. A small card
  is said to be small also beside a card that the variant is taken
  for: left out there, nothing said that it is below the limit.
- **The variants of the processor, of Vulkan and of Metal are in
  the installer; the one of CUDA is fetched.** Its executables have
  the libraries of CUDA in them and are hundreds of megabytes each.
  The address, the size and the SHA-256 are compiled in, and a file
  on the disk stands in for the fetch.
- **Both executables are built from this workspace.**
  `cargo build -p aildb-desktop -p aildb` compiles llama.cpp once
  for the two, and they are of one `Cargo.lock`, which is also the
  one `THIRD-PARTY` is written from.
- **For the user, with no administrator.** Every place is one of
  the user who installs: no prompt for a password, and a removal
  that needs none. Rejected: a package of each system (deb, rpm,
  msi, pkg), which is one format and one tool for each, installs for
  the machine and cannot choose a variant by trying it.
- **The removal undoes a list.** `installed.json` has every
  directory, file, link, line, value and server that was written, in
  its order, and nothing that is not in it is touched. Rejected:
  removing the directories by their names, which takes what a person
  put there.
- **One installer in a directory at a time, by a lock that the
  system lets go.** An installation over another keeps a file beside
  the manifest by which the next start undoes it if it was ended;
  that start cannot tell an installer that was ended from one that
  is at work, so both hold a lock of the directory, a file beside
  it that is locked as aildb locks an index (`File::try_lock`) and
  taken away at the end. Who finds it held ends with status 5. On
  Unix the name is taken away while the file is locked, and who
  locks a file looks whether it is still the one of the name; on
  Windows the file is opened so that it cannot be taken away while
  it is open. The file is made exclusively and has a line that
  says what it is, written before the file has the name (a file
  beside it that is linked to the name, `fs::hard_link`, which takes
  no name that is taken and follows no link; where the file system
  gives no second name nothing is installed, rejected being a file
  made and then written, which an installer that is ended leaves
  empty and unusable); one that is there without that line, or a link,
  is someone else's and stops the installer. The directory is
  resolved, every link followed, before its lock and its manifest
  are named, so that two names of one directory have one lock; on
  Windows the prefix `\\?\` of a resolved path is taken off, since
  it goes into `Path` and a shortcut. Chosen on 2026-12-13. Rejected: a file made and
  removed, with the number of the process in it, which stays after a
  kill and needs a way to ask whether a process lives; a lock in the
  home of the user, which a directory that is named does not need
  to have; a lock in the directory itself, which is made and taken
  away under it.
- **The licences are agreed to before anything is written.** One
  agreement for aildb, llama.cpp and the crates, and one each for
  the libraries of CUDA and the model where they are taken; the
  library refuses to install without them, not the window alone.
  `THIRD-PARTY` is written by the build from `cargo metadata`.
- **The model is pinned.** nomic-embed-text v1.5 of 4 bits, by a
  revision of its repository, its size and its SHA-256, so that
  what is installed is what was looked at; the fetch goes on from
  where it was cut. It is a default and not a part of aildb: `gui.json`
  names it and a person names another.
- **The model follows the variant** (2026-12-15).
  Qwen3-Embedding-0.6B of 8 bits is fetched with a variant for a
  card and nomic-embed-text with that of the processor, each pinned
  in the same way: the first finds more of what is asked in other
  words and is several times slower on a processor
  (`docs/evaluation.md` of aildb). The variant says whether a card
  computes, since one is chosen for a card that `aildb devices`
  listed. The prefixes of a file that a person names are chosen by
  `general.architecture` and `general.name` of the file, which a
  reader of some forty lines takes from its first keys, and not by
  its name. `gui.json` is given the name of the model and whether
  it is the one for a card, which the window says. Rejected: one
  model for every machine, and asking the engine for the metadata,
  which loads the model. Waits for review.
- **A model of pictures is a choice, in the place of the model of
  texts** (2026-12-16). The engine embeds pictures with a model of
  two files, and the installer fetched none, so a person who wanted
  the pictures of a directory found had to find the pair. The step
  of the options offers Qwen3-VL-Embedding-2B of 4 bits with its
  projector of 16 beside the model of texts of the variant, and
  `--picture-model` does without a window. It is an alternative and
  not an addition, since the pair embeds texts too and two models
  would be two downloads for one index. Nothing takes it but that
  choice: it is 1.9 GB where the models of texts are 84 MB and
  0.6 GB, and a picture costs seconds and gigabytes of memory on a
  processor (`docs/embedding.md` of aildb). The files are a
  conversion to GGUF that gorse-io publishes, since Alibaba Cloud
  publishes none, pinned by a revision, their sizes and their
  SHA-256 as the others are; the licence names the model, its
  authors and that repository. It is given no prefix, which is how
  `docs/evaluation.md` and `docs/index.md` of aildb measured it. It
  is no model for a card (`Offered::card` is false), so the model of
  the processor does not take its place where a variant does not
  compute on a card. Whether it is refused or warned about with the
  variant of the processor or a card of little memory is not
  decided, and nothing refuses it. Waits for review.
- **What is fetched is said before it is** (2026-12-16). The step
  named the model that is chosen with its bytes, and nothing of the
  other. It says of each model it can fetch, whichever is
  chosen, about what is fetched, in one line since the model is
  asked for as what will be indexed: megabytes without a fraction
  below a hundred, gigabytes with one decimal from there on, of
  powers of ten, computed from the bytes of the files
  (`model::about`, `Offered::size`), and the sum for the pair, said
  to be in two files. `--help` and the line that `--silent` prints
  before a fetch say the same. The window says pictures of PNG and
  JPEG, which is what the engine reads, and that the pair is larger
  and slower, with no figure of the speed, since none was measured
  beside the models of texts. The agreement to the licence stands
  over the note of the model that is chosen: with the card of a
  program that has the name of a command over it, the note pushed
  the agreement out of a window of 900 by 720. Rejected: the size
  on the button of each choice, which made a row wider than the
  window.
- **The model that is said to be fetched is the one that is**
  (2026-12-16). The command line printed its line of what is
  fetched from the model that was asked for, before the
  installation began; a variant for a card that lists none here
  has the model of the processor fetched, so the line said 0.6 GB
  of one model where 84 MB of another were fetched, and the notes
  that say so come after the installation. The installation says
  the model itself (`Said::Model`, its name and `Offered::size`)
  from the choice it fetches, after the devices were asked and
  right before the first file; the command line prints its line
  from that, and the step of the installation in the window shows
  it under the part that runs while a fetch has bytes to show. The
  step of the options said both models already, the other as the
  one that is fetched if the variant does not compute on a card.
  `Said` is no `Copy` since then. The line is said also where both
  files are there and nothing is fetched. The wording in the window
  waits for review.
- **What is said to be fetched is what is missing** (2026-12-17).
  Over an installation that had the model of pictures, the step of
  the options said `Download: Qwen3-VL-Embedding-2B, about 1.9 GB,
  in two files`, the step of the installation ran the part
  `Fetching the model` while it read the two files for their sums,
  and the command line printed that the model is fetched: nothing
  was. The installation now says the model once the first look at
  its files is done (`the_files`): `Said::Model` with the size of
  the files that are missing (`Offered::still`), which names them
  where the others are there, or `Said::There` where none is
  missing. Until then, where a file is under one of the names, the
  part is `CHECKING`; the parts of `FETCHING` are said only where
  something is fetched, or where a file that was there is gone by
  its turn. A model whose look fails is said whole, so that the
  line and the note that follows are of the same model. The step
  of the options asks `install::there`, the manifest of the
  directory of the files and the length of each file, and reads no
  file: the step is drawn from it at every event, and a read of 1.9
  GB there would hold the window; what it says is checked by the
  installation, and the line says so. Rejected: a file that no
  manifest lists said to be installed by its length alone, since
  nothing says whose it is and the installation reads it before it
  uses it; and the sums read when the step opens, for the seconds
  it takes. The agreement to the licence of the model is asked for
  also where nothing is fetched, as before. The manifest is read
  at each draw of the step, which was not timed.
- **The model is asked for as what will be indexed** (2026-12-16).
  The step had a row of four badges, `Texts`, `Texts and pictures`,
  `A file on this disk` and `No model`, with the first taken: a
  person agreed and went on without saying what they meant to work
  with, and a row of badges grows wider than the window with each
  further kind of file. The card asks `What will you index?` in
  lines one under another, built from a list of kinds
  (`wizard::Kind`), of which there is one, pictures: texts and
  documents are a line that is always so, and each kind is a line
  with `Yes` and `No`, neither taken at first. A box that is ticked
  was not taken for it, since one that is not ticked does not tell
  no from no answer. The model follows from the answers
  (`Wizard::chosen`): the one of texts of the variant, or the pair
  that embeds pictures. One line says what is fetched and about how
  much, for both models before the answer, so that it is given
  knowing them. `Install` waits for the answer and for the licence,
  which is asked again when the answer is another, and a line
  beside the button says what is missing (`Wizard::waits`): the
  step said nothing of why its button gave nothing before, so the
  line is for every reason of the step, and beside the button it is
  in the window however far the step is scrolled. A file on the
  disk and no model are a small line under the question, `Other:`,
  which puts the question aside and has a way back that keeps the
  answer. Nothing is answered from an installation that is there:
  the step takes nothing else from one, the variant neither. The
  command line asks nothing and is as it was. Rejected: the row of
  badges; and to answer no for a person, which is the row again.
  The wording waits for review.
- **A model of two files is installed when both are there**
  (2026-12-16). Each file is fetched as the one file of a model of
  texts is, with its part, its sum and its entry of the manifest,
  the model first; both names are looked at before either is
  fetched. `gui.json` is written once both are there, with
  `projector`. A projector that is not fetched is what a model that
  is not fetched was already: a note, no `gui.json`, an
  installation that is whole. The file of the model stays, listed
  as kept, so the next installation fetches the projector alone and
  a removal takes it away. Rejected: to take the model away when
  the projector fails, which fetches 1.1 GB again at the next try;
  and to name the model in `gui.json` without its projector, which
  gives the window a model of images that leaves every picture out.
- **A file of a model is looked at again when its turn comes, and
  a new one never takes the name of another** (2026-12-16). Whether
  a file is this installation's to fetch was asked of both files
  before the first was fetched and kept: after the minutes of that
  fetch a file that someone had put under the name of the projector
  was written over, listed as kept and taken away by a removal, and
  a projector of someone else that was gone by then was named in
  `gui.json`. The first look stays, so that nothing is fetched for a
  model whose other file cannot be written; each file is asked
  again right before it is fetched; and before `gui.json` is
  written both are read once more for their sums. A file under a
  name that no installation listed is published by `fetch_new`,
  which makes the name as a hard link of the part
  (`std::fs::hard_link`) and then removes the part: `link` and
  `CreateHardLink` refuse a name that is there, where `rename`
  replaces it on Unix. It is one call of the standard library on
  every system, so there is no module for a platform. A name that
  an installation listed is still renamed over, since that file is
  the installation's to write again. Where the file system makes
  no hard link (FAT, exFAT) the name is looked at and the part
  renamed, which leaves the gap; that waits for review. Rejected:
  `renameat2` with `RENAME_NOREPLACE`, which is of Linux alone and
  needs its own call on the two others; and a file made with
  `create_new` and copied into, which shows the name before its
  1 GB is whole. The publication was run on Linux alone.
- **The manifest lists a file of a model only while it is that
  file** (2026-12-16). A file was listed as kept once it was
  fetched, and the manifest was saved as it was when the model
  failed later: the last look at the pair found another file under
  the name of the model, put there while the projector was fetched,
  wrote no settings, and the removal then took that file away. When
  the files of a model were not all fetched, or the last look finds
  one that is not the file of the model, every file of it that the
  manifest lists is read, and one that is gone, is no regular file,
  cannot be read or has another sum is released
  (`Manifest::release`) before the manifest is saved. That holds
  for a file that an installation before this one listed as well.
  A file that is still the one of the model stays listed, so the
  model whose projector failed is found by the next installation
  and taken away by a removal. A file that cannot be read is
  released and not kept: a removal that leaves a gigabyte of the
  installation is the lesser harm beside one that takes a file of
  someone else. Since the same day a note of the installation names
  such a file and says that a removal leaves it, so that a person
  can take it away. The sum is read, 1.1 GB where the model of
  pictures came and its projector did not, since the size and the
  time of a file do not say what is in it. Rejected: to remember the size and the time of the
  file that was published and compare those, which another file can
  have; and to release nothing and have the removal compare sums,
  which the manifest had no sum for then. What stayed, a file that
  is changed after the installation ended and a name that the next
  installation writes over, is the next decision.
- **The manifest keeps the sum of a file of a model** (2026-12-16).
  A file that is kept was taken away by the removal, and written
  over by an installation whose model has other bytes under that
  name, whatever was in it: a model that a person changed after the
  installation, or put there, was lost, and the installer had
  nothing to know it by. The manifest has a member `sums`, the
  SHA-256 by the path of each file that `Manifest::kept_as` lists:
  a file of a model once its fetch read its sum, and one that an
  installation listed and that is found to be the file that would
  be fetched. `undo`, which the removal, the end of an installation
  over another and a failed installation all take a file away by,
  reads a file that is kept and leaves it where its sum is another
  or it cannot be read, with a line. An installation reads a listed
  file when its turn comes (`held`): the file that would be fetched
  is kept, one with the sum of the manifest is fetched over, and
  any other is released and stops the model. The fetch is given
  that sum (`fetch::How::over`) and reads the file again before it
  renames the part over it. A listed file that is gone is released
  and fetched as a new one. The sums are a member beside the
  entries, and not a field of the entry `kept`, so that the entries
  are as an installer of 0.1.0 wrote and compares them: it reads
  the file and ignores the member. Only the files of a model have a
  sum: the payload is written again by every installation, and a
  part has no known bytes. A manifest without sums is one of
  before: its file that is kept is the installation's where it has
  the sum of a model that the installer offers (`model::sums`,
  which `uninstall_knowing` replaces for a test, since no test has
  a file with a pinned sum), and a part, known by the end of its
  name, goes as before. A model that an older installer fetched
  from another revision than is offered now stays, with the line:
  the safe way. Rejected: the size and the time of the file, which
  another file can have; and to take a file of a manifest of before
  for the installation's whatever it is, which is what lost a
  changed file. What stayed, the part of a fetch that an
  installation listed, which was taken away and gone on with by its
  name alone, is a decision below. What stays: a file of the
  payload is written over and removed as every installer did.
- **Whose a file is, and whether the model is whole, are two
  questions** (2026-12-16). After a fetch that failed `claims`
  compared each listed file with the sum of the revision that was
  asked for and released one that had another. The file of the
  revision that was installed, which the fetch of the next one had
  not touched, has another: it lost its entry and its sum, and the
  next installation took it for a file of someone else and stopped
  before it asked the server, for ever. `claims` now releases a
  listed file only where it has neither the sum that was asked for
  nor the sum that the manifest kept of it (gone, changed,
  unreadable), and still returns the first file that has not the
  sum that was asked for: the settings are written only where it
  returns none. The settings are not touched by an installation
  that wrote no file, so they name the model that was installed.
  Where it wrote one file anew and the model is not whole (the
  model of pictures with the next model and the projector of
  before), `forget` takes the member `model` out of `gui.json` if it
  names one of the files, with a note. Rejected: to fetch every part
  first and give the names together, which is the right order and a
  larger change of `the_files`, and still two renames; and to leave
  the settings, which would have the window load two files that were
  never published together.
- **A part is known by what it begins with** (2026-12-16). The part
  of a fetch that an installation listed was the installation's by
  its name: the checks of the fetch hold while the file is open,
  and between two runs someone can move the part away and put a
  fetch of their own under the name, which the next installation
  wrote to, and whose bytes it then found not to be the file and
  removed, and which a removal took away. The manifest has a member
  `parts`, by the path of a part a number of bytes and the SHA-256
  of that many bytes from its start (`Manifest::part_as`,
  `Manifest::own_part`, `fetch::sha256_of_start`). What is kept is
  the start and not the sum of the file because the installer is
  not always there when the fetch ends: the window is closed, or
  the process is ended, while bytes come. So the fetch says the
  first bytes that came before it writes them
  (`fetch::tried_marking`), and the part of a process that was ended
  begins with them and has more; an installation that returns with
  the part reads it and says the whole of it, which is the stronger
  mark. A fetch that goes on only adds, so the mark stays true, and
  one that begins the part again, where the server gives the whole
  file, marks it again. `ours` asks `own_part` for a listed part
  before anything is fetched, and `undo` before it removes one; a
  part that is not the one is released and left, with a note or a
  line. A file with no byte under the name is the installation's
  whatever is said of it, since nothing is lost with it: that is
  the part between its making and its first bytes. A part of a
  manifest of before, of which nothing is said, is left: the safe
  way, as for a model with no sum, and here nothing can stand in
  for the mark, since no part has a pinned sum. The crate `sha2` is
  a dependency of the installer for the sum of bytes that are not a
  whole file; it was in the tree through aildb. Rejected: the sum
  of the whole part alone, written when the installation returns,
  which leaves the part of a closed window unknown and a model that
  is not fetched again until the part is removed by hand; the
  length and the time of the file, which another file can have; and
  the identity of the file on its file system, which a copy or a
  restore changes and Windows says in another way. What stays: a
  fetch by another program of the same file under the same name
  begins with the same bytes, and where the installer was ended
  before it said the whole part, such a fetch is taken for the part
  and gone on with, which gives it the bytes it would fetch, or
  taken away by a removal; and between the look at the part and the
  opening of it there is a moment in which the name can change.
- **The part of a fetch is listed only while the fetch left it**
  (2026-12-16). The part is put in the manifest before it is
  written, so that an installer that is ended leaves nothing
  unlisted, and the entry stayed when the fetch returned an error.
  A server that answers 404 before the part is opened and a sum
  that is another, after which the part is removed, left the name
  listed with no file under it, and a removal took away what
  someone wrote there later. `fetch::tried` returns, beside what
  `fetch` and `fetch_new` return, whether the part is there by what
  the fetch itself did: it was there when the fetch began or the
  fetch opened it, and the fetch neither gave it the name of the
  file nor removed it. The installation releases the entry where
  that says no. Rejected: to look whether a file has the name of
  the part once the fetch returned, which takes a file that someone
  put there in between for the part; and an error of a type of its
  own that carries it, which every caller of `fetch` would unpack.
  The part that was there when the fetch began is taken for the
  installation's, since `ours` refused one that no manifest listed
  a moment before.
- **A part that no installation listed is made, never opened**
  (2026-12-16). `ours` refuses a part that is there and that no
  manifest lists, and the fetch then asked the server and opened
  the part with `create` and `truncate` once the answer came: a
  file that another program put under that name while the server
  took its time was emptied, written, given the name of the model
  and listed. The installation tells the fetch whether the part is
  its own (`fetch::How::own`, a part that the manifest listed
  before this fetch). One that is its own is opened when the fetch
  begins, before the server is asked, and written through that
  handle, from where it ended or from its start; one of no bytes is
  as any other. Without it a part that is there when the fetch
  begins is an error before the server is asked, and the part is
  made with `create_new` when the first byte is to be written, which
  fails where a file has the name: the error says that the file was
  left as it is, the fetch says that it left no part, and the entry
  is released. `fetch` and `fetch_new`, which the payload of CUDA
  is fetched with into a directory of the installer's own, take a
  part that is there as theirs, as before. Rejected: to make the
  part before the server is asked, which leaves a file of no bytes
  to take away again after a 404, by its name.
- **The part of a fetch is the file that was opened** (2026-12-16).
  `fetch::tried` said that a part was left once the fetch had
  opened one, and a fetch that was stopped after its part was moved
  away kept the entry of a name that no file had, or that a file of
  someone else had: a removal took that away. The fetch keeps the
  handle of the part until it returns, and a part is left only
  where the name of the part is no link and names the file of that
  handle. Whether two are one file is asked of the crate
  `same-file`, which compares the device and the inode on Unix and
  the volume and the index of the file on Windows; it was in the
  tree of the dependencies already, by aildb, and is one call on
  every system, so there is no module for a platform. A fetch that
  came to its end asks the same before and after it reads the sum
  of the part by its name, so the sum is of the file that was
  written, and a part that is another by then is an error that
  takes nothing away and names nothing. Between that look and the
  name that is given, a hard link or a rename by the name, a file
  can still be put there: the last look at the files of a model
  reads the sums again and releases what is not the file. It was
  run on Linux alone. Rejected: to compare the device and the
  inode with `std::os::unix` and leave Windows without the look,
  whose standard library has no stable name for the index of a
  file; and to read the sum from the handle, which says nothing of
  what the name is given to.
- **The part of a file of a model is in `models/fetching`**
  (2026-12-16). The part was `<name>.part` beside its file in the
  directory of the models, and the manifest said what it began with.
  Four changes in a row each closed one way in which the file under
  that name is another by the time it is used, and each left one: a
  record of no bytes is the start of every file, and the start of a
  part that an installer left when it was ended is the start of
  every other fetch of that file, which a browser or `curl` writes
  under the same name. The name was the fault: it is one that other
  programs take. The part is now
  `models/fetching/<12 of the sum>-<name>.part`, in a directory that
  the installation makes, and the manifest says of each part
  whether what it has is the whole part (`whole`): then the part is
  that file only with that length and sum. What a part began with
  is the record of a fetch that was ended, and is believed only of
  a file in that directory. A part beside its file is never gone on
  with nor removed, with a note or a line that names it, and does
  not stop the fetch, which writes elsewhere. The directory is in
  the one of the models, and not in the one of the files, because
  the two are on different file systems on macOS and the file takes
  its name as a second name of the part, without a copy. The name
  has the sum so that the part of another revision is not gone on
  with. Rejected: to keep the part beside the file and say more of
  it in the manifest (a sum of every block, a sum when the process
  ends, which it cannot say when it is killed): what is written
  after the last record is never known, so a removal either loses
  bytes of someone or leaves the bytes of the installation. Rejected
  too: to leave every part of an installer that was ended, which
  fetches 1.9 GB again and leaves a file that nothing takes away.
- **A part that is gone on with is a part that is begun**
  (2026-12-16). The record of a part that an installation left is
  its whole length and sum, and a file of another length is not
  that part. The next installation adds to it, so from its first
  byte the record was false, and an installer that was ended while
  it added left its own part under a record that refused it: the
  installation after it asked a person to move the file away. The
  record is made one of what the part begins with (`whole` false,
  the same bytes and sum) in `fetched`, after `ours` read the part
  and before the fetch is called, so nothing is read for it; an
  installation that returns reads the part and says the whole of
  it, as before. Rejected: to have the fetch say so when the server
  answers 206, which is later and reads the part once more for a
  sum that the manifest has.
- **The files of a revision before stay** (2026-12-16). An index
  has the path of its model in its configuration
  (`aildb::index::state::Config::model`), and the window gives a
  refresh that path (`Indexing::of` in `src/work.rs`); the engine
  compares two configurations by the SHA-256 of the model
  (`Config::same_records`), not by the path. So a model whose file
  is taken away leaves every index that was made with it unable to
  be refreshed until a person names another file, and where that
  file is another revision everything is embedded again. The
  installer cannot know the indexes of a machine. Two things follow.
  The place that the manifest lists for a file of the model is the
  place while the file is there, and a copy of the bytes under the
  other name (the name alone, or the directory of the revision) is
  not chosen in its place: `place_of` took the copy under the name
  alone first, and `retire` then removed the file that was
  installed. And `retire` leaves the files of other revisions,
  listed, and says in one note how many they are and about how
  much; a removal takes them, and `--drop-old-models`
  (`Asked::drop_old_models`) has `retire` do what it did. The note
  named every file at every installation; since the same day it
  names them only where `the_model` found a file of now that the
  manifest did not keep before (`newly`), which is the installation
  that made the others the files of before, and the manifest has
  the paths after that. Nothing new is kept in the manifest for
  it, whose paths are given another name when the directory is
  moved (`rebase`). The size is the one of the files on the disk,
  with no read of a gigabyte for a note, so it counts a file that
  was changed since, which `retire` with the option would leave;
  the note says "as they are on the disk now". The parts
  of other revisions go either way. Rejected: to remove by default
  and say how an index is moved to the other model, which breaks
  the refresh of every index at once and costs an embedding of
  everything, for 1.9 GB of disk; to look for indexes, which are in
  any directory. The window has no control for it yet.
- **A file that is there is read twice** (2026-12-16). `place_of`,
  the two calls of `ours` for each file and `claims` each read a
  file of the model for its SHA-256. An installation keeps the sums it read (`Sums`
  in `install.rs`), a file once, and `place_of` and `ours` ask
  there first; `claims` reads anew whatever is kept, since it is
  the look right before the settings are written and the fetch of
  another file took minutes meanwhile. What the sum of the first
  read decides in between is only that a file is not fetched and,
  for a listed one, that its sum is in the manifest, and the last
  read takes both back for a file that is another. Each read is
  said (`Said::Read`), which a test counts and the window does not
  show. The part of a fetch is still read each time it is looked
  at: a part that is another by the time it is added to loses
  bytes, which no later look gives back. Rejected: to take the
  size and the time of a file for its sum, which say nothing of
  what is in it.
- **The payload of CUDA is fetched into a directory of the
  installer** (2026-12-16). `Wizard::asked` and `payload_of` of
  `main.rs` named `aildb-cuda-<sum>.tar.gz` in `std::env::temp_dir()`
  and called `fetch::fetch`, which took a part under that name as
  its own and renamed the part over the archive: the two things
  that the fetch of a model had stopped doing. `cache.rs` keeps the
  archive, its part and a record in `system::cache`, a directory of
  the installer among the caches of the user (`XDG_CACHE_HOME` or
  `~/.cache`, `~/Library/Caches`, `%LOCALAPPDATA%`), made with the
  mode 0700 on Unix. Nothing is installed yet when the payload is
  fetched, so there is no manifest to say what the part is: the
  record is a file beside it, with the sum of the archive and the
  `Left` of the part, written before the first byte, before a byte
  is added to a part that was left, and when the fetch returns.
  `cache::installed` takes the archive and the record away after an
  installation that was made; what a fetch that is never gone on with left
  stays until a person removes it. Rejected: a directory with a
  name that is drawn for each run, which has no fetch to go on
  with after hundreds of megabytes; the directory of the installation, which is
  not there, nor chosen, when the window fetches; another name for
  the archive where its name is taken, which leaves the file of
  someone and a copy of the payload that nothing names.
- **The record of the payload of CUDA is the installer's only by
  what is in it** (2026-12-16). `cache::fetched` read a record that
  it could not parse, or that named another sum, as no record, and
  `record` then renamed a new one over it. `Record` of `cache.rs`
  reads the file once: nothing under the name, or a record with
  exactly the members `sha256` and `part` whose sum is the whole
  sum of the archive; anything else is an error that names the
  file, before the archive or the part is looked at, so that the
  variant is not installed even from an archive that is there. It
  makes the file with `create_new` and writes it again only while
  the bytes under the name are the ones it read or wrote last.
  Rejected: another name for the record where its name is taken,
  which leaves a part that no record under the expected name says
  anything of.
- **The archive of CUDA is taken away by what it is, not by its
  name** (2026-12-16). `cache::installed` removed the archive and
  the record by name after the installation, minutes after they
  were read. `cache::fetched` returns `Whole`: the path, a
  `same_file::Handle` of the archive taken when it was read for its
  sum or given its name, its length, and the bytes of the record.
  `installed` takes `Whole` and removes the archive while a handle
  of its name equals the one that is held and the length is the
  same, and the record while its bytes are those; what is another
  is a line, which the window and the command line add to the notes.
  The handle is held open so that no file that is made meanwhile is
  the same file to the system; the archive is not read a second
  time, since hundreds of megabytes were read minutes before and a
  file that is written in place under the same name by someone, in
  a directory of the installer, is the one case that this does not
  see. Rejected: the length and the time of the file alone, which a
  file that is put there may have.
- **What a fetch left is said and can be taken away**
  (2026-12-16). `fetch::kept_line` is the one sentence: the path of
  the part, its bytes, that the next installation goes on from it,
  and the option that removes it. `install` adds it to the note of
  a model that was not installed for each part that the manifest
  keeps and that has a byte (`parts_kept`); `Job::run` and
  `payload_of` add it for the part that `cache::kept` says is the
  one of the record. `install::clean`, behind `--clean-cache`,
  calls `cache::clean`, which goes by the records of the directory
  of the installer and removes, for a record that reads as one and
  has the name of its sum, the part that `left` knows, an archive
  with the sum of the record, and the record; then, under the lock
  of the installation, the parts of `models/fetching` that the
  manifest keeps and `own_part` knows, releasing each, also one
  that is another file by now, which stays. The rules are those by
  which a fetch goes on with a part, so nothing is removed that a
  fetch would not have written to. It is an option of the command
  line and not something an installation does by itself, since a
  part is what makes the next fetch short. Rejected: removing
  parts older than some days, which needs a clock that the files
  do not carry reliably and takes a slow connection's work away.
- **The command that takes a part away names a directory that was
  named** (2026-12-18). `fetch::kept_line` said `aildb-installer
  --clean-cache` for every part, and `--clean-cache` without
  `--dir` is of the installation of the system or of the directory
  of its executable: after a fetch that was stopped under `--dir`
  the command left the part it was said for and took one of the
  other installation away. `kept_line` takes the directory of the
  installation, which `install` gives it where `Asked::dir` is
  named, as `Places::files` has it, whole and with its links
  followed, so that the command holds from any working directory;
  it is written as one argument of a shell (`quoted`). The lines of
  the variant of CUDA name none. Rejected: naming the directory
  always, which makes the line of every usual installation longer
  for nothing.
- **A fetch of CUDA that is at work has a lock of the system**
  (2026-12-18). The record of a fetch that is at work and the one
  of a fetch that was ended are the same bytes, so
  `--clean-cache` took the part and the record of an installer
  that was still writing them away, and that installer then failed
  with status 3. `cache::hold` locks `cuda-<12>.lock` in the
  directory of the installer with `File::try_lock`, which the
  system gives up when the process ends: `fetched` takes it before
  it reads the record and `Whole` keeps it until `installed`, or
  until it is dropped; `kept` and `clean` take it for the time
  they read and remove, and where it is held `kept` says no part
  and `clean` says that the part is left to its installer. Who
  gives the lock up removes its file first, and who takes it
  checks that the name is still the file that was locked
  (`same-file`), so that two processes never hold two files of
  the one name. It is one lock for each payload and not one for
  the directory, so that a fetch of another payload is cleaned
  beside it. Rejected: the lock of an installation
  (`system::lock`), a file that stays after its process and is
  taken over by its words, which cannot tell an installer that is
  at work from one that was ended; and the lock of the
  installation directory itself, since the cache is shared by the
  installations of every directory. It was run on Linux alone.
- **A fetch never goes on by a name alone, and never writes over a
  file** (2026-12-16). `fetch::fetch` and `fetch_new`, `How::AGAIN`
  and the member `new` of `How` are gone, with the rename of a part
  over a file that is there. `How::NEW`, the one way that has a
  name, says that a part that is there is someone's; a caller says
  `own` where it knows the part by a record. The tests of the fetch
  say `own` themselves for a part they made.
- **The room of a disk is asked before a fetch** (2026-12-16).
  `system::room` says the bytes that the user can still write on
  the file system of a directory, or of the nearest one above it
  that is there: `rustix::fs::statvfs` on Unix (`f_bavail` times
  `f_frsize`), with `rustix` named as a dependency of Unix, where
  it was in the tree already, and `GetDiskFreeSpaceExW` of
  `windows-sys` on Windows, in `system/unix.rs` and
  `system/windows.rs`. `fetch::room_for` compares, and is given the
  number so that a test gives its own. `the_files` sums what is
  missing after its first look at every file, where `ours` says
  which are to be fetched, less the length of each part, and
  `cache::fetched` does it for the archive of CUDA. Since the same
  day `fetch::MARGIN`, 32 MiB, is asked for beyond the bytes of the
  files, where at first nothing was: it covers the manifest, the
  records, the settings and what a file system keeps for a file,
  and leaves room for a program that writes meanwhile; the number
  is chosen and not measured, and is said in the error. `write` of
  `install.rs` asks the disk of the directory of the files, before
  the manifest or a file is written, for the bytes of the files of
  the payload (`Payload::files`, the size of each header of the
  archive, read in the pass that reads the names), the uninstaller
  and the margin, through `payload::room_for`; the archive of CUDA
  is on the disk of the cache and is not counted. An installation
  over another is asked for all of its files, since the others stay
  until it is whole. An answer that the system does not give is no reason
  to refuse. `ErrorKind::StorageFull` on a write of the part is
  said as a full disk. The call of Windows was written and not
  run. Rejected: a crate that hides both calls, which adds a
  package to the tree for two short functions.
- **A file of a model has a name of its revision** (2026-12-16). The
  file of a model was `models/<file>`, so the next revision of a
  model was fetched over the one that was installed, file by file,
  while the settings named both. A fetch that failed after the
  first file was answered by taking the model out of the settings,
  which an installer that is ended cannot do. The file is
  `models/<12 of its SHA-256>/<file>`: a revision is fetched beside
  the other, the settings are written once every file is read for
  its sum, by one rename of `gui.json`, and what the manifest keeps
  of the same files under other names is taken away after that
  (`retire`), each while it has the sum that was kept. Nothing is
  written over, so `fetch::How::over`, `held` and `forget` are gone,
  and what is under the name of the file that is asked for and is
  another file is someone's by the name alone. The directory has
  the sum and the file its name, and not the sum in the name of the
  file, since the window shows the path and a person reads the name
  that the authors gave. A directory for each file, and not one for
  the model, since a revision may change one file of two, and the
  other is then not fetched again. A file under its name alone that
  has the sum that is asked for is the model where it is, whoever
  put it there: an installation of before is not fetched again, nor
  moved, which would leave the settings naming nothing if it were
  ended between the two. Rejected: to fetch both files to their
  parts and rename both at the end, which still has a moment
  between the two renames; and to take the model out of the
  settings before the first file is written over, which leaves a
  window that asks for a model after an installation that was only
  ended.
- **The model is that of the variant that stays** (2026-12-15). A
  variant for a card that does not compute on one here was replaced
  by the one of the processor, or stayed on the processor, and the
  model that was fetched was still the one for a card: 639 MB where
  84 would do, and several times slower for every directory. The
  installation is given the model of the processor beside the one
  that was chosen (`Asked::processor_model`) and fetches it in the
  place of a model that is offered for a card; without it none is
  fetched. The step of the options names both, so the agreement to
  the licence is to that of both, also in an installer that has no
  variant of the processor, where the variant stays and the model
  alone is another. A note says which model was chosen before it is
  fetched, and none says that it is there. A file that was named
  stays.
  Rejected: to ask again after the files are written, which the
  command line cannot. Waits for review.
- **The MCP server by the commands of the clients.** `aildb mcp`
  serves one directory or file and does not start without one, so
  the installer adds a server only for a directory that is named.
  It runs `claude mcp add --scope user` and `codex mcp add`, and
  keeps the command that removes each. Rejected: writing
  `~/.codex/config.toml` or the files of Claude Code, whose formats
  are their own to change.
- **Windows and macOS are run by the workflows alone.** The tests
  pass on the runners of both, and the workflow `release` builds
  the installer of each, installs every variant without a window,
  runs what it installed and removes it (2026-12-13, at `439697d`).
  No person used either: the registry, the shortcut, the bundle and
  the window of the installer were not looked at. The installers
  are not signed: Windows and macOS warn of a program they do not
  know.

## What is not known yet

- Whether a variant for a card computes on one on Windows and on
  the processor of ARM: the workflow builds them (2026-12-13, at
  `439697d`) on runners that have no card. On Linux x86-64 the
  variant of Vulkan was built on 2026-12-13, with `glslc` compiled
  from shaderc in the container, since AlmaLinux 8 has no package
  of it, and it computed on a card of NVIDIA. What the runner of
  Windows needs is in `docs/install.md`: Visual Studio 2022, since
  the compiler of CUDA 13.2 ends with an access violation under
  that of Visual Studio 18; Ninja; a short directory for the build;
  and the linker of Visual Studio named, before the `link` of the
  shell.
- The variant of CUDA was built on Linux x86-64 on 2026-12-13 and
  computed on a card of NVIDIA, installed from its file, and on the same
  day from the release `v0.1.0`, which the installer of that
  release fetched it from. The payload for Windows was not fetched
  by its installer.
- Which text NVIDIA asks to be shown for its libraries. Its
  agreement lists `cudart`, `cublas` and `cublasLt` among the files
  that may be distributed with an application (Attachment A, read on
  2026-12-13 at https://docs.nvidia.com/cuda/eula/index.html), on
  conditions that are the owner's to read.
- **A model of speech is a second fetch, not a second model**
  (2026-12-19). It goes through the functions that fetch the files
  of a model (`files_of`), with its own words for the parts, and is
  kept in the settings inside the member `model`, where the window
  reads it: so it is fetched only with a model, and after it. Which
  file is by the variant, as the model of texts is: Whisper small
  for the processor and Whisper large-v3-turbo of 5 bits for a
  card, the two that were chosen among the files of
  `ggerganov/whisper.cpp`; none was compared with them by a
  measure. Its question is a
  line of its own and not one with the pictures: whoever has
  recordings alone fetches no 1.9 GB of a model of images. Its
  licence is agreed to by itself. The models are a step of
  their own, before the options, so that neither step is longer
  than the window of 900 by 720 and none is moved by a bar; a
  window of 780 points, and one of 975 by 780, were tried first and
  still had the bar. What it asks of a machine is said without
  figures. Waits for review.
