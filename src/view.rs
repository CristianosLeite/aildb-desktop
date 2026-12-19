//! The desktop interface: an AI-harness layout with a collapsible sidebar,
//! a centered conversational search canvas with a floating composer, and
//! clean icon-driven tool views for Index, Browser, Build and MCP.

use iced::widget::{
    Column, Id, button, checkbox, column, container, image, mouse_area, pick_list, progress_bar,
    row, scrollable, space, text, text_input, tooltip,
};
use iced::{Alignment, Element, Font, Length, Padding};

use crate::icons::{Icon, Tone, icon};
use crate::settings::Tab;
use crate::theme::{self, BannerKind};
use crate::work::{self, Found, MEASURES, Refresh, Row, Shown};
use crate::{App, COMPOSER, FEED, FEED_END, FEED_GAP, Message, Place, Status, Turn, TurnOutcome};

type El<'a> = Element<'a, Message>;

/// Compact icon button with a hover tooltip and a stable widget ID for tests.
fn icon_btn<'a>(
    kind: Icon,
    size: f32,
    tone: Tone,
    tip: &'a str,
    id: impl Into<Id>,
    active: bool,
    msg: Option<Message>,
) -> El<'a> {
    let btn = button(icon(kind, size, tone))
        .padding(7)
        .style(theme::ghost_button(active))
        .on_press_maybe(msg);
    let wrapped = container(btn).id(id);
    tooltip(
        wrapped,
        container(text(tip).size(12))
            .padding([5, 9])
            .style(theme::tooltip_box),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .into()
}

/// Danger-hovered icon button (used for removing targets).
fn danger_icon_btn<'a>(
    kind: Icon,
    size: f32,
    tip: &'a str,
    id: impl Into<Id>,
    msg: Message,
) -> El<'a> {
    let btn = button(icon(kind, size, Tone::Muted))
        .padding(6)
        .style(theme::danger_ghost_button)
        .on_press(msg);
    let wrapped = container(btn).id(id);
    tooltip(
        wrapped,
        container(text(tip).size(12))
            .padding([5, 9])
            .style(theme::tooltip_box),
        tooltip::Position::Bottom,
    )
    .gap(6)
    .into()
}

/// A labeled input field for forms and options.
fn field<'a>(
    label: &'a str,
    hint: &'a str,
    value: &'a str,
    on: impl Fn(String) -> Message + 'a,
) -> Column<'a, Message> {
    column![
        text(label).size(12).style(theme::secondary_text),
        text_input(hint, value)
            .on_input(on)
            .padding([9, 11])
            .size(14)
            .style(theme::field_input),
    ]
    .spacing(5)
}

fn check<'a>(label: &'a str, on: bool, f: impl Fn(bool) -> Message + 'a) -> El<'a> {
    checkbox(on)
        .label(label)
        .text_size(13)
        .size(16)
        .spacing(7)
        .on_toggle(f)
        .into()
}

fn h_rule<'a>() -> El<'a> {
    container(space().height(1))
        .width(Length::Fill)
        .style(theme::hairline)
        .into()
}

fn v_rule<'a>() -> El<'a> {
    container(space().width(1))
        .height(Length::Fill)
        .style(theme::hairline)
        .into()
}

/// Short display name for a path.
fn target_name(path: &std::path::Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.display().to_string())
}

/// First couple of non-empty lines of a record's text for card previews.
fn snippet(raw: &str) -> String {
    let mut out = String::new();
    let mut lines = 0;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if lines > 0 {
            out.push('\n');
        }
        out.push_str(trimmed);
        lines += 1;
        if lines == 2 || out.len() >= 150 {
            break;
        }
    }
    if out.chars().count() > 160 {
        let cut: String = out.chars().take(157).collect();
        format!("{cut}...")
    } else {
        out
    }
}

/// Key-value metadata grid inside a calm card.
fn stats_grid<'a>(items: &'a [(String, String)]) -> El<'a> {
    let mut rows = column![].spacing(6);
    for chunk in items.chunks(2) {
        let mut r = row![].spacing(16);
        for (name, value) in chunk {
            r = r.push(
                row![
                    text(name).size(13).style(theme::secondary_text).width(190),
                    text(value)
                        .font(Font::MONOSPACE)
                        .size(13)
                        .wrapping(text::Wrapping::WordOrGlyph)
                        .width(Length::Fill),
                ]
                .spacing(8)
                .width(Length::Fill),
            );
        }
        if chunk.len() == 1 {
            r = r.push(space().width(Length::Fill));
        }
        rows = rows.push(r);
    }
    container(rows)
        .padding([12, 16])
        .width(Length::Fill)
        .style(theme::card)
        .into()
}

/// Page header used by Index, Browser, Build and MCP views.
fn page_header<'a>(
    kind: Icon,
    title: &'a str,
    subtitle: String,
    trailing: Option<El<'a>>,
) -> El<'a> {
    let mut header = row![
        container(icon(kind, 20.0, Tone::Accent))
            .padding(9)
            .style(theme::accent_pill),
        column![
            text(title).size(20),
            text(subtitle).size(13).style(theme::secondary_text),
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);
    if let Some(extra) = trailing {
        header = header.push(extra);
    }
    header.into()
}

/// A small button with an icon and a word, for the preview.
fn chip<'a>(kind: Icon, label: &'a str, active: bool, id: &'static str, msg: Message) -> El<'a> {
    container(
        button(
            row![
                icon(
                    kind,
                    13.0,
                    if active {
                        Tone::Success
                    } else {
                        Tone::Secondary
                    }
                ),
                text(label).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding([5, 10])
        .style(theme::chip_button(active))
        .on_press(msg),
    )
    .id(Id::new(id))
    .into()
}

/// What the preview of a result of a search has beside the record.
#[derive(Clone, Copy, Default)]
struct Evidence<'a> {
    /// Whether the record was copied.
    copied: bool,
    /// Whether the record names a file that the system can open.
    opens: bool,
    /// The pages of that file that the index has not.
    unread: Option<&'a [u64]>,
    /// The least score that its search was asked for.
    least: Option<f32>,
}

/// What the preview of a record has that is read from the index.
#[derive(Clone, Copy, Default)]
struct Read<'a> {
    /// Whether it is being read.
    reading: bool,
    /// What was read.
    shown: Option<&'a Shown>,
    /// The picture that was read, as the renderer takes it, and
    /// whether it is zoomed and panned.
    picture: Option<&'a image::Handle>,
    zoomed: bool,
    /// The cell of a grid whose whole text is shown under it.
    cell: Option<(u64, usize)>,
}

/// The most height of the list of the files that a run could not
/// read, which is scrolled where they are more.
const UNREAD: f32 = 168.0;

/// What the Index view says under its inputs of what this
/// executable does not read of a recording or a video, for the
/// parts it was built without; nothing for one that has both.
fn media_note() -> Option<String> {
    let speech = "This aildb-desktop was built without the engine of speech: what is said in a \
                  recording or a video is not indexed.";
    let scenes = "This aildb-desktop was built without the decoders of video: it indexes no \
                  scene of one.";
    match (work::hears(), work::sees()) {
        (true, true) => None,
        (false, true) => Some(speech.to_string()),
        (true, false) => Some(scenes.to_string()),
        (false, false) => Some(format!("{speech} {scenes}")),
    }
}

/// The files that could not be read, each a line of its path and
/// why, in a list of `UNREAD` points at the most.
fn unread_list<'a>(unread: Vec<String>, id: &'static str) -> El<'a> {
    let mut lines = column![].spacing(4).padding(Padding::ZERO.right(14));
    for line in unread {
        lines = lines.push(
            text(line)
                .size(12)
                .line_height(1.4)
                .style(theme::secondary_text),
        );
    }
    container(
        scrollable(lines)
            .width(Length::Fill)
            .style(theme::subtle_scrollable)
            .id(Id::new(id)),
    )
    .max_height(UNREAD)
    .into()
}

/// The width of a cell of a grid and of the number of its row.
const CELL: f32 = 150.0;
const GUTTER: f32 = 46.0;
/// The most width of the tip of a cell, in which its text is wrapped.
const TIP_WIDTH: f32 = 420.0;
/// The most height of the text of a cell that was pressed, under its
/// grid, which is scrolled where the cell says more.
const WHOLE: f32 = 180.0;
/// The height of a line of a grid, whatever its cells say.
const LINE: f32 = 26.0;

