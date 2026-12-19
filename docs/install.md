# The installer

`aildb-installer` puts aildb on a machine for the user who runs it:
the window `aildb-desktop` and the command `aildb`, which is the
command line and the MCP server, with what the system needs to find
them. It asks for no administrator and writes nothing outside the
directories of that user. It is the package of `installer/`, built
apart from the window, and has no embedding engine in it.

## The window

Started without an argument, `aildb-installer` opens a window, drawn
by iced with the palette, the styles and the icons of aildb-desktop.
A bar at its top names the six steps and has the switch between the
dark and the light palette; the step is below it, and at the bottom
the buttons that go back and on. A button that cannot be pressed yet
gives no message.

1. **Welcome.** What the installer does. Where an installation is
   there already, its version and variant, and a button that goes
   to its removal.
2. **Licences.** The list of what is installed with its licences,
   and the text of the one that is chosen in it. `Next` waits for
   the agreement.
3. **Graphics card.** The machine is looked at, on a thread of its
   own, and the variants are shown with what each computes on or
   why it does not work here; the one that fits is chosen. A variant
   that does not work cannot be chosen. For CUDA the licence of
   NVIDIA is shown and agreed to there, and a file can be chosen in
   the place of the fetch.
4. **Models.** The model, which is asked for as what will be
   indexed: texts and documents always, pictures and videos as a
   question that a person answers with yes or no, and speech as
   another. The first answer chooses the model that is fetched, the
   one of texts of the variant or the one that embeds pictures as
   well, which is said with about what is fetched for it and has
   its licence to agree to; a file on the disk, or no model, is
   taken in the place of an answer. The second fetches a model of
   speech beside it. `Next` waits for the answers and the
   agreements, and the step says beside the button what it still
   waits for.
5. **Options.** The directory of the files, whether the commands
   are found by their names, whether a shortcut is made, and the
   directory and the clients of the server of MCP. A program that
   has the name of a command already is said there, with the choice
   to give it another name. `Install` waits for the directory.
6. **Install.** The part that is running, and for a fetch a bar and
   its bytes; the fetch of the model can be passed over, and the
   one of CUDA stopped. Then what was installed and each line the
   installation said, with a button that starts aildb-desktop; or
   why it failed, from where the options are open again. Where the
   variant of CUDA could not be fetched, nothing was written, and
   the step says that its file can be named or another variant
   taken, with a button to the step of the graphics card.

`aildb-installer --uninstall` opens the window on the removal: what
is installed, what is taken away and what stays, and a button. The
installation is the one in the directory `--dir` names, or the one
the executable is the uninstaller of, as for a removal without a
window, and only otherwise the one in the place of the system; the
window that installs begins with the same directory.

An executable built without the feature `window`
(`--no-default-features`) has no window and installs by `--silent`
alone. On Windows the executable is a program of the desktop and is
given no console.

## The licences

Nothing is installed before the licences of what is installed are
agreed to: `install` writes nothing, and the fetch of CUDA asks no
server, while one that the installation needs is missing.

| What | Licence | Asked |
|---|---|---|
| aildb, aildb-desktop and the installer | Apache License 2.0, `LICENSE` | always |
| llama.cpp | MIT License, in `NOTICE` | always |
| whisper.cpp, Silero VAD, Symphonia, OpenH264 and libvpx, which hear a recording and read a video | MIT License, Mozilla Public License 2.0, BSD 2-Clause and BSD 3-Clause, in `NOTICE` | always |
| The crates compiled into the executables | each its own, in `THIRD-PARTY` | always |
| The libraries of NVIDIA CUDA | the agreement of NVIDIA for its development kits | for the variant `cuda` |
| The model nomic-embed-text v1.5 | Apache License 2.0 | when it is fetched |
| The model Qwen3-Embedding-0.6B | Apache License 2.0 | when it is fetched |
| The model Qwen3-VL-Embedding-2B and its projector, as the files of GGUF that gorse-io publishes | Apache License 2.0 | when it is fetched |
| The models Whisper small and Whisper large-v3-turbo, as the files of ggml that the project whisper.cpp publishes | MIT License, of OpenAI | when one is fetched |

The first four are one agreement, the second step of the window;
the others are asked where the variant and the model are chosen.
The agreement to the licence of a model is to that of the model
that the answer chooses then: it is asked again when the answer is
another, since the model is.
`--silent` installs only with `--accept-licences`, which agrees to
all of them, and `--licences` prints every text.

`THIRD-PARTY` is written by the build of the installer
(`installer/build.rs`) and never by hand. `cargo metadata` lists, for
the `Cargo.lock` of the build and the system that is built for,
every crate that aildb-desktop and the installer depend on as a
library; what only a test or a build script uses is in no executable
and is left out. For each crate the file has its name and version,
its licence as its manifest says it, where it is from, and the
licence files at the top of its sources; a text that several crates
have is in the file once. llama.cpp is compiled from the sources that
the crate llama-cpp-sys-2 carries, and its `LICENSE`, with that of
what it carries of others, is among the texts of that crate. A
crate whose sources have no licence file is listed with its licence
and no text.

The text of the agreement of NVIDIA is the file that
`AILDB_CUDA_LICENCE` names when the installer is built, which is to
be the one of the toolkit the variant was built with. Built without
it, the installer says that the libraries are distributed under
that agreement and where it is read,
https://docs.nvidia.com/cuda/eula/index.html. Which text NVIDIA
asks to be shown for the libraries that are passed on waits for
review.

The manifest keeps what was agreed to, by the names of the licences,
and when, in seconds since 1970.

## The MCP server

`aildb mcp` is the server of one directory or one file, and does not
start without one (`docs/mcp.md` of aildb): so the installer adds a
server to a client only for a directory that is named to it, in the
step of the options or by `--mcp DIRECTORY`, and the MCP view of
the window goes on giving the lines for any other. The clients are
Claude Code and Codex, each where its command, `claude` or `codex`,
is among those of the user. The installer writes no file of a
client: it runs the command of each,

```
claude mcp add --scope user aildb -- <files>/aildb mcp -d DIRECTORY
codex mcp add aildb -- <files>/aildb mcp -d DIRECTORY
```

after `mcp get aildb` said that the client has no server of that
name. A client that has one keeps it, and one whose command fails is
passed over, each with a line in what the installation says; so is a
directory that has no index yet, whose server starts once it is
indexed. The manifest keeps, for each client that took the server,
its command and the arguments that remove it (`mcp remove [--scope
user] aildb`), which the removal runs; a client whose command is gone
by then is passed over. An installation over another leaves the
servers with their clients, since the executable is at the same
path.

## What is installed

A payload is one variant of aildb, a tar archive compressed by gzip
whose files are at its top: the executables `aildb-desktop` and
`aildb`, `LICENSE`, `NOTICE` and `BUILD`. An installer is built with
its payloads in it: each file `<variant>.tar.gz` of the directory
that `AILDB_PAYLOAD_DIR` names when it is built, of the variants
`cpu`, `vulkan` and `metal`. Built without that variable it carries
none, and a payload is a file named by `--payload`.

A payload is read whole before anything is written. One that has an
entry that is no file or directory, or a path that leaves the
directory it is unpacked into, is refused, and so is one without
both executables.

## The variant

An executable of aildb computes on a graphics card only if it was
built for one, so a release has a variant for each: `cpu`, the
processor alone, `vulkan`, a card of any maker by Vulkan, `cuda`, a
card of NVIDIA, and on macOS the one variant `metal`. The installer
finds which fits:

- The variant of Vulkan is tried where it is. Its payload is
  unpacked into a directory of its own under the one of temporary
  files, its `aildb devices` is run, and the directory is taken
  away. It works if it lists a device that is no processor; if it
  does not start, as on a machine without the library of Vulkan, its
  first line of error is why.
- A card of NVIDIA is known by `nvidia-smi`, the command that comes
  with its driver, which is asked for the name and the memory of
  each card (`--query-gpu=name,memory.total
  --format=csv,noheader,nounits`). With one, the variant of CUDA
  works. A line of its answer is a card where it is a name, a comma
  and a memory that is a number or `[N/A]`; any other line, as a
  warning that the driver prints before its answer, is of no card.

What is taken without a choice is `metal` where the installer has
it, then `cuda` for a card of NVIDIA, then `vulkan` for a card of
its own (`"kind":"gpu"`), then `cpu`. A card that is a part of the
processor (`"kind":"igpu"`) makes Vulkan an offer, and the processor
is taken.

Since 2026-12-15 `cuda` and `vulkan` are taken without a choice only
for a card of 4 GiB of memory or more (4294967296 bytes), as the
driver of NVIDIA says it for `cuda` and as `aildb devices` says it
for `vulkan`. A card of less is as one that is a part of the
processor: its variants work, are offered and can be chosen in the
window or named with `--variant`, and the processor is taken, with
the model of the processor. The line of such a variant says after
the name of each such card, and of no other, that it has less than
4 GiB of memory, as `A small card (less than 4 GiB of memory), A
part of the processor`, also where another card has the variant
taken, as `A small card (less than 4 GiB of memory), A card`, and
not what is taken, which the mark of a variant says: beside a card of NVIDIA of 2 GiB, a card of
4 GiB that Vulkan lists has `vulkan` taken. The model that is fetched for a card is a file of
639150592 bytes, and a person reported on 2026-12-15 that the
variant of Vulkan did not run a model on a notebook with a GeForce
MX110; what its `aildb` printed was not kept, so no figure of that
run is here, and the run is to be made again
([TODO.md](TODO.md)). A card that does not say its memory, 0, is
taken as before, and so is the one variant of macOS, whose card
shares the memory of the machine.

`aildb-installer --detect` prints what was found: a line
`nvidia: NAME, MEMORY MiB` for each card of NVIDIA, and for each
variant of the installer whether it works, whether it is the one
taken, and what it computes on or why it does not.

