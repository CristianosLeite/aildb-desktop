# TODO

What is left to do. What is done is in [BACKLOG.md](BACKLOG.md).

## The model

- [ ] A file of Qwen3-Embedding-0.6B of 4 bits compared with the one
  of 8 bits that the installer fetches for a card, 639150592 bytes
  (`docs/TODO.md` of aildb, step 9).
- [ ] The installer run with the window on a machine with a card,
  to the fetch of Qwen3-Embedding from its address and a first
  index with it: `tests/` fetch from a server of their own.

- [ ] The model that embeds pictures fetched by the installer from
  its address, 1107410656 and 819395200 bytes, and a first index of
  a directory with pictures in the window it installed: `tests/`
  fetch from servers of their own ([install.md](install.md)).
- [ ] Whether the model that embeds pictures is refused, or a person
  warned, with the variant of the processor or a card of little
  memory, and whether the room on the disk is looked at before
  1.9 GB are fetched: neither is decided.
- [ ] The prefixes of the model that embeds pictures: it is
  installed with none, as aildb measured it, and no other was
  compared.
- [ ] The licence of a model agreed to only by whoever will use
  that model, after 0.2.0: it is asked for in one place, where the
  model is chosen, and no more in a step before the choice, and it
  is not asked for again where the model is installed already and
  nothing of it is fetched. In 0.2.0 the step of the options still
  shows the box and the note of the origin of the files beside the
  line that says that nothing is fetched.

- [ ] The variant of Vulkan on a card of less than 4 GiB, as the
  GeForce MX110 of the report of 2026-12-15, with what
  `aildb devices` and the run of a model print kept: the limit of
  the installer stands on that report and has no figure of it
  ([install.md](install.md)). And whether nomic-embed-text, a file
  of 84106624 bytes, runs on such a card.

## File previews for v0.2.0

Show what matched a search in the format of the source. Use the same
preview in Search and Browser so a record can be inspected in either
view without opening another program.

- [ ] Name the engine by the tag `v0.4.0` once it is given: it is
  named by the revision `64a8764` of the branch `audio-and-video`,
  which the pull request 69 of aildb has.
- [ ] Look at the previews in a window on a screen: the wheel and
  the pointer on a zoomed picture, the two scroll bars of a grid, the
  tip of a cell that is cut and the scroll bar of the pane of a cell
  that was pressed, a picture of a camera of JPEG.

### Audio and video for v0.2.0

Find and play the passage or scene that matched a search. The
implementation suggestions below are open for review.

- [ ] Follow a revision of aildb with timed results until v0.4.0 is
  tagged. Read the interval in milliseconds, the kind of match
  (`speech` or `visual`) and the representative frame time from the
  library in both Search and Browser.
- [ ] In Index, show which tracks the engine can process. Let the
  reader select a local transcription model, visual indexing and
  the segmentation settings the engine offers. Show progress during
  decoding, transcription and frame processing, allow cancellation
  and explain skipped files and tracks.
- [ ] Offer an optional multilingual speech model in the installer.
  Show its download size, hardware requirements and licence before
  fetching it. Allow an existing local model to be used offline.
- [ ] Show the interval and kind of match on each result card, with
  the transcript or a thumbnail of the matching frame when available.
  Load thumbnails off the UI thread and discard stale results.
- [ ] Read the stored original through the engine with bounded
  buffers, even after the index moves. With `--store off`, use the
  local file under the source directory only after checking its
  identity against the indexed version. Explain missing or changed
  files and keep the interval visible when playback is unavailable.
- [ ] Share a local audio player between Search and Browser. Open
  paused at the start of the match, mark the interval on the timeline
  and stop at its end. Provide play, pause, volume, seek, replay,
  playback beyond the match and jumps between matches in one file.
- [ ] Add video to the same player. Decode on a worker, synchronize
  frames to audio and use a playback clock for silent scenes. Seek
  from a preceding keyframe to the requested time before showing
  the scene. Start no external player or service.
- [ ] Stop playback and release buffers when the selection, preview
  or index changes. Ignore late frames from a previous selection
  using the preview's existing version checks.
- [ ] Test both views with a simulated clock and media source without
  a display. Check start and end times, replay, navigation, stale
  frames and unavailable files. Try the packaged player on Linux,
  Windows and macOS with speech, silent scenes, long videos and a
  portable index without its source directory. Check synchronization,
  seeking, codec licences and notices before release.

### Release

- [ ] Release 0.2.0, which is the owner's: the engine named by the
  tag `v0.4.0`, the merge, the tag `v0.2.0` and the installers of
  the workflow, tried by hand as `docs/desktop.md` says.

## The window

- [ ] The window used by a person, on Linux, on Windows and on macOS:
  the dialogs of the system, the clipboard, and on Windows the
  executable started from the desktop and from a console.
- [ ] `tests/window.rs` on the machines of the workflow, which have
  no display and may have no renderer.

## Distribution

- [ ] The installer used by a person on Windows and on macOS: the
  workflow `release` installs each variant there without a window,
  runs what it installed and removes it
  ([install.md](install.md)), and nothing looked at the entry of
  the registry, the shortcut of the Start menu, the bundle among
  the applications, or the window of the installer on either.
- [ ] The dialogs of the system in the window of the installer on
  Linux, for a directory and for a file of a payload or of a model:
  a person installed with the window on 2026-12-13
  ([install.md](install.md)), and nothing says they were used.
- [ ] The installers signed, and the one of macOS notarized, with
  the certificates of the owner: until then Windows and macOS warn
  of them. The bundle of macOS has no icon.
- [ ] The file of the agreement of NVIDIA given to the build
  (`CUDA_LICENCE`).
- [ ] An installation over one whose window is open: on Windows the
  executable that runs cannot be written.
- [ ] The MCP server added to a client that runs on Windows for an
  executable of Linux, through `wsl.exe`, which `docs/mcp.md` of
  aildb has by hand.

## Search evidence and release diagnostics

- [ ] Verify that the composer is painted again both on a regular
  desktop and with noVNC and tiny-skia. The steps of a package tried
  by hand, with the window manager that a display of VNC needs, are
  in `docs/desktop.md` since 2026-12-15.
- [ ] `Open file` of the preview opens the file and not its line:
  the programs that open a file by its kind take no line. To be
  tried by a person on each system.

## The pass over the window of 2026-12-14

What the second pass of `REVIEW.md` found and no item above has.

- [ ] Find why the composer keeps residue of earlier frames and why
  a frame can stay as it was after a click on a tool or a turn of
  the wheel. Try the same steps on a regular display, and with
  `ICED_BACKEND=tiny-skia` there, to tell the renderer from
  Xtigervnc.
- [ ] The texts of the window in Portuguese and Spanish, as the
  site has them.
- [ ] Try what the pass left out by hand, in the window: a run of
  Build, Stop and the Copy buttons. `tests/` have each as the
  message it sends, and since 2026-12-15 a recall and a filter that
  are wrong and that are right (`tests/evidence.rs`).