/// The cells of a sheet or of a table: the letters of the columns
/// and the headings, which stay in view, over the rows, which are
/// scrolled, those of the record marked. The whole is scrolled
/// sideways, so the headings stay over their columns. A cell that may
/// be cut says its beginning under the pointer, and a press of it has
/// its whole text under the grid, in a pane that is scrolled.
fn grid_view<'a>(grid: &'a work::Grid, pressed: Option<(u64, usize)>) -> El<'a> {
    let wide = grid
        .head
        .iter()
        .map(|(_, cells)| cells.len())
        .chain(grid.rows.iter().map(|(_, cells)| cells.len()))
        .chain([grid.columns.len()])
        .max()
        .unwrap_or(0);
    let total = GUTTER + CELL * wide as f32;
    // a line of the grid: what is at its left, its cells, and how
    // they are drawn
    let line = |number: Option<u64>, cells: &'a [String], head: bool, marked: bool| -> El<'a> {
        let left = number.map(|n| n.to_string()).unwrap_or_default();
        let style = move |t: &iced::Theme| match (head, marked) {
            (true, _) => theme::grid_head(t),
            (false, true) => theme::grid_marked(t),
            (false, false) => container::Style::default(),
        };
        let mut line = row![
            container(
                text(left)
                    .font(Font::MONOSPACE)
                    .size(11)
                    .style(theme::muted_text)
            )
            .width(Length::Fixed(GUTTER))
            .height(Length::Fixed(LINE))
            .align_y(Alignment::Center)
            .padding([0, 8])
            .style(style)
        ];
        for i in 0..wide {
            let said = cells.get(i).map(String::as_str).unwrap_or("");
            let cell: El<'a> = container(text(said).size(12).wrapping(text::Wrapping::None))
                .width(Length::Fixed(CELL))
                .height(Length::Fixed(LINE))
                .align_y(Alignment::Center)
                .padding([0, 8])
                .clip(true)
                .style(style)
                .into();
            // a cell that may be cut says the whole of it under the
            // pointer
            line = line.push(match (work::tip(said), number) {
                (Some(begins), Some(number)) => mouse_area(tooltip(
                    cell,
                    container(text(begins).size(12).wrapping(text::Wrapping::WordOrGlyph))
                        .max_width(TIP_WIDTH)
                        .padding([5, 9])
                        .style(theme::tooltip_box),
                    tooltip::Position::FollowCursor,
                ))
                .interaction(iced::mouse::Interaction::Pointer)
                .on_press(Message::Cell(number, i))
                .into(),
                _ => cell,
            });
        }
        line.into()
    };
    let mut over = column![];
    if !grid.columns.is_empty() {
        over = over.push(line(None, &grid.columns, true, false));
    }
    if let Some((number, cells)) = &grid.head {
        let marked = (grid.marked.0..=grid.marked.1).contains(number);
        over = over.push(line(Some(*number), cells, !marked, marked));
    }
    let mut rows = column![];
    for (number, cells) in &grid.rows {
        let marked = (grid.marked.0..=grid.marked.1).contains(number);
        rows = rows.push(line(Some(*number), cells, false, marked));
    }
    let table = column![
        over,
        container(space().height(1))
            .width(Length::Fixed(total))
            .style(theme::hairline),
        scrollable(rows)
            .width(Length::Fixed(total))
            .height(Length::Fill)
            .style(theme::subtle_scrollable)
            .id(Id::new("grid-rows")),
    ]
    .width(Length::Fixed(total));
    let mut all = column![
        text(&grid.title).size(13).style(theme::secondary_text),
        scrollable(table)
            .direction(scrollable::Direction::Horizontal(
                scrollable::Scrollbar::default()
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::subtle_scrollable)
            .id(Id::new("grid")),
    ]
    .spacing(8)
    .height(Length::Fill);
    // the whole text of the cell that was pressed, which a tip has
    // no room for and does not scroll
    let whole = pressed.and_then(|(row, column)| Some((row, column, grid.cell(row, column)?)));
    if let Some((row, column, said)) = whole {
        all = all.push(
            container(
                column![
                    row![
                        text(grid.named(row, column))
                            .size(12)
                            .style(theme::secondary_text),
                        space().width(Length::Fill),
                        button(text("Close cell").size(11))
                            .padding([2, 8])
                            .style(theme::ghost_button(false))
                            .on_press(Message::CloseCell),
                    ]
                    .align_y(Alignment::Center),
                    container(
                        scrollable(
                            container(text(said).size(12).wrapping(text::Wrapping::WordOrGlyph))
                                .width(Length::Fill)
                                .padding(Padding::ZERO.right(14)),
                        )
                        .width(Length::Fill)
                        .style(theme::subtle_scrollable)
                        .id(Id::new("grid-cell")),
                    )
                    .max_height(WHOLE),
                ]
                .spacing(6),
            )
            .padding([8, 12])
            .width(Length::Fill)
            .style(theme::card),
        );
    }
    if grid.cut {
        all = all.push(
            text("The file has more rows or columns than are shown here.")
                .size(11)
                .style(theme::muted_text),
        );
    }
    all.into()
}