A variant for a card is asked again once its files are written:
`aildb devices` of the executable in its place must list a card. If
it does not, what was written is taken away and the variant of the
processor is installed in its place, where the installer has it, and
a line says why. An installation that was there is the one of the
directory until the variant that stays is written: if the variant of
the processor cannot be installed either, the installation that was
there is as it was, and where there was none nothing is installed.

An installer that has no variant of the processor, as the one of
macOS that carries `metal` alone, has nothing to install in the
place of a variant. One that starts and lists no card stays then,
with a line that says so, since it computes on the processor. One
that does not start is taken away and the installation fails with
status 3: the installation that was there is as it was.

The variant of CUDA has the libraries of CUDA in it and is too
large to carry. A release has it as a file, and an installer is
built with its address, its SHA-256 and its size (`AILDB_CUDA_URL`,
`AILDB_CUDA_SHA256`, `AILDB_CUDA_BYTES`); it then offers `cuda` and
fetches the file when that variant is taken. Built without them it
offers no `cuda`, and the file is named by
`--payload FILE --variant cuda`.

The file is fetched into a directory of the installer among the
caches of the user, which the installer makes for the user alone
where the system has such a thing and which no other program
writes in: `aildb-installer` in `$XDG_CACHE_HOME` or `~/.cache` on
Linux, in `~/Library/Caches` on macOS and in `%LOCALAPPDATA%` on
Windows. It has three names there, each with the first 12
characters of the SHA-256 of the archive: `cuda-<12>.tar.gz`, the
archive once it is whole; `cuda-<12>.tar.gz.part` while it is
fetched; and `cuda-<12>.json`, a record of the sum of the archive
and of what the part is known by, as the manifest says it of the
part of a model (`bytes`, `sha256`, `whole`). A fourth name,
`cuda-<12>.lock`, is a file with no byte that an installer holds
locked by the system from before it reads the record until the
variant is installed, or its fetch has ended otherwise, and takes
away as it gives the lock up. While it is locked the other three
names are of an installer that is at work: another installer that
is asked for the variant fetches nothing, changes nothing and
fails with `another installer is fetching the variant of CUDA into
<directory>`, and `--clean-cache` leaves them. The system gives
the lock up when the process ends, however it ends, so a fetch of
an installer that was ended is gone on with, and cleaned, as
before. A part is gone on
with only where the record is of that archive and the file is the
whole of what the record says was left, or begins so where the
installer was ended while it added to it, or has no byte. An
archive that is there is used only once it was read to its end and
has the SHA-256 that is expected. The record is made only where
nothing has its name, and written again only while the file under
its name is, byte for byte, the record that the installer read or
wrote last. A file under the name of the record that is no record
as the installer writes one (its two members and no other, with
the sums as 64 characters), or that is the record of an archive
with another SHA-256 that begins with the same 12 characters, is
someone's, and so is any other file under the name of
the part or of the archive, and a name that is a link: it stays as it is, no server is asked, and the
installation fails with a line that names the file and says to
move it away. The archive takes its name only where nothing has
it, as a file of a model does. Once the variant is installed the
archive and the record are taken away, and the directory where
nothing is left in it; what a fetch that was stopped or cut left
there is said, with its bytes, and `--clean-cache` takes it away
([without a window](#without-a-window)). Each goes only while it is the file that
the installation used: the archive while its name is the one of
the file that was read for its sum, which the installer holds open
until then, and has its length; the record while its bytes are the
ones that were written last. A file that has one of the two names
by then and is another stays, and a note of the installation names
it. A fetch that was stopped or cut and an
installation that failed leave what came there for the next time,
and nothing takes it away if there is none. Until 2026-12-16 the
file was `aildb-cuda-<SHA-256>.tar.gz` in the directory of
temporary files, where every program writes: a file that was there
under the name of its part was added to, and removed when it had
not the sum, and one under the name of the archive was written
over. `installer/tests/wizard.rs` has, through the installation of
the window, a connection that is cut after 19 bytes and the fetch
that goes on from them, a file of a person under the name of the
part, with and without a record of a fetch, one under the name of
the archive, there before the fetch and put there during it, and
the archive that is expected there already;
`installer/tests/cache.rs` stops a fetch, goes on with it, puts
back the record and the part as they were while bytes were added,
and reads the record at each; it and `wizard.rs` put a file that
is no record, and the record of another archive, under the name of
the record, and `cache.rs` writes over the record while the
payload is fetched. `wizard.rs` moves the archive away once it is
unpacked and puts another file under its name, which is there
after the installation with a note, and `cache.rs` does it with a
file of the same bytes, with a record that was written over and
with one that came where none was.

## The model

aildb computes embeddings with a model file of GGUF, and the window
asks for one before it indexes. The installer fetches one of two,
by the variant that is installed, or the one that embeds pictures
where a person chose it ([a model of pictures](#a-model-of-pictures)),
into the directory `models` of the
installation, from the repository of its authors at a revision, and
takes the file only if its SHA-256 is the one below. The file is
kept under a name of its revision,
`models/<the first 12 characters of its SHA-256>/<file>`, so that
another revision of a model is never written over the one that is
installed ([the manifest](#the-manifest)):

| Variant | Model | File | Bytes | Revision | SHA-256 |
|---|---|---|---|---|---|
| `cpu` | nomic-embed-text v1.5, 4 bits | `nomic-embed-text-v1.5.Q4_K_M.gguf` | 84106624 | `0188c9bf409793f810680a5a431e7b899c46104c` | `d4e388894e09cf3816e8b0896d81d265b55e7a9fff9ab03fe8bf4ef5e11295ac` |
| `vulkan`, `cuda`, `metal` | Qwen3-Embedding-0.6B, 8 bits | `Qwen3-Embedding-0.6B-Q8_0.gguf` | 639150592 | `370f27d7550e0def9b39c1f16d3fbaa13aa67728` | `06507c7b42688469c4e7298b0a1e16deff06caf291cf0a5b278c308249c3e439` |

A variant for a card is installed for a card that its
`aildb devices` listed, or because it was named. Since 2026-12-15
the model follows it: by `docs/evaluation.md` of aildb, for
questions in Portuguese in other words than a text has,
Qwen3-Embedding found 7 of 24 at the first place and 19 within ten
where nomic-embed-text found 3 and 12, and a question took it
151.7 ms on the processor where nomic-embed-text took 17.1 ms, so
it is offered where a card computes. That choice, and a file of 8
bits where one of 4 was not compared, wait for review.

The model is the one of the variant that stays, and not of the one
that was asked for. Where a variant for a card does not compute on
one here, whether the variant of the processor is installed in its
place or it stays and computes on the processor, the model for a
card is not fetched: nomic-embed-text is, in its place. A line says
which model was chosen in the place of the other before it is
fetched, and the line of a model that could not be installed follows
it where it could not: no line says that a model is there before it
is. The step of the options names both models wherever it offers the
one for a card, also in an installer that has no variant of the
processor, as the one for a Mac with Apple Silicon, where the
variant stays and only the model is another; that the executable is
another too is said only where the installer has that variant. The
agreement to the licence is to that of both models, which is the
same. An installation that was given no model
for the processor, as the library can be asked, fetches none then,
and the window asks for one. A file that `--model` names is the
model whatever the variant. `installer/tests/detect_fallback.rs`
has a variant that does not start with both models on servers of
the test: the manifest, the file that was fetched, the prefixes and
the settings are of the processor, and the other server is not
asked; then a file of someone else where the model goes, a server
without the file and a model that is there already.
`installer/tests/wizard.rs` has an installer of one variant for a
card whose `aildb` lists none: the text of the step and the settings
after the installation name the same model.

A file is written as a part and takes its name once it is whole
and its SHA-256 is that one. The part of a file of a model is in a
directory of its own in the one of the models,
`models/fetching/<the first 12 characters of the SHA-256>-<name>.part`,
where no other program writes ([the manifest](#the-manifest) has
why); the archive of the variant of CUDA is written as
`<name>.part` beside its file, in a directory of the installer
([the variant](#the-variant)). A
fetch that was interrupted goes on
from the bytes that are there, by a request for the rest, where
what is there is known to be its own; a server
that answers with the whole file has it written anew. Nothing is
fetched over a file: a file takes its name only where nothing has
it, and one that is there with that SHA-256 is found by the
installation, which does not fetch then.

A file under the name of the model that no installation listed is
someone else's. If it is the file that would be fetched, it is used
and never written nor listed, so that no removal takes it away; any
other is left as it is, and the model is not installed. Since
2026-12-16 that is asked of each file again when its turn comes,
and not only before the first is fetched, which takes minutes for a
model of two files: a file that was put under the name of the
projector by then stops the model, and one of someone else that is
gone by then is fetched. A file that this installation fetches under
a name that no installation listed takes that name only while no
file has it: it is given the name as a second name of the part
(`link`, `CreateHardLink`), which no system makes over a file that
is there, and the name of the part is taken away then, so a file
that is put there while the other is fetched stays, with the part
beside it. On a file system that gives a file no second name the
name is looked at and the part renamed, which does not stop a file
that is put there between the two. Before the settings are written
every file of the model is read once more, and a file that is gone
or is another by then leaves the window without a model, with a
line that says which. Such a file is no file of the installation
any more, though the installation fetched it: someone took it away
or put another under its name since. Whenever the model is not
installed, for that or for any other reason, each file of it that
the manifest lists is read, and one that is gone, is no file, cannot
be read or has another SHA-256 is taken out of the manifest before
it is saved, so that the removal leaves what has the name. A file
that cannot be read may be the one that was fetched, a gigabyte
that nothing takes away any more: a line names it and says that a
removal leaves it. A file
that is still the one that was fetched stays listed, as the model
does whose projector was not fetched. `installer/tests/model.rs`
puts another file under the name of the model while the projector
is fetched, with a projector that is fetched and with one that is
not, takes the model away then, and does the same over an
installation that had the model, and reads the manifest that was
saved and the file after a removal. It also puts another file
under the name of the projector while the model is fetched and
while the projector is, and moves a projector of someone else away
while the model is fetched; `installer/tests/fetch.rs` has the name
taken at each of those moments.

The model is then named in the settings of the window, `gui.json`,
with the prefixes it asks for, its name and whether it is the one
for a card, so that the index of a directory that has none begins
with them and the window says which model it is and why
(`docs/desktop.md`). nomic-embed-text has `search_document: ` and
`search_query: `; Qwen3-Embedding has nothing before a document and
before a query the line `Instruct: Given a web search query,
retrieve relevant passages that answer the query` and, on a line of
its own, `Query:`. `--model FILE` names a file that is on the disk
in its place: it stays where it is, and its prefixes are those of
the model that the file says it is, whatever its name: a file whose
`general.architecture` is `nomic-bert` has those of
nomic-embed-text, one of `qwen3` whose `general.name` has
`embedding` those of Qwen3-Embedding, and any other has none, which
the Index view shows to be written. `--no-model` leaves the
settings as they are.

An installation is whole without the model. If it cannot be
fetched, the installer says so in a line and what it did stays; the
window then asks for a model as it did.

### A model of pictures

Since 2026-12-16 a person may take, in the place of the model of
texts of the variant, one that embeds pictures as well as texts:
Qwen3-VL-Embedding-2B, which is two files, the model and its
projector (`docs/embedding.md` of aildb). Nothing fetches it but
the word of a person: in the window the answer that pictures and
videos will be indexed, and without a window the option `--picture-model`.
Whoever takes it fetches that pair and no model of texts, since it
embeds texts too. The engine reads pictures of PNG and of JPEG, and
the step names those two.

| File | Bytes | SHA-256 |
|---|---|---|
| `Qwen3-VL-Embedding-2B-Q4_K_M.gguf`, the model, 4 bits | 1107410656 | `feec6d40b22cacd3860863fb2e2fa2c3d20e4842dd6a65f290a3d501ab44ed1e` |
| `mmproj-Qwen3-VL-Embedding-2B-F16.gguf`, the projector, 16 bits | 819395200 | `d35b24beca8f743ed2ebd56fb357881b90457d2509fea5521cd71a28378f790a` |

Both are fetched from
`https://huggingface.co/gorse-io/Qwen3-VL-Embedding-2B-GGUF` at the
revision `608fc16365b286124e1f908e2603a981a3759994`. The authors of
the model, Alibaba Cloud, publish no file of GGUF of it: these are a
conversion that gorse-io publishes, under the Apache License 2.0 as
the model is, and the licence that is shown and agreed to names
both. The two sums were computed with `sha256sum` on 2026-12-16 from
copies of the files on the disk of the machine of the tests, and on
that day `curl -sI` of the address of the model at that revision
answered with `x-linked-size: 1107410656` and that sum as
`x-linked-etag`, and `x-repo-commit` the revision. No file was
fetched from that address by the installer: the tests fetch from
servers of their own.

Since 2026-12-16 the step of the options does not offer the models
by their names: it asks what will be indexed, as lines one under
another.

```
What will you index?
✓ Texts and documents   text, PDF, Excel and Word
  Pictures and videos   PNG, JPEG, MP4, MOV, MKV and WebM    [Yes] [No]
Other: [use a model file that is on this disk] [fetch no model now]
```

The first line is no question, since every model embeds texts. The
line of pictures is one, and neither answer is taken when the step
opens, also over an installation that is there: the step takes
nothing else from such an installation either, and a model that it
fetched is found by its sum and not fetched again. The second line
was `Pictures`, of PNG and JPEG, until 2026-12-19: it names the
videos since the engine
embeds the frame of each scene of a video with the same model, and
the note of the model says that what is said in a recording or a
video takes a model of speech, which the installer does not fetch.
No to them
is the model of texts of the variant, and yes is
Qwen3-VL-Embedding-2B with its projector. A line under them says
what is fetched and about how much, before the answer for both and
after it for the model it chose, here with a variant for a card:

```
Without pictures and videos: Qwen3-Embedding-0.6B, about 0.6 GB. With them: Qwen3-VL-Embedding-2B, about 1.9 GB, in two files.
Download: Qwen3-Embedding-0.6B, about 0.6 GB.
Download: Qwen3-VL-Embedding-2B, about 1.9 GB, in two files. It embeds texts too, and is larger and slower than the model of texts.
```

and with the variant of the processor the model of texts is
`nomic-embed-text v1.5, about 84 MB`. Since 2026-12-17 the line is
of what is still fetched where the installation in the directory
of the files has files of the model: a file that its manifest
lists, under the name of its revision or under its name alone, and
that is there with the length of the model's, is not fetched, and
the line says so, for a model that is whole, for one of two files
of which one is there, and before an answer:

```
Qwen3-VL-Embedding-2B is installed already: nothing is fetched. Its files are checked when the installation runs.
Download: Qwen3-VL-Embedding-2B, about 1.1 GB, the file Qwen3-VL-Embedding-2B-Q4_K_M.gguf: its other file is installed already. It embeds texts too, and is larger and slower than the model of texts.
Without pictures and videos: Qwen3-Embedding-0.6B, about 0.6 GB. With them: Qwen3-VL-Embedding-2B, installed already.
```

No file is read for that line, since the step is drawn from it: a
file that is another with the same length is found by the
installation, which reads each file for its sum and fetches the
one that is not the model's. The line follows the directory of the
files as it is typed. It said `Download:` and the size of the
whole model whatever was installed. Under that line are the
agreement to the licence of the model that the answer chose, which
is asked again when the answer is another, and then the note of
that model. `Install` gives nothing until the question is answered
and the licence agreed to, and a line beside it says which is
missing: `Say whether you will index pictures and videos, or take another
model.`, `Agree to the licence of the model.`, and for the other
things the step needs `Name the model file.` and `Name the directory
of the files.`

A file on the disk and no model are the small line `Other:`. One
that is taken puts the question aside: its buttons give nothing, no
answer is needed, and nothing is said to be fetched; a third button,
`back to the question`, leads back to it with the answer and the
agreement it had. What each of the two does is as it was.

The question is of the window alone. A command line says what it
means by its options: `--silent` fetches the model of texts of the
variant unless `--picture-model`, `--model` or `--no-model` is
named, and asks nothing.

The figures are
computed from the bytes of the files that are fetched
(`model::about`): megabytes without a fraction below a hundred of
them and gigabytes with one decimal from there on, of powers of
ten, and the sum of the two files for the pair. That the pair is
slower is said without a figure: none was measured beside the
models of texts. The note under the agreement names the two files
with their sizes, the repository and who made the conversion.
`--help` says the three models with those sizes, and `--silent`
prints `the model <name> is fetched: <size>` before it fetches one,
of the model that the installation fetches
([without a window](#without-a-window)). The step of the
installation in the window says the same under the part that runs,
as `Download: <name>, <size>.`, while the bytes of a fetch are
shown. Where files of the model are there, the installation reads
them first, under the part `Checking the model that is installed`,
and says what is fetched once it knows: the size is of the files
that are missing, with their names, and where none is missing the
part stays, no part of a fetch is said, and the line is
`<name> is installed already: nothing is fetched.`

The two files are fetched one after the other, each as the one file
of a model of texts is: as a part in `models/fetching` until it is whole and its
SHA-256 is the one above, after what a fetch before left, and not
at all where the file is there with that sum. Before either is
fetched both names are looked at, so that a file of someone else
under the name of the projector has nothing fetched for the model
either. The model is named in `gui.json` only once both are there,
with the projector as `projector`, with no prefix and without
`card`, since it was chosen for neither a card nor the processor:
the Index view of the window then begins, for a directory that has
no index, with both inputs filled (`docs/desktop.md`). It is given
no prefix because `docs/evaluation.md` and `docs/index.md` of aildb
measured it with none; whether the instruction of Qwen3-Embedding,
or the one its authors give, finds more with it was not measured,
and waits for review.

A projector that cannot be fetched, whose sum is another, or whose
fetch is passed over is a model that was not installed: the line
says so with the reason, `gui.json` is not written, and the window
asks for a model. The file of the model that was fetched before it
stays in the directory of the models and in the manifest, as the
part of a fetch that was stopped does: the next installation finds
it by its sum and fetches the projector alone, and a removal takes
away what is there. It is not removed at once, since it is more
than a gigabyte that a second try would fetch again.

Where a variant for a card does not compute on one here, the pair
stays the model: it was chosen for what it embeds and not for the
card. Whether it should be refused, or a person warned, with the
variant of the processor or with a card of little memory is not
decided: nothing refuses it, and `docs/embedding.md` of aildb has
what a picture cost on a processor. The limit of 4 GiB
by which a variant for a card is taken is as it was. Nothing checks
the room on the disk before a fetch, of this model or of another.

A file that is already where the model goes, in the directory of
its revision, and that no installation fetched, is someone else's.
If it is the model, by its SHA-256, nothing is fetched and the
settings name it; otherwise the installer says in a line that it
was left as it is, and that the model is fetched once it is moved
away. In both cases it is in no manifest, and the removal leaves it.
A file with the SHA-256 of the model under its name alone in
`models`, where an installer of before 2026-12-16 kept it and a
person may have put it, is the model too, used where it is; any
other file under that name is not looked at, and is not in the way.
The
same holds for a part of a fetch that no installation began, also
one that is begun while this installation waits for its server: a
part that no installation listed is made by the fetch when the first
byte comes, and only where no file has its name
(`OpenOptions::create_new`), so a file that was put there since the
names were looked at is not written over. The installer says in a
line that it was left as it is, and lists neither it nor the file. A
part that an installation listed, one of no bytes too, is the one
the fetch goes on with. The part of a fetch is the file that the
fetch opened or made: where that file was moved away or taken away
while it was written, or another file has its name by then, a fetch
that is stopped or interrupted leaves no part of the installation,
and one that came to its end gives the name of the model to nothing
and says that the part is not the file that was fetched any more.
The name of the part is taken out of the manifest then, and what
has it stays. The
model is listed in the manifest once it is whole, and not before: a
fetch that fails lists nothing that the removal would take away
later. Its part is listed before it is written and
stays listed only while a fetch left it: one that was stopped or
whose connection ended has what came, which the next installation
goes on from and the removal takes away while it is that part
still, which is said below. A fetch that the server
refused before a byte came, where no part was, and one whose bytes
were not the file that is expected, which takes them away, leave no
part, and its name is taken out of the manifest, for the one file
of a model as for a projector: a file that someone writes under
that name later is not removed with the installation.
`installer/tests/model.rs` has a server answer 404 and one send
other bytes, for both, writes a file under the name of the part
afterwards and finds it after the removal, and has the part of a
fetch that was stopped listed and removed;
`installer/tests/fetch.rs` has what a fetch says of its part
beside what is on the disk. Both have a server that is asked and
held back while a file is written under the name of the part: the
file has its bytes after the installation and after the removal.
And both move the part away while it is written, with and without
another file put in its place, and stop the fetch or let it end.

### A step of its own

Until 2026-12-19 the models were a card of the step of the options,
between the directory of the files and the server of MCP, and that
step was longer than the window of 900 by 720 and was moved by a
bar. Since then they are the fourth step, `Models`, and the options
the fifth: each is in the window whole, at its longest, with no bar
to move it by, and the window has the size it had. Where this page
says of a model that the step of the options offers it, asks about
it or says it, that is the step of the models since that day.
`installer/tests/window.rs` draws both, the step of the models with
the two answers yes, the two agreements and the two notes
(`installer-models-both`) and the one of the options with a program
in the way and the two clients (`installer-options`), and the two
pictures were looked at on 2026-12-19.

### A model of speech

Since 2026-12-19 the installer offers a model of speech, by which
`aildb index` hears what is said in a recording or a video
(`docs/speech.md` of aildb). It is no model of an index: it is
fetched beside whichever model the step has, where a person says
that speech will be indexed, on a line of its own under the one of
the pictures, and without a window by `--speech-model`. It is of
the variant, as the model of texts is: Whisper small where the
executable computes on the processor, and Whisper large-v3-turbo of
5 bits where it computes on a graphics card, which hears better and
is slow on a processor. Both hear every language of Whisper. They
are the models of OpenAI as the files of ggml that the project
whisper.cpp publishes, under the MIT License of OpenAI, whose text
`--licences` prints and which is agreed to by itself, in the step
of the options, when the answer is yes.

| File | Bytes | SHA-256 |
|---|---|---|
| `ggml-small.bin`, Whisper small | 487601967 | `1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b` |
| `ggml-large-v3-turbo-q5_0.bin`, Whisper large-v3-turbo, 5 bits | 574041195 | `394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2` |

They are fetched from
`https://huggingface.co/ggerganov/whisper.cpp` at its revision
`5359861c739e955e79d9a303bcbc70fb988958b1`; the bytes and the sums
are what that address said in the headers of each file
(`x-linked-size`, `x-linked-etag`) on 2026-12-19, and neither file
was fetched.

```
What will you index?
✓ Texts and documents   text, PDF, Excel and Word
  Pictures and videos   PNG, JPEG, MP4, MOV, MKV and WebM                        [Yes] [No]
  Speech                what is said in WAV, MP3, FLAC, M4A, Ogg and in videos   [Yes] [No]
```

Until the line is answered it says what a yes fetches, `With
speech: Whisper large-v3-turbo, about 0.6 GB.`, and after a yes
`Download: Whisper large-v3-turbo, about 0.6 GB.`, or that the file
is installed already, by the manifest as for a model. Under it are
the agreement and a note: which model it is and why, what it asks
of a machine, said without a figure since none was measured, its
bytes, its source and its licence, the model that is fetched in its
place where the variant turns out not to compute on a card, and
that a model of speech that is on the disk is named in the Index
view of the window, for which nothing is fetched. The two
agreements stand over the two notes. `Next`
waits for the answer after what the model needs, and then for the
agreement: `Say whether you will index speech.`, `Agree to the
licence of the model of speech.` The answer stands beside a model
file that a person named; with no model fetched, none of speech is
either, and its buttons give nothing.

The file is fetched after the model, as the files of a model are:
into the directory of the parts, read for its sum, kept under the
name of its revision, listed in the manifest with its sum, found
there by the next installation and not fetched again, and taken
away by a removal. The settings of the window then keep it as
`speech_model` of their member `model`, which the Index view offers
as the model of speech of a new index; an installation after it
that fetches none leaves that member as it is. An installation is
whole without it: one that cannot be fetched, or whose fetch is
stopped, is a note, `the model of speech was not installed, and
one is named in the Index view of the window: ...`. So is one that
was fetched where the settings name no model to keep it with, and
the note says where the file is. The button that ends a fetch ends
the one that is running, and one flag ends both: whoever skips the
model has no model of speech fetched after it either, and its
server is asked nothing, as no server is asked, the first time or
again, by a fetch that was ended. That is no failure, and its note
says so: `the model of speech was not fetched, since the fetch was
stopped: ...`. The note of a model that was not fetched names the
parts that the fetch of its own files left, of the revision that
was asked for, and not the part of the other model, which the same
installation may fetch to its end. Where the
variant does not compute on a card here, Whisper small is fetched
in the place of the other, and a note says so.

`installer/tests/speech.rs` has the file fetched, kept, named in
the settings, kept by the next installation and taken away; the
agreement; the two notes; the model of a card that is not
fetched for the processor; the model skipped, whose server of
speech gets no request; and the parts that each note names. `installer/tests/wizard.rs` has the
answers and what they come to, and `installer/tests/window.rs` the
line clicked. Not checked: either file fetched from its address and
heard with; how long either takes on any machine; Windows and
macOS.

## On Linux

| What | Where |
|---|---|
| The files of the payload, the installer itself as `aildb-installer`, and `installed.json` | `$XDG_DATA_HOME/aildb`, or `~/.local/share/aildb` |
| The model | `models` in that directory, each file in a directory of its revision |
| Links to `aildb` and `aildb-desktop` | `~/.local/bin` |
| The desktop entry `aildb-desktop.desktop` | `applications` of `$XDG_DATA_HOME` |
| Its icon `aildb-desktop.svg` | `icons/hicolor/scalable/apps` of `$XDG_DATA_HOME` |

The window names itself `aildb-desktop` to the desktop, as its
application id on Wayland and as its class on X11, and the entry is
named so, with `StartupWMClass=aildb-desktop` for X11: a shell finds
the entry of the window by that name and shows the window, in its
dock and in its list of windows, with the icon of the entry. A window
that is started where no entry was installed has no icon there.

Where `~/.local/bin` is not among the directories of `PATH`, the
line `export PATH="$HOME/.local/bin:$PATH" # added by aildb-installer`
is added to `~/.profile`, or to `~/.zprofile` when `SHELL` is zsh,
and the installer says that it holds from the next login on.

Where `~/.local/bin` has a program named `aildb` or `aildb-desktop`
that is no link to the installed one, it is left and the installer
says that the command is not found by its name. With `--replace` it
is given the name `<name>.before-aildb-installer`, unless something
has that name, and has its own name again when the installation is
removed, also after installations over that one. A link to the
installed executable that someone else made is left to them: it is
in no manifest, and the removal leaves it.

## On macOS

| What | Where |
|---|---|
| The files of the payload, the installer itself and `installed.json` | `~/Applications/aildb.app/Contents/MacOS` |
| `Info.plist`, which makes that directory an application whose executable is the window | `~/Applications/aildb.app/Contents` |
| The model | `~/Library/Application Support/aildb/models`, each file in a directory of its revision |
| Links to `aildb` and `aildb-desktop` | `~/.local/bin` |

The bundle is the window among the applications, so it is the
shortcut: without one, `Info.plist` is not written. A directory
named by `--dir` is no bundle, and the installer says that the
window is then not among the applications; its model is in `models`
of that directory. The links, and a program that has the name of
one, are as on Linux, and the line goes to `~/.zprofile` unless
`SHELL` names another shell than zsh.

The bundle has no icon of its own, and the files of the licences
are beside the executables in `Contents/MacOS`, where a bundle that
is signed has only executables. Both wait for the signature of the
bundle, which waits for review.

## On Windows

| What | Where |
|---|---|
| The files of the payload, the installer itself as `aildb-installer.exe`, and `installed.json` | `%LOCALAPPDATA%\Programs\aildb` |
| The model | `models` in that directory, each file in a directory of its revision |
| The directory of the files, among those of the commands | the value `Path` of `HKEY_CURRENT_USER\Environment` |
| The shortcut `aildb.lnk` | `Microsoft\Windows\Start Menu\Programs` of `%APPDATA%` |
| The entry of the installed programs | `HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\aildb` |

The commands are found by their directory and not by links, so no
other program has their place and `--replace` changes nothing. The
directory is put at the end of `Path` if it is not there, compared
without regard to the case of its letters; the value keeps its type
and what else it has, and the programs that are running are told
that the environment changed, so that a terminal opened afterwards
finds the commands. The entry of the installed programs has the
name, the version, the directory, and the command that takes the
installation away, with and without its window, by which the
settings of Windows remove it.

The removal takes the directory out of `Path` and removes the key.
Windows removes no program while it runs, and the one that removes
is among the files: it is given a name in the directory of
temporary files, `aildb-installer-<number>.removed.exe`, where it
stays, and its directory is then removed.

A command of a client of MCP is found on Windows as `.exe`, `.cmd`
or `.bat`.

On any other system the installer says that it does not install
there yet.

## The manifest and the removal

`installed.json`, beside the executables, lists everything that was
written, in the order it was written: each directory that was made,
each file and link, the line of the profile, a program that was
given another name, on Windows the directory added to `Path` and the
key of the registry, and an MCP server that a client took. `aildb-installer --uninstall` undoes that list
from its last entry to its first, and nothing else: a directory
that still has something in it stays, a link that is a file by now
stays, the line is taken out of the profile and what else the file
has is kept, and a program that was moved gets its name back if the
name is free. The desktop entry has an action `Uninstall aildb`
that runs it.

On Linux the window of the installer has an icon of its own since
2026-12-19. A shell shows a window with the icon of the desktop
entry of its name, and the installer has none before it installs:
while its window is open it keeps `aildb-installer.desktop` and
`aildb-installer.svg` in `applications` of `$XDG_DATA_HOME`, an
entry that is among no applications (`NoDisplay`) and names the
icon by its path, and the window names itself `aildb-installer`.
The two are taken away when the window is closed, and are no part
of an installation or of its manifest; an installer that is killed
leaves them, and the next one writes them again and takes them
away. Where they cannot be written the window has no icon, as
before. `installer/tests/system_shown.rs` has the two files written
and taken away. On 2026-12-19, on Ubuntu with GNOME on Wayland,
the window of the installer of `87ce2bc` was seen with its icon in
the dock; no other desktop was looked at.

The installer writes over nothing that it did not write. A file
that is in the directory of the files already, under a name of the
payload, of the manifest, of the licences or of the uninstaller, and
that no manifest there lists, is someone else's: nothing is written
then, and the installer says which file it is. So is a desktop entry
or another file of that kind that an installation would write. A
directory that has other names in it is installed into, and the
removal leaves them.

Since 2026-12-16 the manifest keeps, in a member `sums`, the SHA-256
of each file of a model that an installation fetched, or found to
be the file of the model under a name that an installation listed:
the model and, where it has one, its projector. No other entry has
a sum. The files of the payload are written again by every
installation and are not kept across one, and the part of a file
that is being fetched is known in another way, below. A file of a
model is taken away, by the removal and by an installation that
has another revision of it in its place, only
while it has the sum that was kept: one that was changed since, or
that someone put under the name, or that cannot be read, stays
where it is, is listed no more, and a line names it. No
installation writes over a file of a model: the name of a file is
of its sum, so what is under the name of the file that is asked for
and is another file was changed, or put there, by someone, and an
installation that finds it installs no model, says which file it
is and that the model is fetched once it is moved away, and the
window asks for a model. A file that an installation listed and
that is gone is fetched again, and takes the name only while no
file has it. That is a read of every file of the model, 1.9 GB for
the model of pictures, in a removal and in an installation over
another.

The part of a file of a model that is being fetched is written in
`models/fetching`, a directory that the installation makes for a
fetch and takes away once nothing is in it, under a name that has the first
12 characters of the SHA-256 of the file that is fetched: the part
of another revision is another file. It is listed in the manifest
while it is there, and the manifest says in a member `parts` what
is known of it: a number of bytes, their SHA-256, and whether they
are the whole part (`whole`). An installation that returns with the
part there, stopped or interrupted, reads the part and says its
whole length and sum. The next installation goes on with it, and a
removal takes it away, only while the file under its name has that
length and that sum: a part that was left with no byte is known
again only in a file that has none. A fetch that begins a part
says the first bytes that came, before it writes them, with `whole`
false: an installer that is ended while it fetches leaves a part
that has those bytes and what came after them, which the next
installation goes on with and a removal takes away while it begins
so. An installation that goes on with a part that was left says
the same of it before it adds the first byte: what the manifest
knew as the whole part is then what the part begins with, with
`whole` false, since the part has more bytes from then on, and an
installer that is ended while it adds to the part leaves one that
is known again. What a part begins with is asked only of a file in
`models/fetching`. Until 2026-12-16 the part was `<name>.part`
beside the file of the model, a name that another fetch of that
file takes too, and a file that began as the part did and went on
otherwise was added to, or taken away: no part beside its file is
gone on with or removed any more, whatever a manifest says of it. An
installation that finds one listed leaves it where it is, lists it
no more, says in a note where it is and that it may be moved away
or removed, and fetches the model, whose part has another name; a
removal leaves it with a line. One that has no byte goes, since
nothing is lost with it. A file in `models/fetching` that the
manifest does not list, or that is not as the manifest says, is
left as well and listed no more: under the name of the part that is
to be written it is an error that names it, before a server is
asked, and the model is fetched once it is moved away. And the file
takes its name among the models only with the SHA-256 that is
expected, whatever the part began with; a part that has another sum
once it is whole is removed. What a manifest of 2026-12-16 said of
a part, a number of bytes and a sum without `whole`, is not read.
An installer of 0.1.0 does not read the member and takes every
part that is listed away. To know a part again is a read of it, at
most the size of the file less one byte, when an installation finds
it, and again where it leaves it.
`installer/tests/model.rs` stops the fetch of a projector, and then
installs again, which asks the server for the bytes from the
length of the part on; removes; puts another file under the name
of the part and removes, and installs. It stops a fetch before the
first byte and does the same with a file that has bytes under the
name of the part, and with the part as it was. It puts back the
manifest and the part as they were while a fetch ran, which is what
an installer that was ended leaves, and installs again; it does
that also with a part that was left by a fetch that was stopped
and that the next installation was adding to; and it
lists a part beside the projector with what it begins with, puts a
file there that begins so and goes on otherwise, and removes, and
installs. `installer/tests/manifest.rs` has a part as it was left,
with more bytes, with other bytes, with fewer and with none, of
both kinds, and beside a file, and `installer/tests/fetch.rs` what
a fetch says of a part it begins.

Another revision of a model that is installed is fetched beside
it. Every file of it is written under the name of its own revision,
each is read for its sum once all are there, and only then are the
settings of the window written, once, a file that takes the place
of the other (`gui.json`). So the settings name
files that are there and are of one revision, those of before or
those of now, whenever the installer is ended, and whichever file
could not be fetched: until 2026-12-16 a file was fetched over the
one of the revision before, and an installer that was ended, or a
server that had not the second file, left the settings naming a
model and a projector of two revisions. A file of the next revision
that was fetched before another could not be stays, listed, for the
next installation, which fetches what is missing and writes the
settings.

The files of the revision before stay where they are, listed in
the manifest still. An index keeps the path of the model it was
made with, and a refresh of it reads that file: the engine knows a
model by the SHA-256 of its file, so an index goes on with its
records where the same bytes are named under another path, and
embeds everything again with a model that is another. The
installer does not know which indexes there are, so it takes away
no model that one may read. One note of the installation says how
many files stay and about how much they are, both revisions of the
model of pictures being 3.8 GB, and a removal takes them away with
the rest. The note names the files in the installation that made
them the files of before, the one that fetched or first listed a
file of the other revision, and not in each installation after
it: the manifest lists them. What it says they are is their size
on the disk at that moment, with no read of them, so a file that
was changed since is counted though it would be left.
`--drop-old-models` takes away the files of before of the model
that is installed, and of no other model, once the settings name
the other, each while it has the sum that the manifest kept of it,
and the directory of a revision with its last file; one that was
changed stays then, with a note, and is listed no more. An index
that was made with a file that is taken away cannot be refreshed
until its model is named again in the window: with a file of the
same bytes it keeps its records and embeds nothing, and with
another revision every file of it is embedded again. The window of
the installer has no such choice yet. The part of a fetch of
a revision before is of no index and goes either way.

A model that an installer of before 2026-12-16 fetched is under its
name alone, `models/<file>`. Where it is the file that is asked
for, by its sum, it is kept where it is and the settings go on
naming it: nothing is fetched and nothing is moved. Where another
revision is asked for, that one is fetched under its own name, and
the file under the name alone is as the file of any revision
before. The place that an installation listed is the place of the
model for as long as its file is there: a copy of the same bytes
under the other name, the name alone beside a file of a revision
or the reverse, is not taken for the model, is not listed and is
not taken away. Until 2026-12-16 the copy under the name alone was
taken, the settings were written for it and the file that was
installed was removed, and an index that named that file was
refreshed no more. A file under the name alone that no
installation listed is used, and nothing fetched, only while
nothing is in the place of the revision.
`installer/tests/model.rs` has a server that has not the next
revision of the projector, of the model, of the projector once the
model was fetched, and of a model of one file, then asks again, and
reads the manifest, the files and the settings after each. It
keeps what is in the directory of a person when the fetch of the
projector of the next revision begins, while it comes, and when
both files are there and the settings are not yet written, puts it
back once the installation returned, which is what an installer
that was ended then leaves, reads the settings, and installs again.
It has an installation whose model is under its name alone
installed over, with the same model, with another revision and
with another revision after the file was changed, each asked to
drop what was there. And it installs the same model again with a
copy under the other name, in both directions, and another
revision with and without `--drop-old-models`, and reads the
settings, the manifest, the note and the files.

Before a model is fetched the installer asks the system how many
bytes the user can still write on the disk of the directory of the
models (`statvfs` on Linux and macOS, `GetDiskFreeSpaceExW` on
Windows), and compares that with what is still to come: the bytes
of the files that are missing, less what the part of each has, and
a margin of 32 MiB (33,554,432 bytes) that is left free: what is
written beside the files, and what a file system keeps of its own
for them, is far below it, and another program that writes
meanwhile does not find the disk full to its last byte. The number
is chosen, and was not measured.
With less room than that no server is asked and nothing is written:
the model is not installed, and the note says how many bytes are
still to be fetched, to which directory, how many are free and the
margin. A
file takes its name as a second name of its part, so that nothing
is needed twice. Another revision of a model is fetched beside the
one that is installed, so it needs the room of its own files while
the others are there. Where the system does not say what is free,
and for a file whose size the installer does not know, the fetch
is tried. A disk that fills while a file is fetched ends the fetch
with an error that says so; what came stays in the part, listed,
and the next installation goes on from it. The archive of the
variant of CUDA is asked for in the same way before it is fetched,
on the disk of the directory of the installer.

Before a file of an installation is written, of any variant, the
disk of the directory of the files is asked for the bytes of the
files of the payload, as the archive says them before each file,
the uninstaller and the same margin. The archive of CUDA is in the
directory of the installer, which may be on another disk, so its
own bytes are not counted here. An installation over another keeps
the files that were there until it is whole, so it is asked for
all of its files. With less room nothing is written and the
installation fails with the bytes of the files, the bytes that are
free and the margin; a write that fails after that is an error as
before, and what was written is taken away.
`installer/tests/fetch.rs` has the comparison with numbers of its
own and what this system says of a directory,
`installer/tests/payload.rs` the comparison for the files of a
payload and the bytes that an archive says of each, and
`installer/tests/model.rs` a model with a file of more bytes than
a disk has, whose servers are not asked, with and without a part
of it there. No test fills a disk.

A file of a model that is there when an installation begins is read
to its end twice, 1.9 GB each time for the model of pictures: once
when the installation finds it, for its SHA-256, and once right
before the settings are written. What the installation asks of the
file in between, when the turn of each file comes, is answered by
the sum of the first read; the last read is of the file as it is
then, and a file that is another by then is not named in the
settings. A file that is fetched is read by the fetch, once it is
whole, and once more before the settings. Until 2026-12-16 the file
was read each time the installation asked about it, where it chose
the place of the file and at each of its two looks at what is its
own to fetch. An installation says each of these reads to
what listens to it (`Said::Read`), which is how
`installer/tests/model.rs` counts them, for a model of two files
that is fetched, that is there under the names of its revisions
and that is there under its names alone, and changes a file after
the first read.

A manifest that an installer of before 2026-12-16 wrote has no sum.
A file that it keeps is taken away where its SHA-256 is that of a
file of a model that this installer offers, and stays otherwise,
with the same line; an installation over it keeps the file that is
the one it would fetch, and writes its sum from then on, and leaves
any other. An installer of 0.1.0
reads a manifest with the member `sums` and does not look at it:
its removal takes every file that is kept away, and an installation
by it over this one writes a manifest without sums.
`installer/tests/model.rs` changes a model after its installation
and removes it, installs over it with the same model and with
another revision, changes it while the other revision is fetched,
and does the same with a manifest whose sums the test took out;
`installer/tests/manifest.rs` has the file of the manifest and
each kind of file that is kept.

An installation over another takes nothing of the other away before
it is whole itself, and leaves the manifest of the other as it is
until then: its own is written beside it, as
`installed.json.upgrade`, with what the other wrote and where each
file of the other that it wrote over was moved, a directory
`.replaced-<number>-<number>` that it makes under a name nothing
had. Each entry is in that file before what it names is written. A
link and a line of the profile that the other made are taken as its
own. When it is whole, and a variant for a card has listed one, its
manifest takes the name `installed.json`,
which is the moment from which it is the one installed; then what
the other wrote and it did not write again is taken away, with the
files that were moved, but for the model the other fetched, which is
the same for every version and goes on to the next manifest, and an
MCP server that a client took.

An installation that fails, at any step, takes away what it wrote
and puts each file of the other back: the other is then as it was,
with its executables, its manifest, its links and its shortcut. One
that is ended, as a process that is killed is, leaves
`installed.json.upgrade`: the next installation or removal in that
directory first undoes it by that file, as if it had failed, and
then goes on. One that is ended after its manifest took the name is
finished by the next instead. A first installation that is ended
leaves a manifest of what it wrote so far, which the next is
written over and which the removal takes away. On Windows the entry
of the installed programs may say the version that failed.

A file of the other that cannot be put back, since something else
has its name by now, is an error of the installation or the removal
that tried, which then does nothing else: `installed.json.upgrade`
and the directory of the files that were moved stay, and each start
of the installer in that directory tries again, and fails in the
same way, until the file is back.

A directory is known by the name the system itself gives it, with
every link on the way to it followed, whatever name `--dir` or the
home of the user gave it: the manifest, the paths in it, the links
to the commands and the lock below are of that name, so that a
directory that is reached by two names is one directory to the
installer. What is not there yet keeps its names below what is. The
name is asked once, before the lock is taken: an installation goes
on in the directory it locked, also when it installs the variant of
the processor in the place of another, and a link that leads
elsewhere by then changes nothing.

A manifest lists itself, and so says by which name its directory
was known when it was written: through a link, by an installer of
before, or where the directory was before it was moved. That name
may lead elsewhere by now. What a manifest lists below its directory
is therefore read by the name of the directory the manifest is in,
before anything is undone, written over or put back: a removal and
an installation over another touch the files of that directory and
no file of the same name elsewhere. What is listed outside the
directory, the links to the commands, the desktop entry and the
line of a profile, is read as it is written, and a link to a command
that the other installation made is made again, wherever it led.

What is listed below the directory is touched only where it is in
the directory still. If a directory on the way to a file is a link
by now, the file of that name is where the link leads and is someone
else's: the removal leaves it, says so in a line, and takes the
rest away; an installation over another does not write it, and one
that was ended does not put a file back through the link, which is
an error until the directory is one again. The same holds for the
model: it is fetched only where the directory of the models is the
one the installation named when it began, in the directory of the
files or, on macOS, beside the settings. If that name, or the name
of the model or of its part, is a link by now, nothing is fetched,
and a line says that the model was not installed. The directories
that the removal takes away once its lock is gone are those the
file of the lock was in, above the directory of the installation,
and no other.

One installer is at work in a directory at a time. An installation
and a removal hold a lock from before they read the manifest of the
directory until they last write it, the fetch of the model included:
a file beside the directory, `.<its name>.lock`, as
`~/.local/share/.aildb.lock`, which the system unlocks when the
process ends, however it ends, and which is taken away when the lock
is let go. Another installation or removal in that directory does
not wait: it ends with status 5 and has changed nothing, so that an
installation that is still at work is never taken for one that was
ended, and is neither undone nor removed. The directories that are
made for that file are listed in the manifest as the others.

The file is made under a name that nothing has, and has one line in
it that says what it is from the moment it has the name: the line is
written to a file of another name beside it,
`.<its name>.lock.<number>-<number>.tmp`, which is then given the
name of the lock as well, as the system does only if nothing has
that name, and loses its own. An installer that is ended, or a disk
that takes no more, leaves no file of the name of the lock without
its line, and a lock that cannot be made leaves nothing: the next
start makes it. A file system that gives a file no second name, as
FAT does, has no lock: the installer ends there with status 4 before
it writes anything, since a file made under the name and then
written would, if the installer were ended between the two, be one
that is no lock and that nothing may take away. One that is there already is taken as a
lock only if it is a file with that line, which an installer that
was ended left. Anything else of that name is someone else's: a file
with other bytes or with none, a directory, or a link, which is not
followed. It is neither written nor taken away, and the installer
ends with status 3 before it writes anything.

The names that the installer takes for a moment are ones that
nothing has: the file that takes the name of the manifest, or of the
settings of the window, is made as `<name>.<number>-<number>.tmp`
and only if no such file is there, and the same holds for the
directory above. What is in the directory under such a name is left
as it is, and a file `installed.json.upgrade` that no installation
wrote stops an installation over another before it writes.

The settings of the window are the user's: they are in no manifest
and stay when the installation is taken away. A model they name
that is gone is not given to a new index.

### Going back to 0.1.0

The installer and the window of 0.1.0 read an installation of this
version, and know nothing of what it keeps since 2026-12-16. On
2026-12-16 the code of the installer and of the settings at the
tag `v0.1.0` was run on Linux on installations that the revision
`d05cc55` of this one made, and this is what it did:

- An installation by the installer of 0.1.0 over this one fetched
  the model of texts a second time, to its name alone in the
  directory of the models (`models/<file>`); the file in the
  directory of its revision stayed, and the manifest that was
  written had no member `sums`.
- The window of 0.1.0, when it read and saved settings that name
  the model of pictures, wrote them without `projector` and `name`:
  the model is then one of texts to it, and the projector is named
  again in the window of this version.
- The uninstaller of 0.1.0 took away a model that was changed after
  its installation, which this one leaves, and said nothing.

So before an installer of 0.1.0 is started over an installation of
this version, or its removal is, a file of a model that was
changed, or that is to stay, is copied to a place outside the
directory of the installation; and after it the projector is named
again where the window of this version is used again. Nothing of
this was seen on Windows or on macOS.

## Without a window

```
aildb-installer --silent --accept-licences [--variant NAME] [--payload FILE]
                [--dir DIRECTORY] [--no-path] [--no-shortcut] [--replace]
                [--no-model | --model FILE | --picture-model] [--speech-model]
                [--mcp DIRECTORY] [--drop-old-models]
aildb-installer --licences
aildb-installer --uninstall --silent [--dir DIRECTORY]
aildb-installer --detect
aildb-installer --clean-cache [--dir DIRECTORY]
aildb-installer --version
```

A directory or a file that is named from the working directory is
kept as it is from the root, in the manifest, the links, the
settings of the window and a client of MCP: the installation is
found and removed from any other directory.

A second installation in another directory does not write over the
links and the shortcut of the first: it is installed with
`--no-path --no-shortcut`, or it fails and says which file is the
other's.

`--variant` names a payload of the installer; without it the
variant is the one that fits the machine. With `--payload` it is
what the manifest says the file is, `cpu` if it is not given.
`--dir` is the directory of the files in the place of the one of
the system. `--no-path` makes no links and changes no profile, and
`--no-shortcut` writes no desktop entry. `--uninstall` takes the
directory that is named, or the one the executable is in when a
manifest is beside it, or the one of the system.

`--picture-model` fetches the model that embeds pictures as well as
texts, with its projector, in the place of the model of texts of
the variant ([a model of pictures](#a-model-of-pictures)); it is
named with neither `--no-model` nor `--model`. `--speech-model`
fetches the model of speech of the variant beside the model
([a model of speech](#a-model-of-speech)), and is not named with
`--no-model`. `--drop-old-models`
takes away the files of the model that an installation before this
one kept and that the settings name no more, each while it is the
file that was installed, and an index that was made with one of
them is then given its model again, or is embedded again with
another revision ([the model](#the-model)); without it they stay.
`--help` says,
under the lines above, each model that is fetched, with what and
about how much it is, and what `--drop-old-models` does.

A fetch that does not come to its end, of a file of a model or of
the variant of CUDA, leaves what came for the next one, and says
so: the note of the model that was not installed, the error of
the variant that was not fetched in the window, and a line of the
standard error of the command line end with `what came of the
fetch is kept in <path>, <n> bytes, and the next installation goes
on from it; aildb-installer --clean-cache takes it away`. For the
part of a model in an installation whose directory was named
(`--dir`), the command is said with that directory, whole and as
one argument of a shell, `aildb-installer --clean-cache --dir
'<directory>'`: without it the command is of the installation of
the system, or of the directory its executable is in, and would
take the part of that one away and leave this one. A directory of
letters, digits and `/ \ . _ - :` alone is said as it is; another is
between single quotes, and between double quotes on Windows. The
part of the variant of CUDA is among the caches of the user, and
its command names no directory. A part
with no byte is not said. `--clean-cache` takes away what such
fetches left, and nothing else: in the directory of the installer
among the caches of the user, for each record that is one as the
installer writes it and has the name that its sum gives, the part
that the record says was left, an archive that has the sum of the
record, which is read to its end for that, and the record; and in
the installation of `--dir`, or of the place of the system, or of
the directory that the executable is in, each part that the
manifest keeps, while it is the part that was left by what the
manifest says of it. It prints a line for each file, `removed
<path>, <n> bytes` or `left <path>: <why>`: a part that is another
file by now, an archive with other bytes, a file that is no record
and a file that no record says anything of stay, and a part of the
installation that is another file is listed no more. What an
installer that is at work fetches of the variant of CUDA is not
read and not touched: `left <part>: an installer is fetching it,
and it is taken away once that one has ended`. No file of a
model that is whole is touched. Without the option a part stays
until the fetch goes on with it, whatever time passes.
`installer/tests/cache.rs`, `model.rs` and `command.rs` have what
is said, taken away and left, and a fetch from the first byte
after it.

Before it fetches a model it prints `the model <name> is fetched:`
and about how much that is, as `about 1.9 GB, in two files`. Since
2026-12-16 the line is of the model that is fetched, and is printed
once the variant that was installed said its devices, right before
the fetch: with a variant for a card that lists none here it names
nomic-embed-text and its 84 MB, and with `--picture-model` the pair
whatever the variant lists. It was printed before the installation
began, of the model that was asked for. Since 2026-12-17 it is
printed once the files of the model that are there were read for
their sums, and is of what is missing: where one file of two is
there it ends with `the file <name>: its other file is installed
already`, and where every file is there the line is `the model
<name> is installed already: nothing is fetched`. A model that
cannot be fetched, as one whose name a file of someone has, is
said whole, and the note says why it was not.
`installer/tests/command.rs` has both with a payload whose `aildb`
lists the processor alone.
It prints one line when it is done, and what a person should know
as lines `aildb-installer: ...` on the standard error. The statuses
are those of aildb: 2 for arguments that are not those of the
command, 3 for a payload or a manifest that is not valid, or
nothing installed, 4 when the system refused something, and 5 when
another installer is at work in the directory.

## How the installers are built

`make dist` runs `tools/dist.sh`. The sources of this repository at
`REV` (the tag `v<version>` if there is one, `HEAD` otherwise) are
taken out of git into `build/dist/src`; the engine is the revision
of aildb that `Cargo.lock` has, which cargo fetches. For each
variant of `VARIANTS` the window and the command are built with the
features of the usual build, `llama,whisper,video`, and the one of
the variant, both from this workspace, so that llama.cpp
is compiled once for the two and they are of one `Cargo.lock`, and
packed with `LICENSE`, `NOTICE` and `BUILD`, which says the versions,
the revisions, how it was built and with which features. Then the installer is built with
`AILDB_PAYLOAD_DIR` naming those archives, which `installer/build.rs`
puts into it.

| System | `VARIANTS` unless named | The installer |
|---|---|---|
| Linux | `cpu vulkan` | `aildb-installer-<version>-<machine>-linux.tar.gz`: the executable, `LICENSE`, `NOTICE` |
| Windows | `cpu vulkan` | `aildb-installer-<version>-<machine>-windows.exe` |
| macOS, a processor of Apple | `metal` | `aildb-installer-<version>-aarch64-macos.dmg`: `Install aildb.app` |
| macOS, a processor of Intel | `cpu` | `aildb-installer-<version>-x86_64-macos.dmg` |

Each has a `.sha256` beside it. The variant `cuda` is built when it
is named. Its payload is not in the installer:
`aildb-payload-<version>-<machine>-<system>-cuda.tar.gz` is written
beside it, and the installer is compiled with its address in
`RELEASE_URL` (the files of the release `v<version>` of this
repository on GitHub, unless it is named), its size and its SHA-256.
`CUDA_LICENCE` names the file of the agreement of NVIDIA that the
installer shows. On Windows the libraries of CUDA that the
executables load are packed beside them.

On Linux everything is built in a container, `Containerfile`, by
podman or docker: AlmaLinux 8, whose C library is of the version
2.28, with the C++ library linked in (`static-stdcxx`), as the
archive of aildb is. For Vulkan the headers and the loader are those
of that system; the compiler of shaders, `glslc`, is in none of its
repositories, so a stage builds it from the sources of shaderc at a
tag and installs the headers of SPIR-V that shaderc names, which
llama.cpp asks for. For CUDA the first stage is an image that has
its toolkit (`CUDA_BASE`). `NATIVE=1`, and every other system, builds
with the cargo and the toolkits of the machine, in `build/dist/target`
or in the directory `TARGET` names. On Windows `TARGET` is to be a
short path, as `C:/t`: for Vulkan the build of llama.cpp configures a
project of its own some ten directories below, and the compiler of
that system opens no path of more than 260 characters (in a
checkout of the workflow, `error C1041: cannot open program
database`). There llama.cpp is also built by Ninja
(`CMAKE_GENERATOR=Ninja`, with the compiler of Visual Studio named by
its environment): with the projects of Visual Studio 18 and CMake 4.5
the steps of its generator of shaders ran out of their order, the
installation before the configuration, and the variant of Vulkan was
not built.

`make dist-check [MODEL=FILE] [IMAGE=...]` runs
`tools/dist-check.sh`: the installer for Linux in a container
without Rust, git and network, AlmaLinux 8 unless another is named.
It refuses without the agreement and leaves the home empty,
installs the variant of the processor, runs the command and the
window it installed by their links, builds an index and searches it
with the score that is expected, removes the installation and
finds the home empty. With a model file it also indexes a directory
and searches it in words.

`.github/workflows/release.yml` runs `make dist` on the five runners
that the workflow of aildb has, with `cuda` on Linux x86-64 and on
Windows, runs `make dist-check` on Linux in seven systems, and on
each runner installs every variant without a window, runs what was
installed and removes it. It keeps the installers as artifacts and
publishes nothing. Since 2026-12-13 it runs when `main` changes, as
a merge of a pull request does, and when it is started by hand, and
no longer for a pull request or for a tag: the runs written below
were for a pull request, as it ran then.

## What was checked

`installer/tests/payload.rs` unpacks a payload and has archives
refused; `manifest.rs` reads a manifest back, undoes each kind of
entry, and ends an installation over another after each of its
steps, which the next start undoes or finishes; `install.rs` ends
one at three of its parts and installs over it or removes it, and
installs into a home of its own, with and
without `~/.local/bin` on `PATH`, over another installation, beside
a program of the same name, with a payload that is not valid and
with a shortcut that cannot be written, and compares the home after
the removal with what it was; `detect.rs` has scripts in the place of
`aildb` and `nvidia-smi` say what a machine has, also a card of
2 GiB, for which the processor is taken, one beside a larger card
of another maker, one beside a part of the processor of more
memory, and a warning of the driver before its answer, and
`detect_fallback.rs` installs a variant for a card that lists none;
`fetch.rs` fetches from a server
of the test, whole, after a connection that was cut, after a fetch
that was stopped, and a file with another SHA-256; `model.rs`
installs with a model that is fetched, kept by an installation over
it, not there, and on the disk, reads what a GGUF file says it is,
and has the model that each variant is offered, what is said of the
size of each from its bytes, and the model of two files on two
servers of the test: both fetched, kept by an installation over
them, named in `gui.json` with the projector and taken away, not
fetched before the licence is agreed to, and a projector with
another SHA-256, one whose fetch is stopped and one whose name
someone else has; `licences.rs` shows that every crate
of the executables is named and is in `Cargo.lock`, that llama.cpp
is among the texts, that nothing is written before each agreement
an installation needs, and that the command refuses without
`--accept-licences`; `mcp.rs` has scripts in the place of the
commands of the clients, which keep what they were called with: the
server added to each and removed with the installation, a client
that has the name already, one that fails, a directory without an
index and one that is none, an installation over another, and a
client that is gone at the removal; `command.rs` starts the
executable. These are
compiled without the window. `wizard.rs` gives the state of the
window the messages that clicks send and does the work of each as
its thread does: the steps of an installation, with each button
that waits, an installation that fails, the removal, the variant of
CUDA fetched once its licence is agreed to, the question of the
pictures not answered, answered with no and with yes, the reason
the step waits for and the licence asked again at each, a file and
no model taken in the place of an answer and the way back, and the
settings read by the code of aildb-desktop. `window.rs` draws every step without
a display at 900x720 with the simulator of iced and clicks through
them; `make shots` writes each as a PNG file.

On 2026-12-13, on Linux x86-64, `make test` passed, and the fourteen
pictures of the steps were looked at, in the dark palette and the
welcome in the light one. The window was not opened on a display,
and the dialogs of the system were not opened by a test.

On 2026-12-13 the file of the model was fetched from its address
with curl: 84106624 bytes with the SHA-256 that is expected.
The tests of an installation run on Linux alone.

What macOS does is files and links, so `system_macos.rs` runs it on
any Unix: the places, the bundle with its `Info.plist`, the links
and the line of `.zprofile`, all undone, and a directory that is no
bundle. `path_value.rs` has the value `Path` of Windows as text: a
directory added once and taken out with the rest as it was written.
`manifest.rs` reads the entries of Windows back and shows that
another system leaves them and says so.

Nothing was run on macOS or on Windows. The code of Windows that
calls the registry, writes the shortcut and tells the running
programs (`installer/src/system/windows.rs`) was compiled on
2026-12-13 on Linux for `x86_64-pc-windows-msvc` by `cargo check`
and `cargo clippy`, in a package with the manifest and the module
of the systems alone, since the crate of TLS compiles C that this
machine has no compiler of Windows for. No test writes into the
registry of the machine that runs it: an installation and its
removal on Windows are for the job of the release workflow.

On 2026-12-13, on Linux x86-64 (a Core i7-12700H, docker), at the
revision that adds `tools/dist.sh`, with the engine at `05f48e6`:

- `VARIANTS="cpu vulkan" make dist` built the executables of both
  variants and the installer in the container and wrote
  `aildb-installer-0.1.0-x86_64-linux.tar.gz`, 53964143 bytes. The
  command is 10364560 bytes for the processor and 44433792 for
  Vulkan, the window 24969728 and 59038456, and the installer with
  both payloads in it 68560680.
- `make dist-check` passed in AlmaLinux 8: the installer refused
  without the agreement, installed, the command and the window said
  their versions by their links, the index of three records was
  searched with the score 0.970495, and after the removal the home
  was empty.
- On the machine itself, which has a GeForce RTX 3050 beside the
  card of its processor, `--detect` of that installer said that
  Vulkan works and took it. `--silent --accept-licences`, for a home
  that was empty, installed the variant of Vulkan, fetched the
  model, 84106624 bytes, and named it in `gui.json`. The installed
  command listed both cards, indexed three files with `--device
  gpu` and found the one of the zebra by `an animal with stripes`.
  The removal left the settings, and what the drivers of the cards
  keep under `.cache`, and nothing else.

On the same day and machine, at the revision `2a2b06a`,
`VARIANTS="cpu vulkan cuda" make dist` built the three variants,
that of CUDA in `docker.io/nvidia/cuda:13.3.1-devel-rockylinux8`:

- The payload `aildb-payload-0.1.0-x86_64-linux-cuda.tar.gz` is
  1027180422 bytes; its command is 713625448 bytes and its window
  728263968, each with the libraries of CUDA in it. The archive of
  the installer is 53955877 bytes.
- `--detect` of that installer, which is compiled with the address
  of the payload, said that CUDA works for the GeForce RTX 3050 and
  took it, before Vulkan.
- `--silent --accept-licences --variant cuda --payload` with that
  file, for a home that was empty, installed the variant, with
  `NVIDIA-CUDA-LICENCE` and `THIRD-PARTY` beside the executables,
  and fetched the model. The installed command listed the card as
  `CUDA0`, indexed three files with `--device gpu` and found the one
  of the zebra; the window said its version; the removal left the
  settings and what the driver keeps, and nothing else.

On 2026-12-13, at the revision `85f9345`, the two workflows ran
for a pull request, with the engine a checkout of the default branch
of aildb beside the sources, as they had it then:

- `test` passed on `ubuntu-latest`, `windows-latest` and
  `macos-latest`: the format, the lints and every test that the
  system of the runner compiles.
- `release` passed on its five runners: `ubuntu-latest` (cpu,
  vulkan, cuda; 1 h 36 min), `ubuntu-24.04-arm` (cpu, vulkan; 14
  min), `windows-2022` (cpu, vulkan, cuda; 1 h 46 min),
  `macos-latest` (metal; 9 min) and `macos-15-intel` (cpu; 16 min).
  Each built its installer with `make dist`, installed every variant
  it has without a window, the one of CUDA from its file, ran
  `aildb --version`, `aildb-desktop --version` and `aildb devices`
  of what it installed, built and searched an index with the
  variants of the processor and of Metal, and removed the
  installation; the two of Linux also ran `make dist-check` in
  AlmaLinux 8 and in six other images.
- The runner of Windows needed, each found by a run that failed:
  the archives written through the standard output, since its `tar`
  takes `D:` for a host; a short directory for the build (`TARGET`),
  since the build of llama.cpp for Vulkan makes paths beyond 260
  characters; Ninja and the compiler by its name, since with the
  projects of Visual Studio 18 the generator of shaders was
  installed before it was configured; the linker of Visual Studio
  named to cargo, since the `link` of the shell is found before it;
  and Visual Studio 2022 (`windows-2022`), since the compiler of
  CUDA 13.2 ends with an access violation under that of Visual
  Studio 18.

On the same day, at the revision `439697d`, they ran again, with the
engine fetched by cargo from its address at the tag `v0.3.0` and no
checkout beside the sources: `test` passed on its three runners and
`release` on its five, each doing what is said above
(`ubuntu-latest` 1 h 53 min, `ubuntu-24.04-arm` 12 min,
`windows-2022` 2 h 12 min, `macos-latest` 8 min, `macos-15-intel`
16 min). That revision has the lock of an installer, the directory
resolved once and the bounds of what a removal takes away, which
the earlier run had not.

No runner has a graphics card: that a variant for one computes on a
card is known for Linux x86-64 alone, from the runs above.

On 2026-12-13 the version 0.1.0 was released: the tag `v0.1.0`
names the merge `644aa64`, and its release has the fourteen files
of the run of `release` for that merge, the five installers and the
payloads of CUDA for Linux and for Windows, each with the file of
its SHA-256, which `sha256sum -c` found right for the seven after
they were taken from the run. On the same day and machine the
installer for Linux x86-64 of the release, with `--silent
--accept-licences --variant cuda --no-model` and an empty home,
fetched the payload of 1,027,231,291 bytes from the release and
installed it in 1 min 8 s; the installed command said `aildb 0.3.0`
and listed the GeForce RTX 3050 as `CUDA0`, and the removal left
what the driver keeps (`.nv`) and nothing else. The payload for
Windows was not fetched by its installer.

On that day and machine the window of that installer was used by a
person for the first time, on Linux: it found the card, took the
variant of CUDA, fetched its payload from the release and the model
from its address, and installed them in the usual place. What it
left was looked at afterwards: `installed.json` with the variant
`cuda` and the three agreements, the two links among the commands,
the icon and the entry of the menu, the model of 84,106,624 bytes,
`aildb --version` saying `aildb 0.3.0`, `aildb devices` listing the
card as `CUDA0`, and the installed window running when the
installer had closed. Before that the window refused twice, as it
is to: an installer of another build, compiled for a payload with
another SHA-256, did not take the file of the release, and a
directory that held the files of aildb 0.1.2, which no installer
had written, was left as it was. Nothing recorded which of its
choices were made by a dialog of the system, and what was done in
the window that was installed was not looked at.

In the runs before that release the payload was given as a file,
and the fetch of it from its address was run by `tests/wizard.rs`
alone, against a server of the test. The installer was built
without the text of the agreement of NVIDIA and says where it is
read. In those runs the window of the installer was not opened, and
neither was the window it installed.

On 2026-12-16, on Linux x86-64, `make test` passed at the commit
that has this paragraph, and `make shots` wrote the seventeen
pictures of the steps of the installer. Of them the step of the
options was looked at, with the card of a program that has the name
of a command over the model: with the question not answered, the
two lines, the line `Other:`, the sizes of both models and, beside
`Install`, what the step waits for; answered with yes and with no,
the answer marked, the line of what is fetched and the agreement
to the licence in the window of 900 by 720 without a scroll, with
the note of the model cut under it; and with a file taken, the
buttons of the question dimmed and the way back. The two files of the model
of pictures were not fetched from their address, by the installer
or by hand: the tests fetch from servers of their own, and what was
asked of the address is its headers. The window was not opened on a
display, and no index was made with the pair by a window that an
installer installed.

On 2026-12-19, on Linux x86-64 with docker 29.10.2, `make dist
VARIANTS=cpu` built the installer at `5b4219b`, 27585767 bytes, with
the engine at `64a8764`: `BUILD` of its payload says `features
llama,whisper,video`, and `make dist-check` installed and removed it
in `almalinux:8`. The command `aildb` of that payload, run on the
machine, indexed a directory of a recording of English and a video
of `tests/media` with nomic-embed-text and `ggml-tiny.bin`, and its
line says `"transcribed_ms":17083`. The variants for a card and the
payloads of Windows and macOS were not built with these features,
and the window of that payload was not opened.
