# The installer

`aildb-installer` puts aildb on a machine for the user who runs it:
the window `aildb-desktop` and the command `aildb`, which is the
command line and the MCP server, with what the system needs to find
them. It asks for no administrator and writes nothing outside the
directories of that user. It is the package of `installer/`, built
apart from the window, and has no embedding engine in it.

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
- A card of NVIDIA is known by `nvidia-smi -L`, the command that
  comes with its driver. With one, the variant of CUDA works.

What is taken without a choice is `metal` where the installer has
it, then `cuda` for a card of NVIDIA, then `vulkan` for a card of
its own (`"kind":"gpu"`), then `cpu`. A card that is a part of the
processor (`"kind":"igpu"`) makes Vulkan an offer, and the processor
is taken.

`aildb-installer --detect` prints what was found: a line
`nvidia: NAME` for each card of NVIDIA, and for each variant of the
installer whether it works, whether it is the one taken, and what
it computes on or why it does not.

A variant for a card is asked again once it is installed: `aildb
devices` of the installed executable must list a card. If it does
not, the variant of the processor is installed in its place, where
the installer has it, and a line says why.

## On Linux

| What | Where |
|---|---|
| The files of the payload, the installer itself as `aildb-installer`, and `installed.json` | `$XDG_DATA_HOME/aildb`, or `~/.local/share/aildb` |
| Links to `aildb` and `aildb-desktop` | `~/.local/bin` |
| The desktop entry `aildb-desktop.desktop` | `applications` of `$XDG_DATA_HOME` |
| Its icon `aildb-desktop.svg` | `icons/hicolor/scalable/apps` of `$XDG_DATA_HOME` |

Where `~/.local/bin` is not among the directories of `PATH`, the
line `export PATH="$HOME/.local/bin:$PATH" # added by aildb-installer`
is added to `~/.profile`, or to `~/.zprofile` when `SHELL` is zsh,
and the installer says that it holds from the next login on.

Where `~/.local/bin` has a program named `aildb` or `aildb-desktop`
that is no link to the installed one, it is left and the installer
says that the command is not found by its name. With `--replace` it
is given the name `<name>.before-aildb-installer`.

The installer does not install on Windows and macOS yet.

## The manifest and the removal

`installed.json`, beside the executables, lists everything that was
written, in the order it was written: each directory that was made,
each file and link, the line of the profile, and a program that was
given another name. `aildb-installer --uninstall` undoes that list
from its last entry to its first, and nothing else: a directory
that still has something in it stays, a link that is a file by now
stays, the line is taken out of the profile and what else the file
has is kept, and a program that was moved gets its name back if the
name is free. The desktop entry has an action `Uninstall aildb`
that runs it.

An installation over another takes the other away by its manifest
first, once the new payload was read whole. An installation that
fails takes away what it wrote.

## Without a window

```
aildb-installer --silent [--variant NAME] [--payload FILE] [--dir DIRECTORY]
                [--no-path] [--no-shortcut] [--replace]
aildb-installer --uninstall --silent [--dir DIRECTORY]
aildb-installer --detect
aildb-installer --version
```

`--variant` names a payload of the installer; without it the
variant is the one that fits the machine. With `--payload` it is
what the manifest says the file is, `cpu` if it is not given.
`--dir` is the directory of the files in the place of the one of
the system. `--no-path` makes no links and changes no profile, and
`--no-shortcut` writes no desktop entry. `--uninstall` takes the
directory that is named, or the one the executable is in when a
manifest is beside it, or the one of the system.

It prints one line when it is done, and what a person should know
as lines `aildb-installer: ...` on the standard error. The statuses
are those of aildb: 2 for arguments that are not those of the
command, 3 for a payload or a manifest that is not valid, or
nothing installed, and 4 when the system refused something.

## What was checked

`installer/tests/payload.rs` unpacks a payload and has archives
refused; `manifest.rs` reads a manifest back and undoes each kind of
entry; `install.rs` installs into a home of its own, with and
without `~/.local/bin` on `PATH`, over another installation, beside
a program of the same name, with a payload that is not valid and
with a shortcut that cannot be written, and compares the home after
the removal with what it was; `detect.rs` has scripts in the place of
`aildb` and `nvidia-smi` say what a machine has, and installs a
variant for a card that lists none; `command.rs` starts the
executable.
The tests of an installation run on Linux alone.