/// Full document preview pane used in both Search and Browser views.
fn document_preview<'a>(
    record: Option<&'a Row>,
    closable: bool,
    show_score: bool,
    evidence: Option<Evidence<'a>>,
    read: Read<'a>,
) -> El<'a> {
    let body: El = match record {
        None => container(
            column![
                icon(Icon::List, 24.0, Tone::Muted),
                text("Select a record to inspect its contents.")
                    .size(13)
                    .style(theme::muted_text),
            ]
            .spacing(8)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into(),
        Some(r) => {
            let mut head = row![
                icon(Icon::Database, 16.0, Tone::Accent),
                text(r.title())
                    .size(15)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if show_score {
                head = head.push(
                    container(
                        text(work::score_text(
                            r.score,
                            evidence.as_ref().and_then(|e| e.least),
                        ))
                        .font(Font::MONOSPACE)
                        .size(12)
                        .style(theme::accent_text),
                    )
                    .padding([3, 8])
                    .style(theme::accent_pill),
                );
            }
            if closable {
                head = head.push(icon_btn(
                    Icon::Close,
                    15.0,
                    Tone::Secondary,
                    "Close preview",
                    "close-preview",
                    false,
                    Some(Message::ClosePreview),
                ));
            }

            let tags = r.tags();
            // the tags go on in a second line where the pane is narrow,
            // so that the buttons beside them keep their width
            let mut pills = row![].spacing(6).align_y(Alignment::Center);
            let mut acts = row![].spacing(6).align_y(Alignment::Center);
            for tag in tags.iter().take(6) {
                pills = pills.push(
                    container(text(tag.clone()).size(11).style(theme::secondary_text))
                        .padding([3, 8])
                        .style(theme::pill),
                );
            }
            // a picture is zoomed in either view; the excerpt and the
            // file are of a search
            let zoom = read.picture.is_some().then(|| {
                chip(
                    Icon::Search,
                    if read.zoomed { "Fit" } else { "Zoom" },
                    read.zoomed,
                    "zoom-picture",
                    Message::Zoom(!read.zoomed),
                )
            });
            if evidence.is_none()
                && let Some(zoom) = zoom
            {
                acts = acts.push(zoom);
            } else if let Some(e) = evidence {
                if r.text.is_some() {
                    acts = acts.push(chip(
                        if e.copied { Icon::Check } else { Icon::Copy },
                        if e.copied { "Copied" } else { "Copy" },
                        e.copied,
                        "copy-excerpt",
                        Message::CopyExcerpt,
                    ));
                }
                if let Some(zoom) = zoom {
                    acts = acts.push(zoom);
                }
                if e.opens {
                    acts = acts.push(chip(
                        Icon::Folder,
                        "Open file",
                        false,
                        "open-file",
                        Message::OpenFile,
                    ));
                }
            }
            let meta = row![container(pills.wrap()).width(Length::Fill), acts]
                .spacing(6)
                .align_y(Alignment::Start);

            // prose is wrapped at the width of the pane, and any
            // other text has its lines as its file has them, which
            // the pane scrolls sideways for
            let grid = match read.shown {
                Some(Shown::Grid(grid)) => Some(grid),
                _ => None,
            };
            let content: El = match (read.picture, r.shown()) {
                // the cells of a sheet or of a table, once they
                // were read: the text of the record until then
                _ if grid.is_some() => {
                    grid.map_or_else(|| space().into(), |g| grid_view(g, read.cell))
                }
                // a passage of a document under its heading, its
                // paragraphs wrapped at the width of the pane
                _ if r.passage().is_some() => {
                    let (heading, body) = r.passage().unwrap_or_default();
                    let mut passage = column![].spacing(10);
                    if !heading.is_empty() {
                        passage = passage.push(
                            text(heading.to_string())
                                .size(17)
                                .wrapping(text::Wrapping::WordOrGlyph),
                        );
                    }
                    for paragraph in body.lines().filter(|l| !l.trim().is_empty()) {
                        passage =
                            passage.push(text(paragraph.to_string()).size(14).line_height(1.5));
                    }
                    scrollable(container(passage).padding(Padding {
                        top: 4.0,
                        right: 14.0,
                        bottom: 4.0,
                        left: 2.0,
                    }))
                    .height(Length::Fill)
                    .width(Length::Fill)
                    .style(theme::subtle_scrollable)
                    .id(Id::new("passage"))
                    .into()
                }
                // a picture fitted to the pane with its proportions,
                // or zoomed by the wheel and panned by the pointer
                (Some(picture), _) if read.zoomed => image::viewer(picture.clone())
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .max_scale(16.0)
                    .into(),
                (Some(picture), _) => container(
                    image(picture.clone())
                        .content_fit(iced::ContentFit::ScaleDown)
                        .width(Length::Fill)
                        .height(Length::Fill),
                )
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .into(),
                (None, Some((prose, true))) => scrollable(
                    container(text(prose).size(14).line_height(1.5)).padding(Padding {
                        top: 4.0,
                        right: 14.0,
                        bottom: 4.0,
                        left: 2.0,
                    }),
                )
                .height(Length::Fill)
                .width(Length::Fill)
                .style(theme::subtle_scrollable)
                .into(),
                // a picture has no text, nor has a scene of a
                // video, and says so only if nothing is read or was
                // said of it
                (None, Some((none, _)))
                    if none.is_empty()
                        && matches!(r.kind(), work::Kind::Picture | work::Kind::Scene) =>
                {
                    space().height(Length::Fill).into()
                }
                (None, Some((code, false))) => scrollable(
                    container(
                        text(code)
                            .font(Font::MONOSPACE)
                            .size(13)
                            .line_height(1.45)
                            .wrapping(text::Wrapping::None),
                    )
                    .padding(Padding {
                        top: 4.0,
                        right: 14.0,
                        bottom: 14.0,
                        left: 2.0,
                    }),
                )
                .direction(scrollable::Direction::Both {
                    vertical: scrollable::Scrollbar::default(),
                    horizontal: scrollable::Scrollbar::default(),
                })
                .height(Length::Fill)
                .width(Length::Fill)
                .style(theme::subtle_scrollable)
                .into(),
                (None, None) => container(
                    text("The index keeps no text for this record.")
                        .size(13)
                        .style(theme::muted_text),
                )
                .height(Length::Fill)
                .into(),
            };

            let mut col = column![head].spacing(10);
            if !tags.is_empty() || evidence.is_some() {
                col = col.push(meta);
            }
            if let Some(unread) = evidence.and_then(|e| e.unread) {
                col = col.push(
                    container(
                        row![
                            icon(Icon::Alert, 13.0, Tone::Danger),
                            text(format!(
                                "The index has not {} of this file, which could not be read.",
                                work::pages(unread)
                            ))
                            .size(12),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                    )
                    .padding([6, 10])
                    .width(Length::Fill)
                    .style(|t| theme::status_banner(t, BannerKind::Danger)),
                );
            }
            // what is said of a preview that is read from the index:
            // that it is on its way, or why there is none, over the
            // text and the place the record has in any case
            let said = match (read.reading, read.shown) {
                // the frame of a scene is of the video in the
                // directory, and not of the index
                (true, None) if r.kind() == work::Kind::Scene => {
                    Some("Reading the frame from the video\u{2026}".to_string())
                }
                (true, None) => Some("Reading the preview from the index\u{2026}".to_string()),
                (_, Some(Shown::Missing(why))) => Some(why.clone()),
                _ => None,
            };
            if let Some(said) = said {
                col = col.push(
                    container(text(said).size(12))
                        .padding([6, 10])
                        .width(Length::Fill)
                        .style(|t| theme::status_banner(t, BannerKind::Neutral)),
                );
            }
            col = col.push(h_rule()).push(content);
            col.height(Length::Fill).into()
        }
    };

    container(body)
        .padding(16)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::preview_panel)
        .into()
}

/// Empty-state card when a tool requires an open source.
fn need_target_card<'a>(title: &'a str, description: &'a str, dir_only: bool) -> El<'a> {
    let mut actions = row![
        button(
            row![
                icon(Icon::FolderPlus, 15.0, Tone::OnAccent),
                text("Open folder").size(13),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .padding([9, 14])
        .style(theme::accent_button)
        .on_press(Message::PickDirectory),
    ]
    .spacing(10);

    if !dir_only {
        actions = actions.push(
            button(
                row![
                    icon(Icon::FilePlus, 15.0, Tone::Secondary),
                    text("Open index file").size(13),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .padding([9, 14])
            .style(theme::secondary_button)
            .on_press(Message::PickFile),
        );
    }

    container(
        container(
            column![
                icon(Icon::Folder, 28.0, Tone::Accent),
                text(title).size(18),
                text(description).size(13).style(theme::secondary_text),
                actions,
            ]
            .spacing(12)
            .align_x(Alignment::Center),
        )
        .padding(28)
        .max_width(440)
        .style(theme::card),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .center_x(Length::Fill)
    .center_y(Length::Fill)
    .into()
}

impl App {
    /// What the preview of the record in view has that is read from
    /// the index.
    fn read(&self) -> Read<'_> {
        Read {
            reading: self.previewing().is_some() && self.shown().is_none(),
            shown: self.shown(),
            picture: self.picture(),
            zoomed: self.zoomed,
            cell: self.cell,
        }
    }

    pub fn view(&self) -> El<'_> {
        // the sidebar and its rule have their two places whether
        // they are shown or not, so that what is beside them keeps
        // what it has: the place of the feed, the keys of an input
        let mut root = row![].height(Length::Fill).width(Length::Fill);
        root = match self.sidebar_open {
            true => root.push(self.view_sidebar()).push(v_rule()),
            false => root.push(space().width(0)).push(space().width(0)),
        };

        let content: El = match self.settings.tab {
            Tab::Search => self.view_chat(),
            Tab::Index => self.view_index(),
            Tab::Browser => self.view_browser(),
            Tab::Build => self.view_build(),
            Tab::Mcp => self.view_mcp(),
        };

        let main = column![
            self.view_topbar(),
            h_rule(),
            container(content).width(Length::Fill).height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill);

        root = root.push(main);

        container(root)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::canvas_bg)
            .into()
    }

    fn view_topbar(&self) -> El<'_> {
        let mut left = row![].spacing(10).align_y(Alignment::Center);

        if !self.sidebar_open {
            left = left.push(icon_btn(
                Icon::PanelLeft,
                16.0,
                Tone::Secondary,
                "Show sidebar",
                "toggle-sidebar",
                false,
                Some(Message::ToggleSidebar),
            ));
            left = left.push(
                row![
                    icon(Icon::Brand, 18.0, Tone::Accent),
                    text("aildb").size(15)
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }

        if let Some(target) = self.target() {
            let kind_icon = if target.is_dir() {
                Icon::Folder
            } else {
                Icon::Database
            };
            let name = target_name(target);
            let full = target.display().to_string();
            left = left.push(
                container(
                    row![
                        icon(kind_icon, 14.0, Tone::Accent),
                        text(name).size(13),
                        text("·").size(13).style(theme::muted_text),
                        text(full)
                            .size(12)
                            .style(theme::muted_text)
                            .wrapping(text::Wrapping::None),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([5, 11])
                .style(theme::pill),
            );
        } else {
            left = left.push(text("No source selected").size(13).style(theme::muted_text));
        }

        let mut right = row![].spacing(8).align_y(Alignment::Center);

        match self.shown_status() {
            Status::Idle => {}
            Status::Working(what) => {
                right = right.push(
                    container(
                        row![
                            icon(Icon::Refresh, 13.0, Tone::Accent),
                            text(format!("{what}...")).size(12),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([5, 10])
                    .style(|t| theme::status_banner(t, BannerKind::Neutral)),
                );
            }
            Status::Done(what) => {
                right = right.push(
                    container(
                        row![
                            icon(Icon::Check, 13.0, Tone::Success),
                            text(what.as_str()).size(12).style(theme::success_text),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([5, 10])
                    .style(|t| theme::status_banner(t, BannerKind::Success)),
                );
            }
            Status::Failed(what) => {
                right = right.push(
                    container(
                        row![
                            icon(Icon::Alert, 13.0, Tone::Danger),
                            text(what.as_str()).size(12).style(theme::danger_text),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .padding([5, 10])
                    .style(|t| theme::status_banner(t, BannerKind::Danger)),
                );
            }
        }

        if self.settings.tab == Tab::Search && !self.turns.is_empty() {
            right = right.push(icon_btn(
                Icon::Plus,
                15.0,
                Tone::Secondary,
                "New search",
                "new-search-top",
                false,
                Some(Message::NewSession),
            ));
        }

        container(
            row![left, space().width(Length::Fill), right]
                .align_y(Alignment::Center)
                .spacing(12),
        )
        .padding([9, 16])
        .width(Length::Fill)
        .into()
    }

    fn view_sidebar(&self) -> El<'_> {
        // Brand & collapse toggle
        let header = row![
            row![
                icon(Icon::Brand, 20.0, Tone::Accent),
                text("aildb").size(17),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            space().width(Length::Fill),
            icon_btn(
                Icon::PanelLeft,
                16.0,
                Tone::Secondary,
                "Hide sidebar",
                "toggle-sidebar",
                false,
                Some(Message::ToggleSidebar),
            ),
        ]
        .align_y(Alignment::Center);

        // Primary "New search" action
        let new_search = container(
            button(
                row![
                    icon(Icon::Plus, 15.0, Tone::Accent),
                    text("New search").size(13),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([9, 12])
            .width(Length::Fill)
            .style(theme::secondary_button)
            .on_press(Message::NewSession),
        )
        .id(Id::new("new-search"));

        // Sources header + quick icon actions
        let sources_header = row![
            text("SOURCES").size(11).style(theme::muted_text),
            space().width(Length::Fill),
            icon_btn(
                Icon::FolderPlus,
                14.0,
                Tone::Secondary,
                "Open folder",
                "add-dir",
                false,
                Some(Message::PickDirectory),
            ),
            icon_btn(
                Icon::FilePlus,
                14.0,
                Tone::Secondary,
                "Open index file",
                "add-file",
                false,
                Some(Message::PickFile),
            ),
            icon_btn(
                Icon::Terminal,
                14.0,
                if self.path_input_open {
                    Tone::Accent
                } else {
                    Tone::Secondary
                },
                "Enter path",
                "toggle-path",
                self.path_input_open,
                Some(Message::TogglePathEntry),
            ),
        ]
        .spacing(2)
        .align_y(Alignment::Center);

        let mut target_list = column![].spacing(3);
        if self.settings.targets.is_empty() {
            target_list = target_list.push(
                container(
                    text("Open a folder or .aildb file to start searching.")
                        .size(12)
                        .style(theme::muted_text),
                )
                .padding([8, 6]),
            );
        } else {
            for (idx, t) in self.settings.targets.iter().enumerate() {
                let active = self.target() == Some(t.path.as_path());
                let name = target_name(&t.path);
                let kind_icon = if t.is_directory() {
                    Icon::Folder
                } else {
                    Icon::Database
                };
                let pin_icon = if t.pinned { Icon::PinFilled } else { Icon::Pin };
                let pin_tone = if t.pinned { Tone::Accent } else { Tone::Muted };

                let open_btn = button(
                    row![
                        icon(
                            kind_icon,
                            14.0,
                            if active {
                                Tone::Accent
                            } else {
                                Tone::Secondary
                            }
                        ),
                        text(name)
                            .size(13)
                            .wrapping(text::Wrapping::None)
                            .width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([7, 8])
                .width(Length::Fill)
                .style(theme::nav_item(active))
                .on_press(Message::Open(t.path.clone()));

                target_list = target_list.push(
                    row![
                        open_btn,
                        icon_btn(
                            pin_icon,
                            13.0,
                            pin_tone,
                            if t.pinned { "Unpin" } else { "Pin" },
                            format!("pin-{idx}"),
                            false,
                            Some(Message::Pin(t.path.clone())),
                        ),
                        danger_icon_btn(
                            Icon::Close,
                            13.0,
                            "Remove from list",
                            format!("remove-{idx}"),
                            Message::Remove(t.path.clone()),
                        ),
                    ]
                    .spacing(2)
                    .align_y(Alignment::Center),
                );
            }
        }

        // Tools section
        let mut tools = column![text("TOOLS").size(11).style(theme::muted_text)].spacing(4);
        for tab in Tab::ALL {
            let active = self.settings.tab == tab;
            let tab_icon = match tab {
                Tab::Search => Icon::Search,
                Tab::Index => Icon::Layers,
                Tab::Browser => Icon::List,
                Tab::Build => Icon::Hammer,
                Tab::Mcp => Icon::Plug,
            };
            tools = tools.push(
                button(
                    row![
                        icon(
                            tab_icon,
                            15.0,
                            if active {
                                Tone::Accent
                            } else {
                                Tone::Secondary
                            }
                        ),
                        text(tab.name()).size(13),
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center),
                )
                .padding([7, 9])
                .width(Length::Fill)
                .style(theme::nav_item(active))
                .on_press(Message::Tab(tab)),
            );
        }

        // Footer theme switch
        let theme_toggle = container(
            button(
                row![
                    icon(
                        if self.settings.light {
                            Icon::Moon
                        } else {
                            Icon::Sun
                        },
                        15.0,
                        Tone::Secondary
                    ),
                    text(if self.settings.light {
                        "Dark mode"
                    } else {
                        "Light mode"
                    })
                    .size(13),
                ]
                .spacing(9)
                .align_y(Alignment::Center),
            )
            .padding([7, 9])
            .width(Length::Fill)
            .style(theme::ghost_button(false))
            .on_press(Message::Light(!self.settings.light)),
        )
        .id(Id::new("toggle-theme"));

        let mut side = column![header, new_search, sources_header].spacing(10);

        if self.path_input_open {
            side = side.push(
                row![
                    text_input("/path/to/folder or .aildb", &self.entry)
                        .id(Id::new("path-input"))
                        .on_input(Message::Entry)
                        .on_submit(Message::AddEntry)
                        .padding([7, 9])
                        .size(12)
                        .style(theme::field_input)
                        .width(Length::Fill),
                    icon_btn(
                        Icon::Check,
                        14.0,
                        Tone::Accent,
                        "Open path",
                        "submit-path",
                        false,
                        Some(Message::AddEntry),
                    ),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            );
        }

        let [this, engine] = crate::versions();
        let versions = container(
            column![
                text(this).size(10).style(theme::muted_text),
                text(engine).size(10).style(theme::muted_text),
            ]
            .spacing(2),
        )
        .padding([0, 9])
        .id(Id::new("versions"));

        side = side
            .push(
                scrollable(target_list)
                    .height(Length::Fill)
                    .style(theme::subtle_scrollable),
            )
            .push(h_rule())
            .push(tools)
            .push(h_rule())
            .push(theme_toggle)
            .push(versions);

        container(side.padding(12))
            .width(260)
            .height(Length::Fill)
            .style(theme::sidebar)
            .into()
    }

    /// Main text interaction screen: a welcome while nothing was
    /// asked, and then the feed of the turns, with the composer under
    /// either, in one place, and the preview panel at the right once a
    /// record is chosen.
    fn view_chat(&self) -> El<'_> {
        let body: El =
            if self.turns.is_empty() {
                self.view_chat_welcome()
            } else {
                let mut feed = column![].spacing(FEED_GAP).width(Length::Fill);
                if self.kept_sources() > 0
                    && let Some(t) = self.target()
                {
                    feed = feed.push(
                        text(format!(
                            "The questions asked of {} since the window was opened. Each source \
                         keeps its own, and has them back when it is opened again.",
                            target_name(t)
                        ))
                        .size(12)
                        .style(theme::muted_text),
                    );
                }
                for (turn_idx, turn) in self.turns.iter().enumerate() {
                    feed = feed.push(self.view_turn(turn_idx, turn));
                }
                scrollable(
                    container(container(feed).max_width(760).width(Length::Fill).padding(
                        Padding {
                            top: 22.0,
                            right: 20.0,
                            bottom: FEED_END,
                            left: 20.0,
                        },
                    ))
                    .width(Length::Fill)
                    .center_x(Length::Fill),
                )
                .id(Id::new(FEED))
                .on_scroll(|v| {
                    Message::Scrolled(Place {
                        offset: v.absolute_offset().y,
                        height: v.bounds().height,
                        content: v.content_bounds().height,
                    })
                })
                .height(Length::Fill)
                .width(Length::Fill)
                .style(theme::subtle_scrollable)
                .into()
            };

        let bottom_composer = container(
            container(self.view_composer())
                .max_width(760)
                .width(Length::Fill),
        )
        .padding(Padding {
            top: 8.0,
            right: 20.0,
            bottom: 18.0,
            left: 20.0,
        })
        .center_x(Length::Fill);

        // the composer is the second of the two whatever is above it,
        // and the preview comes after them: neither loses its place
        // when the other appears
        let chat_col = column![
            container(body).height(Length::Fill).width(Length::Fill),
            bottom_composer
        ]
        .height(Length::Fill)
        .width(Length::FillPortion(6));

        let mut all = row![chat_col]
            .spacing(8)
            .height(Length::Fill)
            .width(Length::Fill);
        let selected = self.selected_row();
        if self.preview_open
            && let Some(record) = selected
        {
            let evidence = Evidence {
                copied: self.excerpt_copied,
                opens: record.path().is_some() && self.target().is_some_and(|t| t.is_dir()),
                unread: self.selected_found().and_then(|f| f.unread(record)),
                least: self.selected_found().and_then(|f| f.least),
            };
            all = all.push(
                container(document_preview(
                    selected,
                    true,
                    true,
                    Some(evidence),
                    self.read(),
                ))
                .padding(Padding {
                    top: 14.0,
                    right: 16.0,
                    bottom: 16.0,
                    left: 0.0,
                })
                .width(Length::FillPortion(5))
                .height(Length::Fill),
            );
        }
        all.into()
    }

    fn view_chat_welcome(&self) -> El<'_> {
        let (headline, subtitle) = match self.target() {
            Some(t) if t.is_dir() && self.unindexed() => (
                format!("{} has no index yet", target_name(t)),
                "A directory is searched once it has an index, which the Index view makes."
                    .to_string(),
            ),
            Some(t) if t.is_dir() => (
                format!("Search {}", target_name(t)),
                "Ask in natural language to retrieve matching passages from this directory."
                    .to_string(),
            ),
            Some(t) => (
                format!("Query {}", target_name(t)),
                "Enter comma-separated vector coordinates to search this index file.".to_string(),
            ),
            None => (
                "What would you like to find?".to_string(),
                "Open a folder or index file, or paste its path below to begin.".to_string(),
            ),
        };

        let mut hero = column![
            container(icon(Icon::Brand, 32.0, Tone::Accent))
                .padding(14)
                .style(theme::accent_pill),
            text(headline).size(28),
            text(subtitle).size(14).style(theme::secondary_text),
        ]
        .spacing(12)
        .align_x(Alignment::Center)
        .max_width(720)
        .width(Length::Fill);

        if self.target().is_none() {
            let quick = row![
                button(
                    row![
                        icon(Icon::FolderPlus, 15.0, Tone::Accent),
                        text("Open folder").size(13),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .style(theme::chip_button(false))
                .on_press(Message::PickDirectory),
                button(
                    row![
                        icon(Icon::FilePlus, 15.0, Tone::Secondary),
                        text("Open index file").size(13),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([8, 14])
                .style(theme::chip_button(false))
                .on_press(Message::PickFile),
            ]
            .spacing(10);
            hero = hero.push(quick);
        } else if self.unindexed() {
            hero = hero.push(self.to_index_button());
        }

        container(hero)
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
    }

    /// The button that opens the Index view, for a directory that
    /// has no index.
    fn to_index_button(&self) -> El<'_> {
        container(
            button(
                row![
                    icon(Icon::Layers, 14.0, Tone::OnAccent),
                    text("Open Index").size(13),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .padding([8, 14])
            .style(theme::accent_button)
            .on_press(Message::Tab(Tab::Index)),
        )
        .id(Id::new("to-index"))
        .into()
    }

    fn view_composer(&self) -> El<'_> {
        let directory = self.target().is_some_and(|t| t.is_dir());
        let placeholder = match self.target() {
            Some(t) if t.is_dir() => "Ask in words...",
            Some(_) => "Enter vector values, separated by commas...",
            None => "Paste a folder or index path, or open one below...",
        };

        let input = text_input(placeholder, &self.asked.query)
            .id(Id::new(COMPOSER))
            .on_input(Message::Query)
            .on_submit(Message::Search)
            .padding([8, 6])
            .size(15)
            .style(theme::composer_input);

        let set = self.asked.set();
        let custom_opts = !set.is_empty();
        // the button says what is set, by its name
        let options_label = match set.as_slice() {
            [] => "Options".to_string(),
            [(one, _)] => format!("{one} set"),
            [(one, _), (two, _)] => format!("{one}, {two} set"),
            more => format!("{} options set", more.len()),
        };
        let options_chip = container(
            button(
                row![
                    icon(
                        Icon::Sliders,
                        14.0,
                        if self.options_open || custom_opts {
                            Tone::Accent
                        } else {
                            Tone::Secondary
                        }
                    ),
                    text(options_label).size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding([6, 10])
            .style(theme::chip_button(self.options_open || custom_opts))
            .on_press(Message::ToggleOptions),
        )
        .id(Id::new("toggle-options"));

        let can_send = !self.busy();
        let send_btn = container(
            button(icon(
                Icon::ArrowUp,
                16.0,
                if can_send {
                    Tone::OnAccent
                } else {
                    Tone::Muted
                },
            ))
            .padding(9)
            .style(theme::accent_button)
            .on_press_maybe(can_send.then_some(Message::Search)),
        )
        .id(Id::new("send-query"));

        let toolbar = row![
            icon_btn(
                Icon::FolderPlus,
                15.0,
                Tone::Secondary,
                "Open folder",
                "composer-pick-dir",
                false,
                Some(Message::PickDirectory),
            ),
            icon_btn(
                Icon::FilePlus,
                15.0,
                Tone::Secondary,
                "Open index file",
                "composer-pick-file",
                false,
                Some(Message::PickFile),
            ),
            options_chip,
            space().width(Length::Fill),
            tooltip(
                send_btn,
                container(text("Search").size(12))
                    .padding([5, 9])
                    .style(theme::tooltip_box),
                tooltip::Position::Top,
            )
            .gap(6),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let mut box_col = column![input].spacing(8);

        if self.options_open {
            let mut opts = row![
                field("Results", "10", &self.asked.limit, Message::Limit).width(80),
                field(
                    "Filters",
                    "language=rust path^=src/",
                    &self.asked.filters,
                    Message::Filters
                )
                .width(Length::Fill),
                field("Recall", "exact", &self.asked.recall, Message::Recall).width(84),
                field("Least score", "any", &self.asked.least, Message::Least).width(96),
            ]
            .spacing(10)
            .align_y(Alignment::End);

            if directory {
                opts = opts.push(
                    container(check("No refresh", self.asked.stale, Message::Stale)).padding(
                        Padding {
                            top: 0.0,
                            right: 0.0,
                            bottom: 8.0,
                            left: 4.0,
                        },
                    ),
                );
            }
            box_col = box_col.push(h_rule()).push(opts);
        }

        // what is set is seen while the options are closed, with the
        // one action that takes all of it away
        if custom_opts && !self.options_open {
            let mut chips = row![].spacing(6).align_y(Alignment::Center);
            for (_, shown) in &set {
                chips = chips.push(
                    container(text(shown.clone()).size(11).style(theme::secondary_text))
                        .padding([2, 8])
                        .style(theme::pill),
                );
            }
            chips = chips.push(
                container(
                    button(text("Clear").size(11))
                        .padding([2, 8])
                        .style(theme::chip_button(false))
                        .on_press(Message::ClearOptions),
                )
                .id(Id::new("clear-options")),
            );
            box_col = box_col.push(chips);
        }

        box_col = box_col.push(toolbar);

        container(box_col)
            .padding([12, 14])
            .width(Length::Fill)
            .style(theme::composer)
            .into()
    }

    fn view_turn<'a>(&'a self, turn_idx: usize, turn: &'a Turn) -> El<'a> {
        // User prompt bubble (right-aligned)
        let mut user_col = column![text(turn.query.as_str()).size(15)].spacing(6);
        if !turn.set.is_empty() {
            let mut chips = row![].spacing(6);
            for (_, shown) in &turn.set {
                chips = chips.push(
                    container(text(shown.as_str()).size(11).style(theme::secondary_text))
                        .padding([2, 8])
                        .style(theme::pill),
                );
            }
            user_col = user_col.push(chips);
        }

        let user_row = row![
            space().width(Length::FillPortion(2)),
            container(user_col)
                .padding([11, 15])
                .style(theme::user_bubble)
                .max_width(560),
        ]
        .width(Length::Fill);

        // Response block (left-aligned)
        let response: El = match &turn.outcome {
            TurnOutcome::Searching => row![
                icon(Icon::Brand, 16.0, Tone::Accent),
                text("Searching...").size(14).style(theme::secondary_text),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into(),
            TurnOutcome::Error(err) => container(
                row![
                    icon(Icon::Alert, 16.0, Tone::Danger),
                    text(err.as_str()).size(13).style(theme::danger_text),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([10, 14])
            .width(Length::Fill)
            .style(|t| theme::status_banner(t, BannerKind::Danger))
            .into(),
            TurnOutcome::NoIndex => container(
                column![
                    row![
                        icon(Icon::Layers, 16.0, Tone::Accent),
                        text("This directory has no index yet, so nothing of it was searched.")
                            .size(13),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    text(
                        "The Index view makes one: it reads the files, and a model turns \
                         their passages into vectors. Ask again when it is done."
                    )
                    .size(12)
                    .style(theme::secondary_text),
                    self.to_index_button(),
                ]
                .spacing(8),
            )
            .padding([12, 14])
            .width(Length::Fill)
            .style(theme::card)
            .into(),
            TurnOutcome::Results(found) => self.view_found(turn_idx, turn, found),
        };

        let mut all = column![user_row].spacing(12).width(Length::Fill);
        // the device that this search was not on, whatever it found
        if let Some(note) = &turn.note {
            all = all.push(device_gone(note));
        }
        all.push(response).into()
    }

    /// What a search found: how many, of which model and how a score
    /// is read, what the refresh did, and the records.
    fn view_found<'a>(&'a self, turn_idx: usize, turn: &'a Turn, found: &'a Found) -> El<'a> {
        let shown = found.rows.len()
            + if turn.below_shown {
                found.below.len()
            } else {
                0
            };
        let summary_label = match shown {
            0 => "No matching records found.".to_string(),
            n => format!(
                "{} matching {}",
                n,
                if n == 1 { "record" } else { "records" }
            ),
        };
        let mut block = column![
            row![
                icon(Icon::Brand, 16.0, Tone::Accent),
                text(summary_label).size(13).style(theme::secondary_text),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8)
        .width(Length::Fill);

        if found.refresh == Refresh::Busy {
            block = block.push(
                container(
                    row![
                        icon(Icon::Alert, 13.0, Tone::Danger),
                        text(
                            "Another program was writing the index, so it was not refreshed: \
                             these are of the index as it was published last."
                        )
                        .size(12),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .style(|t| theme::status_banner(t, BannerKind::Neutral)),
            );
        }

        // the files that the index has no record of because they
        // could not be read: said on the turn, which may have found
        // nothing for that
        let skipped = found.skipped_lines();
        if !skipped.is_empty() {
            block = block.push(
                container(
                    column![
                        row![
                            icon(Icon::Alert, 13.0, Tone::Danger),
                            text(work::could_not_be_read(skipped.len())).size(12),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                        unread_list(skipped, "search-unread"),
                    ]
                    .spacing(6),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .style(|t| theme::status_banner(t, BannerKind::Neutral)),
            );
        }

        // the pictures that the index has no record of for the lack
        // of a projector: said on the turn, which may have found
        // nothing for that
        if found.images_skipped > 0 {
            block = block.push(
                container(
                    row![
                        icon(Icon::Alert, 13.0, Tone::Danger),
                        text(format!(
                            "{} Name one in the field of the projector of the Index view, \
                             and index the directory again.",
                            work::pictures_left_out(found.images_skipped)
                        ))
                        .size(12),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .style(|t| theme::status_banner(t, BannerKind::Neutral)),
            );
        }

        // the recordings and the videos of which the index has not
        // what is said, for the lack of a model of speech
        if found.speech_skipped > 0 {
            block = block.push(
                container(
                    row![
                        icon(Icon::Alert, 13.0, Tone::Danger),
                        text(format!(
                            "{} {}",
                            work::recordings_left_out(found.speech_skipped),
                            match work::hears() {
                                true =>
                                    "Name one in the field of the model of speech of the Index \
                                     view, and index the directory again.",
                                false =>
                                    "This aildb-desktop was built without the engine of speech.",
                            }
                        ))
                        .size(12),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .style(|t| theme::status_banner(t, BannerKind::Neutral)),
            );
        }

        // the tracks of recordings and videos that the index has a
        // part of alone: a search finds nothing of the rest
        let tracks = found.incomplete_lines();
        if !tracks.is_empty() {
            block = block.push(
                container(
                    column![
                        row![
                            icon(Icon::Alert, 13.0, Tone::Danger),
                            text(work::not_read_whole(tracks.len())).size(12),
                        ]
                        .spacing(7)
                        .align_y(Alignment::Center),
                        unread_list(tracks, "search-incomplete"),
                    ]
                    .spacing(6),
                )
                .padding([6, 10])
                .width(Length::Fill)
                .style(|t| theme::status_banner(t, BannerKind::Neutral)),
            );
        }

        // how a score is read, once: under the turn that is last
        if shown > 0 && turn_idx + 1 == self.turns.len() {
            let model = match found.model.as_str() {
                "" => String::new(),
                m => format!("Model: {}. ", target_name(std::path::Path::new(m))),
            };
            block = block.push(
                text(format!("{model}{}", found.score_line()))
                    .size(11)
                    .style(theme::muted_text),
            );
        }

        // nothing is near enough: said, with the nearest of what is
        // below the least score within reach
        if !found.below.is_empty() && !turn.below_shown {
            let nearest = found.score(found.below[0].score);
            let said = match found.rows.len() {
                0 => format!(
                    "Nothing of this source scored the least that was asked for: the nearest \
                     record scored {nearest}. It may have no answer to this question."
                ),
                _ => format!(
                    "{} more scored below the least that was asked for, the nearest of them \
                     {nearest}.",
                    work::counted(found.below.len() as u64, "record")
                ),
            };
            block = block.push(
                container(
                    column![
                        text(said).size(12),
                        container(
                            button(text("Show them anyway").size(12))
                                .padding([5, 10])
                                .style(theme::chip_button(false))
                                .on_press(Message::ShowBelow(turn_idx)),
                        )
                        .id(Id::from(format!("show-below-{turn_idx}"))),
                    ]
                    .spacing(8),
                )
                .padding([10, 14])
                .width(Length::Fill)
                .style(theme::card),
            );
        }

        let below = turn.below_shown.then_some(&found.below);
        for (row_idx, r) in found
            .rows
            .iter()
            .chain(below.into_iter().flatten())
            .enumerate()
        {
            if row_idx == found.rows.len() {
                block = block.push(
                    text("Below the least score that was asked for:")
                        .size(12)
                        .style(theme::muted_text),
                );
            }
            let selected = self.preview_open
                && self.active_turn == Some(turn_idx)
                && self.selected == Some(row_idx);

            let top = row![
                container(
                    text(format!("#{}", r.rank))
                        .font(Font::MONOSPACE)
                        .size(11)
                        .style(if selected {
                            theme::accent_text
                        } else {
                            theme::secondary_text
                        }),
                )
                .padding([2, 7])
                .style(if selected {
                    theme::accent_pill
                } else {
                    theme::pill
                }),
                text(r.title())
                    .size(14)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .width(Length::Fill),
                container(
                    text(found.score(r.score))
                        .font(Font::MONOSPACE)
                        .size(11)
                        .style(theme::secondary_text),
                )
                .padding([2, 7])
                .style(theme::pill),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            let mut card_col = column![top].spacing(6);
            // a picture drawn small, once it was made so
            let thumb = self.thumb(r);

            let mut tags = r.tags();
            if let Some(unread) = found.unread(r) {
                tags.push(format!("{} not read", work::pages(unread)));
            }
            if !tags.is_empty() {
                card_col = card_col.push(
                    text(
                        tags.into_iter()
                            .take(5)
                            .collect::<Vec<_>>()
                            .join("  \u{b7}  "),
                    )
                    .size(11)
                    .style(theme::muted_text),
                );
            }

            if let Some(raw) = &r.text {
                let preview_text = snippet(raw);
                if !preview_text.is_empty() {
                    card_col = card_col.push(
                        text(preview_text)
                            .font(Font::MONOSPACE)
                            .size(12)
                            .style(theme::secondary_text)
                            .line_height(1.4),
                    );
                }
            }

            let card: El = match thumb {
                Some(small) => row![
                    image(small.clone())
                        .content_fit(iced::ContentFit::Contain)
                        .width(Length::Fixed(64.0))
                        .height(Length::Fixed(64.0)),
                    card_col.width(Length::Fill),
                ]
                .spacing(12)
                .align_y(Alignment::Center)
                .into(),
                None => card_col.into(),
            };
            block = block.push(
                button(card)
                    .padding([11, 14])
                    .width(Length::Fill)
                    .style(theme::result_card_button(selected))
                    .on_press(Message::SelectResult(turn_idx, row_idx)),
            );
        }
        block.into()
    }

    fn view_index(&self) -> El<'_> {
        let Some(dir) = self.target().filter(|t| t.is_dir()) else {
            return need_target_card(
                "Index a directory",
                "Select or open a directory in the sidebar to build or refresh its local vector index.",
                true,
            );
        };
        let i = &self.indexing;
        let can_run = !self.busy();
        let can_stop = self.stop.is_some();

        let mut model_col = column![text("Embedding Model").size(15)].spacing(12);
        if let Some(line) = self.origin.line() {
            model_col = model_col.push(
                container(text(line).size(12))
                    .padding([8, 10])
                    .width(Length::Fill)
                    .style(|t| theme::status_banner(t, BannerKind::Neutral))
                    .id(Id::new("model-origin")),
            );
        }
        let model_card = container(
            model_col
                .push(
                    row![
                        field(
                            "GGUF model file",
                            "/path/to/model.gguf",
                            &i.model,
                            Message::Model
                        )
                        .width(Length::Fill),
                        button(
                            row![
                                icon(Icon::Folder, 14.0, Tone::Secondary),
                                text("Browse").size(13),
                            ]
                            .spacing(7)
                            .align_y(Alignment::Center),
                        )
                        .padding([9, 14])
                        .style(theme::secondary_button)
                        .on_press(Message::PickModel),
                    ]
                    .spacing(10)
                    .align_y(Alignment::End),
                )
                .push(
                    row![
                        field(
                            "Projector of a model of images (optional)",
                            "/path/to/mmproj.gguf",
                            &i.projector,
                            Message::Projector
                        )
                        .width(Length::Fill),
                        button(
                            row![
                                icon(Icon::Folder, 14.0, Tone::Secondary),
                                text("Browse").size(13),
                            ]
                            .spacing(7)
                            .align_y(Alignment::Center),
                        )
                        .padding([9, 14])
                        .style(theme::secondary_button)
                        .on_press(Message::PickProjector),
                    ]
                    // the model of speech beside it, in an executable
                    // that hears: neither is of the model of texts
                    .extend(work::hears().then(|| {
                        field(
                            "Model of speech of whisper.cpp (optional)",
                            "/path/to/ggml-model.bin",
                            &i.speech_model,
                            Message::SpeechModel,
                        )
                        .width(Length::Fill)
                        .into()
                    }))
                    .extend(work::hears().then(|| {
                        button(
                            row![
                                icon(Icon::Folder, 14.0, Tone::Secondary),
                                text("Browse").size(13),
                            ]
                            .spacing(7)
                            .align_y(Alignment::Center),
                        )
                        .padding([9, 14])
                        .style(theme::secondary_button)
                        .on_press(Message::PickSpeechModel)
                        .into()
                    }))
                    .spacing(10)
                    .align_y(Alignment::End),
                )
                .extend(
                    media_note().map(|note| text(note).size(12).style(theme::muted_text).into()),
                )
                .push(
                    row![
                        field(
                            "Document prefix",
                            "search_document: ",
                            &i.document_prefix,
                            Message::DocumentPrefix
                        )
                        .width(Length::Fill),
                        field(
                            "Query prefix",
                            "search_query: ",
                            &i.query_prefix,
                            Message::QueryPrefix
                        )
                        .width(Length::Fill),
                    ]
                    .spacing(12),
                )
                .push(self.device_gone.as_deref().map(device_gone))
                .push(
                    column![
                        text("Computed on").size(12).style(theme::secondary_text),
                        container(
                            pick_list(
                                self.devices.as_slice(),
                                self.device().cloned(),
                                Message::Device
                            )
                            .text_size(13)
                            .padding([8, 10])
                            .width(Length::Fill)
                        )
                        .id(Id::new("device")),
                        text(
                            "The device that indexes this directory and embeds the questions \
                             asked of it, of those the engine of this program computes on."
                        )
                        .size(11)
                        .style(theme::muted_text),
                    ]
                    .spacing(5),
                ),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card);

        let chunk_card = container(
            column![
                text("Chunking & Storage").size(15),
                row![
                    field("Lines per chunk", "40", &i.lines, Message::Lines).width(140),
                    field("Bytes per chunk", "1500", &i.bytes, Message::Bytes).width(140),
                    space().width(Length::Fill),
                ]
                .spacing(12),
                row![
                    check("Keep text", i.store, Message::Store),
                    check("Groups", i.groups, Message::Groups),
                    check("8-bit integers", i.integers, Message::Integers),
                ]
                .spacing(20),
            ]
            .spacing(12),
        )
        .padding(18)
        .width(Length::Fill)
        .style(theme::card);

        let actions = row![
            button(
                row![
                    icon(
                        Icon::Play,
                        14.0,
                        if can_run { Tone::OnAccent } else { Tone::Muted }
                    ),
                    text("Index directory").size(13),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([10, 16])
            .style(theme::accent_button)
            .on_press_maybe(can_run.then_some(Message::RunIndex)),
            button(
                row![
                    icon(
                        Icon::Stop,
                        14.0,
                        if can_stop {
                            Tone::Secondary
                        } else {
                            Tone::Muted
                        }
                    ),
                    text("Stop").size(13),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding([10, 16])
            .style(theme::secondary_button)
            .on_press_maybe(self.stop.as_ref().map(|_| Message::StopIndex)),
        ]
        .spacing(10);

        let mut content = column![
            page_header(
                Icon::Layers,
                "Index Directory",
                dir.display().to_string(),
                None
            ),
            model_card,
            chunk_card,
            actions,
        ]
        .spacing(14)
        .max_width(820)
        .width(Length::Fill);

        if let Some(p) = self.progress {
            content = content.push(
                container(
                    column![
                        row![
                            text("Indexing in progress").size(13),
                            space().width(Length::Fill),
                            text(match p.transcribed_ms {
                                0 => format!(
                                    "{} / {} files  ·  {} chunks",
                                    p.files_done, p.files, p.embedded
                                ),
                                // it goes on while a long recording
                                // is heard, where the others stay
                                heard => format!(
                                    "{} / {} files  ·  {} chunks  ·  {} heard",
                                    p.files_done,
                                    p.files,
                                    p.embedded,
                                    work::clock(heard)
                                ),
                            })
                            .size(12)
                            .style(theme::secondary_text),
                        ],
                        progress_bar(0.0..=p.files.max(1) as f32, p.files_done as f32),
                    ]
                    .spacing(8),
                )
                .padding(16)
                .width(Length::Fill)
                .style(theme::card),
            );
        }

        if let Some(ran) = &self.summary {
            let mut said = column![].spacing(6);
            for sentence in ran.sentences() {
                said = said.push(text(sentence).size(13).line_height(1.4));
            }
            // the files that could not be read, each with why, in a
            // list of its own height, so that many of them leave the
            // sentences in view
            let unread = ran.unread();
            if !unread.is_empty() {
                said = said.push(unread_list(unread, "index-unread"));
            }
            // and the tracks of recordings and videos that were not
            // read whole, under a sentence of their own
            let tracks = ran.incomplete();
            if !tracks.is_empty() {
                said = said
                    .push(
                        text(work::not_read_whole(tracks.len()))
                            .size(13)
                            .line_height(1.4),
                    )
                    .push(unread_list(tracks, "index-incomplete"));
            }
            content = content.push(
                container(said)
                    .padding([12, 16])
                    .width(Length::Fill)
                    .style(theme::card)
                    .id(Id::new("index-summary")),
            );
        }

        scrollable(
            container(content)
                .padding(24)
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .height(Length::Fill)
        .width(Length::Fill)
        .style(theme::subtle_scrollable)
        .into()
    }

    fn view_browser(&self) -> El<'_> {
        let Some(target) = self.target() else {
            return need_target_card(
                "Browse an index",
                "Open a directory or an .aildb file to verify integrity and inspect stored records.",
                false,
            );
        };
        let b = &self.browsed;
        let selected = self.record.and_then(|i| b.records.get(i));
        let can_prev = !self.busy() && b.first > 0;
        let can_next = !self.busy() && b.first + b.records.len() < b.total;

        let controls = row![
            button(
                row![
                    icon(Icon::Refresh, 14.0, Tone::Secondary),
                    text("Check file").size(13),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .padding([8, 12])
            .style(theme::secondary_button)
            .on_press_maybe((!self.busy()).then_some(Message::Browse)),
            text(match b.records.len() {
                0 => String::new(),
                n => format!("{}–{} of {}", b.first + 1, b.first + n, b.total),
            })
            .size(12)
            .style(theme::secondary_text),
            icon_btn(
                Icon::ChevronLeft,
                15.0,
                if can_prev {
                    Tone::Secondary
                } else {
                    Tone::Muted
                },
                "Previous page",
                "page-prev",
                false,
                can_prev.then_some(Message::BrowsePage(false)),
            ),
            icon_btn(
                Icon::ChevronRight,
                15.0,
                if can_next {
                    Tone::Secondary
                } else {
                    Tone::Muted
                },
                "Next page",
                "page-next",
                false,
                can_next.then_some(Message::BrowsePage(true)),
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        let mut records_col = column![].spacing(4);
        for (i, r) in b.records.iter().enumerate() {
            let active = self.record == Some(i);
            records_col = records_col.push(
                button(
                    row![
                        text(format!("{:>4}", r.rank))
                            .font(Font::MONOSPACE)
                            .size(12)
                            .style(if active {
                                theme::accent_text
                            } else {
                                theme::muted_text
                            }),
                        text(r.name.as_str())
                            .font(Font::MONOSPACE)
                            .size(13)
                            .wrapping(text::Wrapping::None)
                            .width(Length::Fill),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding([8, 10])
                .width(Length::Fill)
                .style(theme::nav_item(active))
                .on_press(Message::SelectRecord(i)),
            );
        }

        let mut page = column![page_header(
            Icon::List,
            "Index Browser",
            target.display().to_string(),
            Some(controls.into()),
        )]
        .spacing(14)
        .height(Length::Fill)
        .width(Length::Fill);

        if !b.report.is_empty() {
            page = page.push(stats_grid(&b.report));
        }

        page = page.push(
            row![
                container(
                    scrollable(records_col)
                        .height(Length::Fill)
                        .style(theme::subtle_scrollable)
                )
                .padding(10)
                .width(Length::FillPortion(2))
                .height(Length::Fill)
                .style(theme::card),
                container(document_preview(selected, false, false, None, self.read()))
                    .width(Length::FillPortion(3))
                    .height(Length::Fill),
            ]
            .spacing(12)
            .height(Length::Fill),
        );

        container(page)
            .padding(20)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn view_build(&self) -> El<'_> {
        let b = &self.building;
        let can_run = !self.busy();

        let form = container(
            column![
                row![
                    field(
                        "Records (JSON Lines)",
                        "/path/to/records.jsonl",
                        &b.records,
                        Message::BuildRecords
                    )
                    .width(Length::Fill),
                    icon_btn(
                        Icon::Folder,
                        15.0,
                        Tone::Secondary,
                        "Choose records file",
                        "pick-build-records",
                        false,
                        Some(Message::PickBuildRecords),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::End),
                row![
                    field(
                        "Vectors (optional binary32 file)",
                        "/path/to/vectors.f32",
                        &b.vectors,
                        Message::BuildVectors
                    )
                    .width(Length::Fill),
                    icon_btn(
                        Icon::Folder,
                        15.0,
                        Tone::Secondary,
                        "Choose vectors file",
                        "pick-build-vectors",
                        false,
                        Some(Message::PickBuildVectors),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::End),
                row![
                    field(
                        "Output index file",
                        "/path/to/index.aildb",
                        &b.out,
                        Message::BuildOut
                    )
                    .width(Length::Fill),
                    icon_btn(
                        Icon::FilePlus,
                        15.0,
                        Tone::Secondary,
                        "Choose output path",
                        "pick-build-out",
                        false,
                        Some(Message::PickBuildOut),
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::End),
                row![
                    field(
                        "Dimension",
                        "from records",
                        &b.dimension,
                        Message::BuildDimension
                    )
                    .width(160),
                    column![
                        text("Measure").size(12).style(theme::secondary_text),
                        pick_list(MEASURES, Some(b.measure), Message::BuildMeasure)
                            .padding([8, 10]),
                    ]
                    .spacing(5),
                    space().width(Length::Fill),
                ]
                .spacing(14)
                .align_y(Alignment::End),
                row![
                    check("8-bit integers", b.integers, Message::BuildIntegers),
                    check("Groups", b.groups, Message::BuildGroups),
                ]
                .spacing(20),
            ]
            .spacing(14),
        )
        .padding(20)
        .width(Length::Fill)
        .style(theme::card);

        let action = button(
            row![
                icon(
                    Icon::Hammer,
                    15.0,
                    if can_run { Tone::OnAccent } else { Tone::Muted }
                ),
                text("Build index").size(13),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([10, 18])
        .style(theme::accent_button)
        .on_press_maybe(can_run.then_some(Message::RunBuild));

        let content = column![
            page_header(
                Icon::Hammer,
                "Build Index",
                "Compile a portable .aildb file from JSON Lines records and vectors.".to_string(),
                None
            ),
            form,
            action,
        ]
        .spacing(14)
        .max_width(780)
        .width(Length::Fill);

        scrollable(
            container(content)
                .padding(24)
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .height(Length::Fill)
        .width(Length::Fill)
        .style(theme::subtle_scrollable)
        .into()
    }

    fn view_mcp(&self) -> El<'_> {
        let Some(target) = self.target() else {
            return need_target_card(
                "MCP Integration",
                "Open a folder or index file to generate ready-to-paste MCP client snippets.",
                false,
            );
        };

        let mut content = column![page_header(
            Icon::Plug,
            "MCP Integration",
            format!("Connect AI clients to {} via aildb mcp.", target.display()),
            None
        )]
        .spacing(14)
        .max_width(820)
        .width(Length::Fill);

        if !self.engine_found() {
            content = content.push(
                container(
                    row![
                        icon(Icon::Alert, 14.0, Tone::Danger),
                        text(
                            "No command aildb is beside this program or in a directory of \
                             PATH. The lines below name it, and a client that is given them \
                             does not find it until aildb is installed there: the installer \
                             of aildb puts it beside this program."
                        )
                        .size(12),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding([10, 14])
                .width(Length::Fill)
                .style(|t| theme::status_banner(t, BannerKind::Danger))
                .id(Id::new("no-engine")),
            );
        }

        for (i, (title, what)) in self.exports().into_iter().enumerate() {
            let copied = self.copied == Some(i);
            let copy_btn = container(
                button(
                    row![
                        icon(
                            if copied { Icon::Check } else { Icon::Copy },
                            14.0,
                            if copied {
                                Tone::Success
                            } else {
                                Tone::Secondary
                            }
                        ),
                        text(if copied { "Copied" } else { "Copy" }).size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding([6, 11])
                .style(theme::chip_button(copied))
                .on_press(Message::Copy(i)),
            )
            .id(Id::from(format!("copy-{i}")));

            content = content.push(
                container(
                    column![
                        row![text(title).size(14), space().width(Length::Fill), copy_btn,]
                            .align_y(Alignment::Center),
                        container(text(what).font(Font::MONOSPACE).size(13).line_height(1.4))
                            .padding(12)
                            .width(Length::Fill)
                            .style(theme::code_block),
                    ]
                    .spacing(10),
                )
                .padding(16)
                .width(Length::Fill)
                .style(theme::card),
            );
        }

        scrollable(
            container(content)
                .padding(24)
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .height(Length::Fill)
        .width(Length::Fill)
        .style(theme::subtle_scrollable)
        .into()
    }
}

/// Why the device that was chosen is not the one that computes.
fn device_gone(why: &str) -> El<'_> {
    container(
        row![
            icon(Icon::Alert, 13.0, Tone::Danger),
            text(why).size(12).width(Length::Fill),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .padding([6, 10])
    .width(Length::Fill)
    .style(|t| theme::status_banner(t, BannerKind::Neutral))
    .into()
}
