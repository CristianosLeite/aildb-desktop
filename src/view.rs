//! The desktop interface: an AI-harness layout with a collapsible sidebar,
//! a centered conversational search canvas with a floating composer, and
//! clean icon-driven tool views for Index, Browser, Build and MCP.

use iced::widget::{
    Column, Id, button, checkbox, column, container, pick_list, progress_bar, row, scrollable,
    space, text, text_input, tooltip,
};
use iced::{Alignment, Element, Font, Length, Padding};

use crate::icons::{Icon, Tone, icon};
use crate::settings::Tab;
use crate::theme::{self, BannerKind};
use crate::work::{MEASURES, Row};
use crate::{App, Message, Status, Turn, TurnOutcome};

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
                    text(name).size(13).style(theme::secondary_text).width(150),
                    text(value)
                        .font(Font::MONOSPACE)
                        .size(13)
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

/// Full document preview pane used in both Search and Browser views.
fn document_preview<'a>(record: Option<&'a Row>, closable: bool, show_score: bool) -> El<'a> {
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
                text(r.name.as_str())
                    .size(15)
                    .wrapping(text::Wrapping::WordOrGlyph)
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if show_score {
                head = head.push(
                    container(
                        text(format!("{:.3}", r.score))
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

            let mut meta = row![].spacing(6);
            for (k, v) in r.fields.iter().take(6) {
                meta = meta.push(
                    container(
                        text(format!("{k}: {v}"))
                            .size(11)
                            .style(theme::secondary_text),
                    )
                    .padding([3, 8])
                    .style(theme::pill),
                );
            }

            let content_text: El = match &r.text {
                Some(t) => text(t.as_str())
                    .font(Font::MONOSPACE)
                    .size(13)
                    .line_height(1.45)
                    .into(),
                None => text("The index keeps no text for this record.")
                    .size(13)
                    .style(theme::muted_text)
                    .into(),
            };

            let mut col = column![head].spacing(10);
            if !r.fields.is_empty() {
                col = col.push(meta);
            }
            col = col.push(h_rule()).push(
                scrollable(container(content_text).padding([4, 2]))
                    .height(Length::Fill)
                    .width(Length::Fill)
                    .style(theme::subtle_scrollable),
            );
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
    pub fn view(&self) -> El<'_> {
        let mut root = row![].height(Length::Fill).width(Length::Fill);
        if self.sidebar_open {
            root = root.push(self.view_sidebar()).push(v_rule());
        }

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

        match &self.status {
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

        side = side
            .push(
                scrollable(target_list)
                    .height(Length::Fill)
                    .style(theme::subtle_scrollable),
            )
            .push(h_rule())
            .push(tools)
            .push(h_rule())
            .push(theme_toggle);

        container(side.padding(12))
            .width(260)
            .height(Length::Fill)
            .style(theme::sidebar)
            .into()
    }

    /// Main text interaction screen: centered welcome state when idle,
    /// conversational feed + collapsible preview panel once queries are sent.
    fn view_chat(&self) -> El<'_> {
        if self.turns.is_empty() {
            return self.view_chat_welcome();
        }

        let mut feed = column![].spacing(22).width(Length::Fill);
        for (turn_idx, turn) in self.turns.iter().enumerate() {
            feed = feed.push(self.view_turn(turn_idx, turn));
        }

        let feed_pane = scrollable(
            container(
                container(feed)
                    .max_width(760)
                    .width(Length::Fill)
                    .padding(Padding {
                        top: 22.0,
                        right: 20.0,
                        bottom: 20.0,
                        left: 20.0,
                    }),
            )
            .width(Length::Fill)
            .center_x(Length::Fill),
        )
        .height(Length::Fill)
        .width(Length::Fill)
        .style(theme::subtle_scrollable);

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

        let chat_col = column![feed_pane, bottom_composer]
            .height(Length::Fill)
            .width(Length::FillPortion(6));

        let selected = self.selected_row();
        if self.preview_open && selected.is_some() {
            row![
                chat_col,
                container(document_preview(selected, true, true))
                    .padding(Padding {
                        top: 14.0,
                        right: 16.0,
                        bottom: 16.0,
                        left: 0.0,
                    })
                    .width(Length::FillPortion(5))
                    .height(Length::Fill),
            ]
            .spacing(8)
            .height(Length::Fill)
            .width(Length::Fill)
            .into()
        } else {
            container(chat_col)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        }
    }

    fn view_chat_welcome(&self) -> El<'_> {
        let (headline, subtitle) = match self.target() {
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
            container(self.view_composer())
                .max_width(700)
                .width(Length::Fill)
                .padding(Padding {
                    top: 10.0,
                    right: 0.0,
                    bottom: 0.0,
                    left: 0.0,
                }),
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
        } else if self.target().is_some_and(|t| t.is_dir()) && self.indexing.model.is_empty() {
            hero = hero.push(
                button(
                    row![
                        icon(Icon::Layers, 14.0, Tone::Accent),
                        text("Not indexed yet — configure a model in Index").size(12),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center),
                )
                .padding([7, 13])
                .style(theme::chip_button(false))
                .on_press(Message::Tab(Tab::Index)),
            );
        }

        container(hero)
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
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
            .id(Id::new("composer-input"))
            .on_input(Message::Query)
            .on_submit(Message::Search)
            .padding([8, 6])
            .size(15)
            .style(theme::composer_input);

        let custom_opts = self.has_custom_options();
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
                    text(if custom_opts {
                        "Filters •"
                    } else {
                        "Options"
                    })
                    .size(12),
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
        let mut chips = row![].spacing(6);
        let mut has_chip = false;
        if !turn.filters.trim().is_empty() {
            has_chip = true;
            chips = chips.push(
                container(
                    text(format!("filter: {}", turn.filters.trim()))
                        .size(11)
                        .style(theme::secondary_text),
                )
                .padding([2, 8])
                .style(theme::pill),
            );
        }
        if !turn.limit.trim().is_empty() {
            has_chip = true;
            chips = chips.push(
                container(
                    text(format!("top {}", turn.limit.trim()))
                        .size(11)
                        .style(theme::secondary_text),
                )
                .padding([2, 8])
                .style(theme::pill),
            );
        }
        if !turn.recall.trim().is_empty() {
            has_chip = true;
            chips = chips.push(
                container(
                    text(format!("recall {}", turn.recall.trim()))
                        .size(11)
                        .style(theme::secondary_text),
                )
                .padding([2, 8])
                .style(theme::pill),
            );
        }
        if turn.stale {
            has_chip = true;
            chips = chips.push(
                container(text("no refresh").size(11).style(theme::secondary_text))
                    .padding([2, 8])
                    .style(theme::pill),
            );
        }
        if has_chip {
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
            TurnOutcome::Results(rows) => {
                let summary_label = match rows.len() {
                    0 => "No matching records found.".to_string(),
                    1 => "1 matching record".to_string(),
                    n => format!("{n} matching records"),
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

                for (row_idx, r) in rows.iter().enumerate() {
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
                        text(r.name.as_str())
                            .size(14)
                            .wrapping(text::Wrapping::WordOrGlyph)
                            .width(Length::Fill),
                        container(
                            text(format!("{:.3}", r.score))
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

                    if !r.fields.is_empty() {
                        let mut tags = row![].spacing(6);
                        for (k, v) in r.fields.iter().take(4) {
                            tags = tags
                                .push(text(format!("{k}={v}")).size(11).style(theme::muted_text));
                        }
                        card_col = card_col.push(tags);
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

                    block = block.push(
                        button(card_col)
                            .padding([11, 14])
                            .width(Length::Fill)
                            .style(theme::result_card_button(selected))
                            .on_press(Message::SelectResult(turn_idx, row_idx)),
                    );
                }
                block.into()
            }
        };

        column![user_row, response]
            .spacing(12)
            .width(Length::Fill)
            .into()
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

        let model_card = container(
            column![
                text("Embedding Model").size(15),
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
            ]
            .spacing(12),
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
                            text(format!(
                                "{} / {} files  ·  {} chunks",
                                p.files_done, p.files, p.embedded
                            ))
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

        if !self.summary.is_empty() {
            content = content.push(stats_grid(&self.summary));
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
                container(document_preview(selected, false, false))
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
