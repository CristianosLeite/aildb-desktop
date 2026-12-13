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
