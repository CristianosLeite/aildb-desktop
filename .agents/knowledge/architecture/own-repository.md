---
title: A program of its own
last-verified: 2026-12-18
sources: Cargo.toml, src/main.rs, src/work.rs, docs/desktop.md
status: current
---

# A program of its own

The window was a command of the executable of aildb, `aildb gui`,
and what `aildb` did without a command. Since 2026-12-06 it is this
package, in a repository of its own, under the rules of aildb.

- **Why apart.** The engine is then a command line, a server and a
  library with no dependency of a window: its executable needs no
  Wayland, X11 or graphics library where it is started, its image
  and its archive are built with one set of features, and `aildb`
  without a command is a usage error on every build. The window is
  released and installed by whoever wants one.
- **The engine is a dependency, by the library.** The window still
  starts no process and asks no server; `aildb-desktop` has the
  engine and llama.cpp in it, as `aildb` has. Rejected: a window
  that runs the command `aildb` and reads its lines, which the
  window of aildb in AIL did: it loads the model for each search and
  shows progress only as text.
- **Named by its address and its tag.** `Cargo.toml` has
  `git = "https://github.com/nighttware/aildb"` and
  `tag = "v0.3.0"` since 2026-12-13, when that tag was given, and
  `Cargo.lock` has the revision. On 2026-12-14 the tag named is
  `v0.3.1`, which reads a PDF file page by page and takes a file of
  any length; the tag was given that day and the lock has its
  revision, `38814ca`, with which `make test` passed. On 2026-12-15
  the engine is named by the revision `839021f` of its branch
  `version-0.3.2`, since the window of 0.1.2 calls what that branch
  adds and the tag `v0.3.2` was not given yet; the tag was given
  that day, for the merge `c4056b3`, and is what is named since,
  with which `make test` passed. From 2026-12-06 until 2026-12-13 it was
  `path = "../aildb"`, a checkout beside this repository, since a
  dependency by the address fails while the default branch has no
  `Cargo.toml`. aildb is in no registry, so it is not named by a
  version alone. The command `aildb` of an installer is still built
  from this workspace, `cargo build -p aildb`, which builds an
  executable of a dependency as one of a member.
- **The MCP view names `aildb`.** The server is `aildb mcp`, and
  this executable has no commands, so the lines to copy cannot name
  the executable that is running, as they did. They name the `aildb`
  in the directory of this executable if one is there, and the name
  alone otherwise. Rejected: a command `mcp` here too, which would
  be a second server to keep the same. Waits for review.
- **The executable takes no command.** It opens the window, and
  prints its version or its usage. So on Windows it can be a program
  of the desktop (`windows_subsystem`), where the one executable had
  to be one of the console and let its console go.
- **The name is `aildb-desktop` and the version 0.1.0**, not that of
  the engine: the two are released apart. The settings stay
  `aildb/gui.json`, the file the window wrote before, so that a
  window of either kind reads the other's. Waits for review.
- **No history was carried over.** The sources came as they were at
  the revision `808d5c6` of aildb, whose history has how they came
  to be.
- **The executables have the engine of speech and the decoders of
  video** (2026-12-18). The features `whisper` and `video` of aildb
  are passed on and are on unless they are turned off, and every
  payload of the installer is built with them, so the window and the
  command `aildb` that is installed with it hear a recording and read
  the frames of a video as the archives of aildb do. The engine is
  named by the revision `5e62084` of its branch `audio-and-video`
  since 2026-12-19, and was by `84c50e6` before,
  which waits in the pull request 69 of aildb. `NOTICE` has the
  notices of whisper.cpp, Silero VAD, Symphonia, OpenH264 and libvpx as the
  `NOTICE` of aildb has them, with what it says of the patents of
  H.264: the decoder is compiled from its sources, as it was decided
  for the archives of aildb on that day. Rejected: payloads without
  the decoders, whose command `aildb` would give other records of a
  directory than the archive of aildb of the same version.
