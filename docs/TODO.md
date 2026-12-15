# TODO

What is left to do. What is done is in [BACKLOG.md](BACKLOG.md).

## The engine

- [ ] A search of a directory whose index is locked by a writer is
  made on the index as it is, and the window does not say that the
  refresh was left out (`work::search_directory`).
- [ ] The window has no input for the device of the engine
  (`aildb devices`, `--device` of the commands): llama.cpp chooses
  among the devices of the executable.

## The model

Since 2026-12-14 the model that is offered is to follow the device:
Qwen3-Embedding-0.6B where the engine has a graphics card, and
nomic-embed-text v1.5 where it has the processor alone. Any GGUF
file may still be chosen. The comparison behind it is in
`docs/TODO.md` of aildb, under its step 9: Qwen3 had 17 of 24
paraphrased questions in Portuguese first where nomic had 4, and
took 47 seconds on a card of 4 GB for what took it 754 seconds on
the processor and took nomic 84.

- [ ] It waits for the engine: aildb 0.3.1 does not make a context
  for Qwen3 on a card of 4 GB (`docs/TODO.md` of aildb, step 5).
- [ ] The installer offers Qwen3-Embedding-0.6B when the variant
  chosen is for a card and `aildb devices` of its payload has one,
  and nomic-embed-text otherwise: the file, its revision, its
  SHA-256 and its bytes in `installer/src/model.rs`, beside those
  of nomic-embed-text. Q8_0 is 639150592 bytes; a file of 4 bits
  was not compared.
- [ ] The prefixes of a model by what it is, not by a file name
  that starts with `nomic-embed-text` (`installer/src/install.rs`):
  Qwen3 has none before a document and a line of instruction before
  a query.
- [ ] The licence of Qwen3-Embedding among those the installer
  shows and `docs/install.md` lists.
- [ ] The Index view of a directory that has no index offers the
  model of the device, and says which it is and why.
- [ ] `docs/install.md` and the test of the window of the installer
  with the two models.

## The window

- [ ] The window used by a person, on Linux, on Windows and on macOS:
  the dialogs of the system, the clipboard, and on Windows the
  executable started from the desktop and from a console.
- [ ] `tests/window.rs` on the machines of the workflow, which have
  no display and may have no renderer.
- [ ] The lines of the MCP view when no `aildb` is beside the
  executable and none is where the client looks for commands: the
  window does not look for one and says nothing.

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
- [ ] The release of 0.1.1, with the engine 0.3.1: the tag on the
  merge into `main`, the five installers and the two payloads of
  CUDA of the workflow.

## Search evidence and release diagnostics

- [ ] Show the active model and explain the existing raw similarity
  score in the search view. Add a copy action for the excerpt with
  source path and line or page range. Surface whether the results
  came from an index that could not refresh via the existing
  busy-writer backlog item.
- [ ] Present partial-index warnings once the engine exposes them.
  Keep searchable PDF pages accessible and list excluded page
  numbers in the indexing summary.
- [ ] Include the desktop version, embedded engine version and
  source revision in user-visible diagnostics and the native
  smoke checklist for release packages.
- [ ] Scroll the history to the new search result on submission
  when the user is at its end. Keep earlier scroll position when
  the user is reading older results. Test with a narrow viewport
  and an open preview.
- [ ] When the engine provides a calibrated relevance policy, show
  an explicit weak-evidence or no-match state for unrelated queries.
  Keep raw ranked hits available when the user requests them.
- [ ] Add an X11 window-manager requirement to the VNC smoke-test
  instructions, and verify composer repainting both on a regular
  desktop and with the noVNC and tiny-skia setup.

## The pass over the window of 2026-12-14

What the second pass of `REVIEW.md` found and no item above has.

- [ ] Find why the composer keeps residue of earlier frames and why
  a frame can stay as it was after a click on a tool or a turn of
  the wheel. Try the same steps on a regular display, and with
  `ICED_BACKEND=tiny-skia` there, to tell the renderer from
  Xtigervnc.
- [ ] Keep the place of the history when Search is opened again
  from another tool and when the sidebar is collapsed.
- [ ] Write "1 record" in the label at the top right.
- [ ] Say what a click on another source does to the questions
  asked of the source of before, and keep them within reach.
- [ ] Show a filter and a number of results that are set beside the
  composer while the options are closed, with one action that
  clears them. Name the button for what is set: it reads
  "Filters •" when only the number of results differs.
- [ ] Keep the composer in one place, or bring the focus to it when
  it moves.
- [ ] Write the fields of a result in the order of reading and
  leave out what its title already has.
- [ ] Write the summary of a run of Index as sentences, with the
  day of the run, in the place of the fields of the engine.
- [ ] Show the label of Browser's check only in Browser.
- [ ] Show the model and the prefixes of an index in Browser, name
  its figures for a reader who does not know the format, and say
  why an index made with Groups has none.
- [ ] Indent the JSON of the MCP view.
- [ ] Join the lines of a text in the preview where the file only
  wrapped them, or do not wrap them again.
- [ ] Open the file of a result at its line from the preview.
- [ ] The texts of the window in Portuguese and Spanish, as the
  site has them.
- [ ] Try what the pass left out: a run of Build, Stop, the Copy
  buttons, Recall, "No refresh" and a filter that is not valid.
- [ ] Open the Index view when a directory that has no index is
  added as a source, in the place of the empty search that it
  opens now with the line "Not indexed yet".
- [ ] Offer the model and the prefixes of the source used last in
  the Index view of a directory that has no index.
- [ ] Answer a question asked of a directory that has no index
  with words of the window and a button that opens Index, in the
  place of the message of the engine with its status, and take the
  message from the top right when Index is opened.
