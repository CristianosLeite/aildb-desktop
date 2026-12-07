//! What the window shows: the targets at the left, the views of a
//! target at the right, the status at the foot.

use iced::widget::{
    Column, button, checkbox, column, container, pick_list, progress_bar, row, scrollable, space,
    text, text_input,
};
use iced::{Element, Font, Length};

use crate::settings::Tab;
use crate::work::{MEASURES, Row};
use crate::{App, Message, Status};

type El<'a> = Element<'a, Message>;

/// An input with its label above it.
fn field<'a>(
    label: &'a str,
    hint: &'a str,
    value: &'a str,
    on: impl Fn(String) -> Message + 'a,
) -> Column<'a, Message> {
    column![
        text(label).size(13).style(text::secondary),
        text_input(hint, value).on_input(on).padding(8),
    ]
    .spacing(4)
}

fn check<'a>(label: &'a str, on: bool, f: impl Fn(bool) -> Message + 'a) -> El<'a> {
    checkbox(on).label(label).on_toggle(f).into()
}

/// A name and a value a line.
fn pairs<'a>(items: &'a [(String, String)]) -> El<'a> {
    let mut all = column![].spacing(4);
    for (name, value) in items {
        all = all.push(
            row![
                text(name).width(180).style(text::secondary),
                text(value).font(Font::MONOSPACE),
            ]
            .spacing(12),
        );
    }
    all.into()
}

/// The records of a list, the one in use marked.
fn list<'a>(
    rows: &'a [Row],
    selected: Option<usize>,
    scores: bool,
    on: fn(usize) -> Message,
) -> El<'a> {
    let mut all = column![].spacing(2);
    for (i, r) in rows.iter().enumerate() {
        let label = match scores {
            true => format!("{:>3}  {:<10}  {}", r.rank, r.score, r.name),
            false => format!("{:>3}  {}", r.rank, r.name),
        };
        let style = if selected == Some(i) {
            button::primary
        } else {
            button::text
        };
        all = all.push(
            button(
                text(label)
                    .font(Font::MONOSPACE)
                    .size(14)
                    .wrapping(text::Wrapping::None),
            )
            .on_press(on(i))
            .style(style)
            .width(Length::Fill),
        );
    }
    scrollable(all).height(Length::Fill).into()
}

/// A record whole: its name, its fields and its text.
fn preview<'a>(r: Option<&'a Row>) -> El<'a> {
    let inside: El = match r {
        None => text("No record is selected.").style(text::secondary).into(),
        Some(r) => {
            let fields: Vec<String> = r.fields.iter().map(|(k, v)| format!("{k}={v}")).collect();
            let body = match &r.text {
                Some(t) => text(t.as_str()).font(Font::MONOSPACE).size(14),
                None => text("The index keeps no text of this record.").style(text::secondary),
            };
            column![
                text(r.name.as_str()).size(18),
                text(fields.join("   ")).size(13).style(text::secondary),
                body,
            ]
            .spacing(10)
            .into()
        }
    };
    container(scrollable(inside).height(Length::Fill))
        .padding(12)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(container::rounded_box)
        .into()
}

impl App {
    pub fn view(&self) -> El<'_> {
        let mut tabs = row![].spacing(6);
        for tab in Tab::ALL {
            let style = if self.settings.tab == tab {
                button::primary
            } else {
                button::secondary
            };
            tabs = tabs.push(
                button(text(tab.name()))
                    .on_press(Message::Tab(tab))
                    .style(style),
            );
        }
        let content: El = match (self.settings.tab, self.target()) {
            (Tab::Build, _) => self.view_build(),
            (_, None) => text("Open a directory or the file of an index at the left.")
                .style(text::secondary)
                .into(),
            (Tab::Search, Some(_)) => self.view_search(),
            (Tab::Index, Some(_)) => self.view_index(),
            (Tab::Browser, Some(_)) => self.view_browser(),
            (Tab::Mcp, Some(_)) => self.view_mcp(),
        };
        let status = match &self.status {
            Status::Idle => text(""),
            Status::Working(what) => text(format!("{what}…")),
            Status::Done(what) => text(what.as_str()).style(text::success),
            Status::Failed(what) => text(what.as_str()).style(text::danger),
        };
        let right = column![
            tabs,
            container(content).height(Length::Fill).width(Length::Fill),
            status.size(14),
        ]
        .spacing(12)
        .padding(14)
        .width(Length::Fill);
        row![self.view_targets(), right].into()
    }

    fn view_targets(&self) -> El<'_> {
        let mut targets = column![].spacing(4);
        for t in &self.settings.targets {
            let name = t
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| t.path.display().to_string());
            let kind = if t.is_directory() { "DIR" } else { "IDX" };
            let style = if self.target() == Some(t.path.as_path()) {
                button::primary
            } else {
                button::text
            };
            targets = targets.push(
                row![
                    button(text(format!("{kind}  {name}")).size(14))
                        .on_press(Message::Open(t.path.clone()))
                        .style(style)
                        .width(Length::Fill),
                    button(text(if t.pinned { "Unpin" } else { "Pin" }).size(12))
                        .on_press(Message::Pin(t.path.clone()))
                        .style(button::secondary),
                    button(text("Del").size(12))
                        .on_press(Message::Remove(t.path.clone()))
                        .style(button::danger),
                ]
                .spacing(4),
            );
        }
        let side = column![
            text("aildb").size(22),
            text_input("A directory or a file", &self.entry)
                .on_input(Message::Entry)
                .on_submit(Message::AddEntry)
                .padding(8),
            row![
                button(text("+ Dir").size(13)).on_press(Message::PickDirectory),
                button(text("+ File").size(13)).on_press(Message::PickFile),
                button(text("Open").size(13))
                    .on_press(Message::AddEntry)
                    .style(button::secondary),
            ]
            .spacing(6),
            scrollable(targets).height(Length::Fill),
            check("Light theme", self.settings.light, Message::Light),
        ]
        .spacing(10)
        .padding(14)
        .width(300);
        container(side)
            .height(Length::Fill)
            .style(container::rounded_box)
            .into()
    }

    fn view_search(&self) -> El<'_> {
        let directory = self.target().is_some_and(|t| t.is_dir());
        let (label, hint) = match directory {
            true => ("Query", "What to find, in words"),
            false => ("Query vector", "Numbers with commas between them"),
        };
        let mut options = row![
            field("Results", "10", &self.asked.limit, Message::Limit).width(90),
            field(
                "Filters",
                "language=rust path^=src/",
                &self.asked.filters,
                Message::Filters
            )
            .width(Length::Fill),
            field("Recall", "exact", &self.asked.recall, Message::Recall).width(90),
        ]
        .spacing(10)
        .align_y(iced::Alignment::End);
        if directory {
            options = options.push(check(
                "As it is, no refresh",
                self.asked.stale,
                Message::Stale,
            ));
        }
        let query = row![
            column![
                text(label).size(13).style(text::secondary),
                text_input(hint, &self.asked.query)
                    .on_input(Message::Query)
                    .on_submit(Message::Search)
                    .padding(8),
            ]
            .spacing(4)
            .width(Length::Fill),
            button(text("Search")).on_press_maybe((!self.busy()).then_some(Message::Search)),
        ]
        .spacing(10)
        .align_y(iced::Alignment::End);
        let selected = self.selected.and_then(|i| self.results.get(i));
        column![
            query,
            options,
            row![
                container(list(&self.results, self.selected, true, Message::Select))
                    .width(Length::FillPortion(2)),
                container(preview(selected)).width(Length::FillPortion(3)),
            ]
            .spacing(12)
            .height(Length::Fill),
        ]
        .spacing(12)
        .into()
    }

    fn view_index(&self) -> El<'_> {
        if !self.target().is_some_and(|t| t.is_dir()) {
            return text("An index is made of a directory; the target in use is a file.")
                .style(text::secondary)
                .into();
        }
        let i = &self.indexing;
        let mut all = column![
            row![
                field(
                    "Model (a file of GGUF)",
                    "/path/to/model.gguf",
                    &i.model,
                    Message::Model
                )
                .width(Length::Fill),
                button(text("Choose…")).on_press(Message::PickModel),
            ]
            .spacing(10)
            .align_y(iced::Alignment::End),
            row![
                field(
                    "Prefix of a document",
                    "search_document: ",
                    &i.document_prefix,
                    Message::DocumentPrefix
                )
                .width(Length::Fill),
                field(
                    "Prefix of a query",
                    "search_query: ",
                    &i.query_prefix,
                    Message::QueryPrefix
                )
                .width(Length::Fill),
            ]
            .spacing(10),
            row![
                field("Lines of a chunk", "40", &i.lines, Message::Lines).width(140),
                field("Bytes of a chunk", "1500", &i.bytes, Message::Bytes).width(140),
                check("Keep the text", i.store, Message::Store),
                check("Groups", i.groups, Message::Groups),
                check("Integers of 8 bits", i.integers, Message::Integers),
            ]
            .spacing(14)
            .align_y(iced::Alignment::End),
            row![
                button(text("Index the directory"))
                    .on_press_maybe((!self.busy()).then_some(Message::RunIndex)),
                button(text("Stop"))
                    .style(button::secondary)
                    .on_press_maybe(self.stop.as_ref().map(|_| Message::StopIndex)),
            ]
            .spacing(8),
        ]
        .spacing(12);
        if let Some(p) = self.progress {
            all = all.push(
                column![
                    progress_bar(0.0..=p.files.max(1) as f32, p.files_done as f32),
                    text(format!(
                        "{} of {} files, {} chunks embedded",
                        p.files_done, p.files, p.embedded
                    ))
                    .size(13),
                ]
                .spacing(4),
            );
        }
        all.push(pairs(&self.summary)).into()
    }

    fn view_browser(&self) -> El<'_> {
        let b = &self.browsed;
        let selected = self.record.and_then(|i| b.records.get(i));
        column![
            row![
                button(text("Check the file"))
                    .on_press_maybe((!self.busy()).then_some(Message::Browse)),
                space().width(Length::Fill),
                text(match b.records.len() {
                    0 => String::new(),
                    n => format!("records {} to {} of {}", b.first + 1, b.first + n, b.total),
                })
                .size(13),
                button(text("Previous"))
                    .style(button::secondary)
                    .on_press_maybe(
                        (!self.busy() && b.first > 0).then_some(Message::BrowsePage(false))
                    ),
                button(text("Next"))
                    .style(button::secondary)
                    .on_press_maybe(
                        (!self.busy() && b.first + b.records.len() < b.total)
                            .then_some(Message::BrowsePage(true))
                    ),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center),
            pairs(&self.browsed.report),
            row![
                container(list(
                    &self.browsed.records,
                    self.record,
                    false,
                    Message::SelectRecord
                ))
                .width(Length::FillPortion(2)),
                container(preview(selected)).width(Length::FillPortion(3)),
            ]
            .spacing(12)
            .height(Length::Fill),
        ]
        .spacing(12)
        .into()
    }

    fn view_build(&self) -> El<'_> {
        let b = &self.building;
        column![
            field(
                "Records (a file of JSON Lines)",
                "/path/to/records.jsonl",
                &b.records,
                Message::BuildRecords
            ),
            field(
                "Vectors (a file of binary32, if the records have none)",
                "",
                &b.vectors,
                Message::BuildVectors
            ),
            field(
                "The file to write",
                "/path/to/index.aildb",
                &b.out,
                Message::BuildOut
            ),
            row![
                field(
                    "Dimension",
                    "from the records",
                    &b.dimension,
                    Message::BuildDimension
                )
                .width(180),
                column![
                    text("Measure").size(13).style(text::secondary),
                    pick_list(MEASURES, Some(b.measure), Message::BuildMeasure),
                ]
                .spacing(4),
                check("Integers of 8 bits", b.integers, Message::BuildIntegers),
                check("Groups", b.groups, Message::BuildGroups),
            ]
            .spacing(14)
            .align_y(iced::Alignment::End),
            button(text("Build")).on_press_maybe((!self.busy()).then_some(Message::RunBuild)),
        ]
        .spacing(12)
        .into()
    }

    fn view_mcp(&self) -> El<'_> {
        let mut all = column![
            text("The MCP server of this target is the command aildb mcp. Add it to a client:")
                .style(text::secondary)
        ]
        .spacing(14);
        for (i, (title, what)) in self.exports().into_iter().enumerate() {
            let copied = if self.copied == Some(i) {
                "Copied"
            } else {
                "Copy"
            };
            all = all.push(
                column![
                    row![
                        text(title).size(16),
                        space().width(Length::Fill),
                        button(text(copied).size(13))
                            .on_press(Message::Copy(i))
                            .style(button::secondary),
                    ],
                    container(text(what).font(Font::MONOSPACE).size(14))
                        .padding(10)
                        .width(Length::Fill)
                        .style(container::rounded_box),
                ]
                .spacing(6),
            );
        }
        scrollable(all).into()
    }
}
