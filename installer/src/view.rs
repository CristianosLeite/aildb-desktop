//! The window of the installer drawn, with the palette, the styles
//! and the icons of aildb-desktop: a bar that names the steps, the
//! step that is shown as a card, and the buttons that go back and on.

use aildb_desktop::icons::{Icon, Tone, icon};
use aildb_desktop::theme::{self, BannerKind};
use iced::widget::{
    Column, Id, button, checkbox, column, container, progress_bar, row, scrollable, space, text,
    text_input,
};
use iced::{Alignment, Element, Font, Length, Padding};

use crate::install::PROCESSOR;
use crate::licences::{self, Licence};
use crate::wizard::{Chosen, Message, Other, Step, Wizard};

type El<'a> = Element<'a, Message>;

fn h_rule<'a>() -> El<'a> {
    container(space().height(1))
        .width(Length::Fill)
        .style(theme::hairline)
        .into()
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

/// A button with an icon before its words; one without a message is
/// shown as not to be pressed.
fn action<'a>(kind: Icon, label: &'a str, accent: bool, message: Option<Message>) -> El<'a> {
    let tone = match (accent, message.is_some()) {
        (_, false) => Tone::Muted,
        (true, true) => Tone::OnAccent,
        (false, true) => Tone::Secondary,
    };
    let b = button(
        row![icon(kind, 14.0, tone), text(label).size(13)]
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .padding([10, 16])
    .on_press_maybe(message);
    if accent {
        b.style(theme::accent_button).into()
    } else {
        b.style(theme::secondary_button).into()
    }
}

fn heading<'a>(kind: Icon, title: &'a str, under: impl Into<String>) -> El<'a> {
    row![
        container(icon(kind, 20.0, Tone::Accent))
            .padding(9)
            .style(theme::accent_pill),
        column![
            text(title).size(20),
            text(under.into()).size(13).style(theme::secondary_text),
        ]
        .spacing(2)
        .width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .into()
}

fn banner<'a>(kind: BannerKind, what: Icon, tone: Tone, line: String) -> El<'a> {
    container(
        row![icon(what, 15.0, tone), text(line).size(13)]
            .spacing(9)
            .align_y(Alignment::Center),
    )
    .padding([10, 12])
    .width(Length::Fill)
    .style(move |t: &iced::Theme| theme::status_banner(t, kind))
    .into()
}

fn card<'a>(content: impl Into<El<'a>>) -> El<'a> {
    container(content)
        .padding(18)
        .width(Length::Fill)
        .style(theme::card)
        .into()
}

/// A step that is longer than the window, with room for the bar it
/// is moved by.
fn scrolled<'a>(content: Column<'a, Message>) -> El<'a> {
    scrollable(container(content).padding(Padding::ZERO.right(18)))
        .height(Length::Fill)
        .style(theme::subtle_scrollable)
        .into()
}

/// A number of bytes as a person reads it.
fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// The text of a licence in a box that scrolls, so that it can be
/// read whole.
fn licence_text<'a>(licence: &Licence, height: impl Into<Length>) -> El<'a> {
    let mut all = column![].spacing(14);
    if licence.texts.is_empty() {
        all = all.push(
            text(format!(
                "The sources of {} carry no licence file. Its manifest says that it is \
                 distributed under {}, and it is from {}.",
                licence.of, licence.licence, licence.source
            ))
            .size(13),
        );
    }
    for (name, body) in &licence.texts {
        all = all.push(
            column![
                text(*name).size(11).style(theme::muted_text),
                text(*body).size(12).font(Font::MONOSPACE),
            ]
            .spacing(6),
        );
    }
    container(
        scrollable(container(all).padding(14).width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::subtle_scrollable),
    )
    .height(height)
    .width(Length::Fill)
    .style(theme::code_block)
    .into()
}

impl Wizard {
    /// What the step of the options says of the model that is
    /// fetched: which it is and why, its size, its source and its
    /// licence, and the model that is fetched in its place where the
    /// variant turns out not to compute on a card. That one is named
    /// wherever it can be chosen, which is with every variant for a
    /// card, and the executable is said to be another only where the
    /// installer has the one of the processor.
    pub fn model_note(&self) -> String {
        let offered = self.fetched_model().unwrap_or(self.offered_model());
        let licence = licences::of_model(offered);
        if let Some((_, projector)) = &offered.projector {
            return format!(
                "It is the model that embeds pictures and the scenes of videos as well as texts, in two \
                 files: the model, {}, and its projector, {}, from {}. Its authors, Alibaba \
                 Cloud, publish no file of GGUF: these are a conversion that gorse-io publishes. \
                 It is distributed under the Apache License 2.0, whose text is the one of aildb \
                 in the step of the licences. What is said in a recording or a video is not \
                 indexed with it: that takes the model of the line of speech.",
                megabytes(offered.remote.bytes),
                megabytes(projector.bytes),
                licence.source
            );
        }
        let why = if offered.card {
            "It is the model for the variant that computes on a graphics card."
        } else {
            "It is the model for the variant that computes on the processor."
        };
        let other = &self.setup.model;
        let in_its_place = if offered.card {
            let executable = if self.payload(PROCESSOR).is_some() {
                "the one of the processor is installed, and "
            } else {
                ""
            };
            format!(
                " If that variant does not compute on a card here, {executable}{} is \
                 fetched in the place of this model: {}, from {}, under the same licence.",
                other.name,
                megabytes(other.remote.bytes),
                licences::of_model(other).source
            )
        } else {
            String::new()
        };
        format!(
            "{why} {}, from {}. It is distributed under the Apache License 2.0, \
             whose text is the one of aildb in the step of the licences.{in_its_place}",
            megabytes(offered.remote.bytes),
            licence.source
        )
    }

    /// What the step of the options says of the model of speech that
    /// is fetched: which it is and why, its size, what it asks of a
    /// machine, its source and its licence, and the model that is
    /// fetched in its place where the variant turns out not to
    /// compute on a card.
    pub fn speech_note(&self) -> String {
        let offered = self.offered_speech();
        let source = licences::speech_model().source;
        let (why, in_its_place) = if offered.card {
            let other = &self.setup.speech_model;
            (
                "It is the model of speech for the variant that computes on a graphics card, \
                 which is to have the memory for it beside the model of the index: on a \
                 processor it is slow.",
                format!(
                    " If that variant does not compute on a card here, {} is fetched in its \
                     place: {}, from the same source, under the same licence.",
                    other.name,
                    megabytes(other.remote.bytes)
                ),
            )
        } else {
            (
                "It is the model of speech for the variant that computes on the processor, \
                 which takes about as long to hear a recording as the recording plays, or \
                 longer on an old machine.",
                String::new(),
            )
        };
        format!(
            "{why} It hears every language of Whisper and says which it heard. {}, from {}: \
             a model of OpenAI as the file of ggml that the project whisper.cpp publishes. It \
             is distributed under the MIT License, whose text is in the step of the licences \
             with the one of the model.{in_its_place} A model of speech that is on this disk \
             is named in the Index view of the window, and nothing is fetched for it.",
            megabytes(offered.remote.bytes),
            source
        )
    }

    /// What the step of the options says is fetched for what is
    /// said, before it is: the model of speech of the variant, with
    /// about how much it is, while the answer is missing and when it
    /// is yes; nothing when it is no, or when no model is fetched.
    pub fn speech_line(&self) -> Option<String> {
        let offered = self.offered_speech();
        let still = offered.still(&self.there(offered));
        match (self.speech(), still) {
            (Some(false), _) => None,
            (None, Some(size)) => Some(format!("With speech: {}, {size}.", offered.name)),
            (None, None) => Some(format!("With speech: {}, installed already.", offered.name)),
            (Some(true), Some(size)) => Some(format!("Download: {}, {size}.", offered.name)),
            (Some(true), None) => Some(format!(
                "{} is installed already: nothing is fetched. Its file is checked when the \
                 installation runs.",
                offered.name
            )),
        }
    }

    /// What the step of the options says is fetched, before it is,
    /// with about how much it is: the model that the answers choose,
    /// or, while an answer is missing, the model of either answer, so
    /// that a person answers knowing both. Where the installation in
    /// the directory of the files has files of the model already, it
    /// says what is still fetched, which is nothing where it has
    /// every one. Nothing where a file or no model was taken in the
    /// place of an answer.
    pub fn download_line(&self) -> Option<String> {
        if self.other.is_some() {
            return None;
        }
        let texts = self.offered_model();
        let pictures = &self.setup.picture_model;
        // what is still fetched of a model, or nothing
        let still = |offered: &crate::model::Offered| offered.still(&self.there(offered));
        // what is said of the chosen model
        let chosen = |offered: &crate::model::Offered, more: &str| match still(offered) {
            Some(size) => format!("Download: {}, {size}.{more}", offered.name),
            None => format!(
                "{} is installed already: nothing is fetched. Its files are checked when \
                 the installation runs.",
                offered.name
            ),
        };
        // and of one of the two while none is chosen
        let either = |offered: &crate::model::Offered| match still(offered) {
            Some(size) => format!("{}, {size}", offered.name),
            None => format!("{}, installed already", offered.name),
        };
        Some(match self.chosen() {
            Some(Chosen::Pictures) => chosen(
                pictures,
                " It embeds texts too, and is larger and slower than the model of texts.",
            ),
            Some(_) => chosen(texts, ""),
            None => format!(
                "Without pictures and videos: {}. With them: {}.",
                either(texts),
                either(pictures)
            ),
        })
    }

    pub fn view(&self) -> El<'_> {
        let body: El = match self.step {
            Step::Welcome => self.view_welcome(),
            Step::Licences => self.view_licences(),
            Step::Card => self.view_card(),
            Step::Models => self.view_models(),
            Step::Options => self.view_options(),
            Step::Installing => self.view_installing(),
            Step::Done => self.view_done(),
            Step::Failed => self.view_failed(),
            Step::Remove | Step::Removing | Step::Removed => self.view_remove(),
        };
        let page = column![
            self.view_top(),
            h_rule(),
            container(
                container(body)
                    .max_width(780)
                    .width(Length::Fill)
                    .height(Length::Fill)
            )
            .padding(24)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill),
            h_rule(),
            self.view_bottom(),
        ];
        container(page)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::canvas_bg)
            .into()
    }

    /// The name of the program, the steps with the one that is shown
    /// marked, and the switch of the theme.
    fn view_top(&self) -> El<'_> {
        let mut steps = row![].spacing(6).align_y(Alignment::Center);
        let at = Step::NAMED
            .iter()
            .position(|(step, _)| *step == self.step)
            .or(matches!(self.step, Step::Done | Step::Failed).then_some(4));
        if let Some(at) = at {
            for (i, (_, name)) in Step::NAMED.iter().enumerate() {
                let label = text(format!("{}  {name}", i + 1)).size(12);
                steps = steps.push(if i == at {
                    container(label).padding([4, 10]).style(theme::accent_pill)
                } else if i < at {
                    container(label.style(theme::secondary_text))
                        .padding([4, 10])
                        .style(theme::pill)
                } else {
                    container(label.style(theme::muted_text)).padding([4, 10])
                });
            }
        }
        let theme_icon = if self.light { Icon::Moon } else { Icon::Sun };
        container(
            row![
                icon(Icon::Brand, 20.0, Tone::Accent),
                text("aildb").size(16),
                text("installer").size(13).style(theme::muted_text),
                space().width(Length::Fill),
                steps,
                space().width(Length::Fill),
                container(
                    button(icon(theme_icon, 16.0, Tone::Secondary))
                        .padding(7)
                        .style(theme::ghost_button(false))
                        .on_press(Message::Theme)
                )
                .id(Id::new("theme")),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding([12, 20])
        .width(Length::Fill)
        .style(theme::sidebar)
        .into()
    }

    /// The buttons that go back and on, as the step has them.
    fn view_bottom(&self) -> El<'_> {
        let next = self.can_next().then_some(Message::Next);
        let mut buttons = row![].spacing(10).align_y(Alignment::Center);
        match self.step {
            Step::Welcome => {
                buttons = buttons.push(space().width(Length::Fill));
                buttons = buttons.push(action(Icon::ChevronRight, "Begin", true, next));
            }
            Step::Licences | Step::Card => {
                buttons = buttons.push(action(
                    Icon::ChevronLeft,
                    "Back",
                    false,
                    Some(Message::Back),
                ));
                buttons = buttons.push(space().width(Length::Fill));
                buttons = buttons.push(action(Icon::ChevronRight, "Next", true, next));
            }
            Step::Models => {
                buttons = buttons.push(action(
                    Icon::ChevronLeft,
                    "Back",
                    false,
                    Some(Message::Back),
                ));
                buttons = buttons.push(space().width(Length::Fill));
                // why the button gives nothing, where it does not
                if let Some(waits) = self.waits_models() {
                    buttons = buttons.push(text(waits).size(12).style(theme::accent_text));
                }
                buttons = buttons.push(action(Icon::ChevronRight, "Next", true, next));
            }
            Step::Options => {
                buttons = buttons.push(action(
                    Icon::ChevronLeft,
                    "Back",
                    false,
                    Some(Message::Back),
                ));
                buttons = buttons.push(space().width(Length::Fill));
                // why the button gives nothing, where it does not
                if let Some(waits) = self.waits() {
                    buttons = buttons.push(text(waits).size(12).style(theme::accent_text));
                }
                buttons = buttons.push(action(Icon::Play, "Install", true, next));
            }
            Step::Installing => {
                buttons = buttons.push(space().width(Length::Fill));
                let stops = self.fetched.is_some();
                let label = if crate::install::FETCHING.contains(&self.part)
                    || self.part == crate::install::CHECKING
                {
                    "Skip the model"
                } else if crate::install::FETCHING_SPEECH.contains(&self.part) {
                    "Skip the model of speech"
                } else {
                    "Stop the fetch"
                };
                buttons = buttons.push(action(
                    Icon::Stop,
                    label,
                    false,
                    stops.then_some(Message::Stop),
                ));
            }
            Step::Done => {
                buttons = buttons.push(action(Icon::Close, "Close", false, Some(Message::Close)));
                buttons = buttons.push(space().width(Length::Fill));
                buttons = buttons.push(action(Icon::Play, "Open aildb", true, Some(Message::Open)));
            }
            Step::Failed => {
                buttons = buttons.push(action(
                    Icon::ChevronLeft,
                    "Back",
                    false,
                    Some(Message::Back),
                ));
                buttons = buttons.push(space().width(Length::Fill));
                buttons = buttons.push(action(Icon::Close, "Close", false, Some(Message::Close)));
            }
            Step::Remove => {
                buttons = buttons.push(action(
                    Icon::ChevronLeft,
                    "Back",
                    false,
                    Some(Message::Back),
                ));
                buttons = buttons.push(space().width(Length::Fill));
                let there = self.installed().is_some();
                buttons = buttons.push(action(
                    Icon::Close,
                    "Uninstall",
                    true,
                    there.then_some(Message::Remove),
                ));
            }
            Step::Removing => buttons = buttons.push(space().width(Length::Fill)),
            Step::Removed => {
                buttons = buttons.push(space().width(Length::Fill));
                buttons = buttons.push(action(Icon::Close, "Close", true, Some(Message::Close)));
            }
        }
        container(buttons)
            .padding([12, 24])
            .width(Length::Fill)
            .into()
    }

    fn view_welcome(&self) -> El<'_> {
        let mut content = column![
            icon(Icon::Brand, 44.0, Tone::Accent),
            text("Install aildb").size(26),
            text(
                "A local vector database in one file: index a directory and search it in \
                 words, with no server and nothing else to install."
            )
            .size(14)
            .width(Length::Fill)
            .center()
            .style(theme::secondary_text),
        ]
        .spacing(12)
        .align_x(Alignment::Center);

        let line = |kind: Icon, what: &'static str| -> El<'_> {
            row![icon(kind, 16.0, Tone::Accent), text(what).size(13)]
                .spacing(10)
                .align_y(Alignment::Center)
                .into()
        };
        content = content.push(card(
            column![
                text("This installer").size(15),
                line(Icon::Search, "puts the window aildb-desktop and the command aildb on this machine,"),
                line(Icon::Layers, "in the variant that fits its graphics card,"),
                line(Icon::Database, "fetches an embedding model, so that the first index needs nothing more,"),
                line(Icon::Plug, "and keeps a list of all it writes, by which it is taken away again."),
                text(format!(
                    "Version {}. It writes into your own directories and asks for no administrator.",
                    crate::VERSION
                ))
                .size(12)
                .style(theme::muted_text),
            ]
            .spacing(10),
        ));
        if let Some(manifest) = self.installed() {
            content = content.push(
                row![
                    container(banner(
                        BannerKind::Neutral,
                        Icon::Alert,
                        Tone::Secondary,
                        format!(
                            "aildb {} ({}) is installed in {}. Installing puts this version in its place.",
                            manifest.version, manifest.variant, self.dir
                        ),
                    ))
                    .width(Length::Fill),
                    action(Icon::Close, "Uninstall it", false, Some(Message::Remove)),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
        container(content.spacing(16).max_width(620))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill)
            .into()
    }

    fn view_licences(&self) -> El<'_> {
        let mut list = column![].spacing(2);
        for (at, licence) in self.licences.iter().enumerate() {
            list = list.push(
                button(
                    column![
                        text(licence.of.as_str()).size(13),
                        text(licence.licence.as_str())
                            .size(11)
                            .style(theme::muted_text),
                    ]
                    .spacing(1),
                )
                .width(Length::Fill)
                .padding([6, 10])
                .style(theme::nav_item(at == self.shown))
                .on_press(Message::Shown(at)),
            );
        }
        let shown = &self.licences[self.shown.min(self.licences.len() - 1)];
        column![
            heading(
                Icon::List,
                "Licences",
                format!(
                    "What is installed is distributed under these: aildb, llama.cpp, and the {} \
                     crates that are compiled into the executables.",
                    licences::third_party().len()
                )
            ),
            row![
                container(
                    scrollable(container(list).padding(6).width(Length::Fill))
                        .height(Length::Fill)
                        .style(theme::subtle_scrollable)
                )
                .width(270)
                .height(Length::Fill)
                .style(theme::card),
                column![
                    row![
                        text(shown.of.as_str()).size(14),
                        space().width(Length::Fill),
                        text(shown.source.as_str())
                            .size(11)
                            .style(theme::muted_text),
                    ]
                    .align_y(Alignment::Center),
                    licence_text(shown, Length::Fill),
                ]
                .spacing(8)
                .width(Length::Fill)
                .height(Length::Fill),
            ]
            .spacing(12)
            .height(Length::Fill),
            container(check(
                "I have read and agree to these licences",
                self.agreed.licences,
                Message::Agree
            ))
            .id(Id::new("agree")),
        ]
        .spacing(14)
        .height(Length::Fill)
        .into()
    }

    fn view_card(&self) -> El<'_> {
        let mut content = column![heading(
            Icon::Layers,
            "Graphics card",
            "aildb computes embeddings on a card only in a variant that was built for it."
        )]
        .spacing(14);
        match &self.found {
            None => {
                content = content.push(banner(
                    BannerKind::Neutral,
                    Icon::Refresh,
                    Tone::Secondary,
                    "Looking at this machine".to_string(),
                ));
            }
            Some(Err(why)) => {
                content = content.push(banner(
                    BannerKind::Danger,
                    Icon::Alert,
                    Tone::Danger,
                    why.clone(),
                ));
            }
            Some(Ok(_)) => {
                for choice in self.choices() {
                    let chosen = choice.variant == self.variant;
                    let title = match choice.variant.as_str() {
                        "cuda" => "CUDA, a card of NVIDIA",
                        "vulkan" => "Vulkan, a card of any maker",
                        "metal" => "Metal",
                        _ => "The processor alone",
                    };
                    let mut tags = row![].spacing(6);
                    if choice.recommended {
                        tags = tags.push(
                            container(text("Fits this machine").size(11))
                                .padding([3, 8])
                                .style(theme::accent_pill),
                        );
                    }
                    if !choice.works {
                        tags = tags.push(
                            container(
                                text("Not on this machine")
                                    .size(11)
                                    .style(theme::muted_text),
                            )
                            .padding([3, 8])
                            .style(theme::pill),
                        );
                    }
                    let mark = if chosen { Icon::Check } else { Icon::Layers };
                    let tone = if chosen { Tone::Accent } else { Tone::Muted };
                    content = content.push(
                        container(
                            button(
                                row![
                                    icon(mark, 18.0, tone),
                                    column![
                                        row![text(title).size(14), tags]
                                            .spacing(10)
                                            .align_y(Alignment::Center),
                                        text(choice.said.clone())
                                            .size(12)
                                            .style(theme::secondary_text),
                                    ]
                                    .spacing(3)
                                    .width(Length::Fill),
                                ]
                                .spacing(12)
                                .align_y(Alignment::Center),
                            )
                            .width(Length::Fill)
                            .padding([9, 14])
                            .style(theme::result_card_button(chosen))
                            .on_press_maybe(
                                choice
                                    .works
                                    .then(|| Message::Variant(choice.variant.clone())),
                            ),
                        )
                        .id(Id::from(format!("variant-{}", choice.variant))),
                    );
                }
                if self.variant == "cuda" {
                    let licence = licences::cuda();
                    let mut about = column![
                        text("The libraries of NVIDIA CUDA").size(14),
                        licence_text(&licence, 104.0),
                    ]
                    .spacing(8);
                    if self.cuda_file.is_none() {
                        let size = self.setup.cuda.as_ref().map(|c| c.bytes).unwrap_or(0);
                        about = about.push(
                            row![
                                text(format!(
                                    "This variant is fetched when the installation begins{}.",
                                    if size > 0 {
                                        format!(", {}", megabytes(size))
                                    } else {
                                        String::new()
                                    }
                                ))
                                .size(12)
                                .style(theme::secondary_text)
                                .width(Length::Fill),
                                action(Icon::Folder, "Use a file", false, Some(Message::PickCuda)),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                        );
                    }
                    about = about.push(
                        container(check(
                            "I have read and agree to the licence of NVIDIA for these libraries",
                            self.agreed.cuda,
                            Message::AgreeCuda,
                        ))
                        .id(Id::new("agree-cuda")),
                    );
                    content = content.push(card(about));
                }
            }
        }
        scrolled(content)
    }

    fn view_options(&self) -> El<'_> {
        let files = card(
            column![
                text("Where").size(15),
                row![
                    field("Directory of the files", "", &self.dir, Message::Dir)
                        .width(Length::Fill),
                    action(Icon::Folder, "Browse", false, Some(Message::PickDir)),
                ]
                .spacing(10)
                .align_y(Alignment::End),
                row![
                    check(
                        "The commands aildb and aildb-desktop found by their names",
                        self.wanted.path,
                        Message::Path
                    ),
                    check(
                        "A shortcut among the applications",
                        self.wanted.shortcut,
                        Message::Shortcut
                    ),
                ]
                .spacing(20),
            ]
            .spacing(12),
        );
        let mut content = column![
            heading(
                Icon::Sliders,
                "Options",
                format!("The variant {} is installed.", self.variant)
            ),
            files,
        ]
        .spacing(14);

        let in_the_way = self.in_the_way();
        if !in_the_way.is_empty() {
            let names: Vec<String> = in_the_way.iter().map(|p| p.display().to_string()).collect();
            content = content.push(card(
                column![
                    row![
                        icon(Icon::Alert, 16.0, Tone::Accent),
                        text(format!(
                            "{} {} another program of that name. Left as it is, the new command \
                             is not found by its name.",
                            names.join(" and "),
                            if names.len() == 1 { "is" } else { "are" }
                        ))
                        .size(13)
                        .width(Length::Fill),
                    ]
                    .spacing(10),
                    container(check(
                        "Give it the name <name>.before-aildb-installer, which the removal undoes",
                        self.wanted.replace,
                        Message::Replace,
                    ))
                    .id(Id::new("replace")),
                ]
                .spacing(10),
            ));
        }

        self.view_options_rest(content)
    }

    /// The step of the models: what will be indexed, the models that
    /// are fetched for it, their agreements and their notes. It is a
    /// step of its own so that it and the step of the options are
    /// each in the window whole, with nothing to scroll.
    fn view_models(&self) -> El<'_> {
        let mut content = column![heading(
            Icon::Database,
            "Models",
            format!(
                "What the variant {} is given to embed and to hear with.",
                self.variant
            )
        )]
        .spacing(14);

        // a small button of a line: an answer, or what is taken in
        // its place
        let small = |label: &'static str, taken: bool, message: Option<Message>| {
            button(text(label).size(12))
                .padding([4, 12])
                .style(theme::chip_button(taken))
                .on_press_maybe(message)
        };
        let mut model = column![
            text("What will you index?").size(15),
            // every model embeds these: the line is no question
            row![
                icon(Icon::Check, 14.0, Tone::Accent),
                text("Texts and documents").size(13),
                text("text, PDF, Excel and Word")
                    .size(12)
                    .style(theme::secondary_text),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(10);
        // a line for each kind that a model is chosen by, which a
        // person answers; with a file or no model taken, the question
        // is put aside and its buttons give nothing
        for (kind, answer) in &self.answers {
            // the answer for speech stands beside a file that was
            // taken, which the settings keep its model with
            let asked = match kind {
                crate::wizard::Kind::Pictures => self.other.is_none(),
                crate::wizard::Kind::Speech => self.other != Some(Other::Nothing),
            };
            let says = |said: bool| asked.then_some(Message::Answer(*kind, said));
            let name = kind.id();
            model = model.push(
                row![
                    // under the mark of the line over it
                    space().width(14),
                    text(kind.name()).size(13),
                    text(kind.formats()).size(12).style(theme::secondary_text),
                    space().width(Length::Fill),
                    container(small("Yes", asked && *answer == Some(true), says(true)))
                        .id(Id::from(format!("{name}-yes"))),
                    container(small("No", asked && *answer == Some(false), says(false)))
                        .id(Id::from(format!("{name}-no"))),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }
        let mut other = row![
            text("Other:").size(12).style(theme::secondary_text),
            small(
                "use a model file that is on this disk",
                self.other == Some(Other::File),
                Some(Message::Other(Some(Other::File)))
            ),
            small(
                "fetch no model now",
                self.other == Some(Other::Nothing),
                Some(Message::Other(Some(Other::Nothing)))
            ),
        ]
        .spacing(8)
        .align_y(Alignment::Center);
        if self.other.is_some() {
            other = other.push(small(
                "back to the question",
                false,
                Some(Message::Other(None)),
            ));
        }
        model = model.push(other);
        if let Some(line) = self.download_line() {
            model = model.push(text(line).size(12));
        }
        // the notes of the models, which come under every agreement
        let mut notes = Vec::new();
        match self.chosen() {
            Some(Chosen::Fetch | Chosen::Pictures) => {
                // the agreement stands over the note of the model, so
                // that it is in the window without a scroll where a
                // card over this one took its place
                model = model.push(
                    container(check(
                        "I agree to the licence of the model",
                        self.agreed.model,
                        Message::AgreeModel,
                    ))
                    .id(Id::new("agree-model")),
                );
                notes.push(self.model_note());
            }
            Some(Chosen::File) => {
                model = model.push(
                    row![
                        field(
                            "GGUF model file",
                            "/path/to/model.gguf",
                            &self.model_file,
                            Message::ModelFile
                        )
                        .width(Length::Fill),
                        action(Icon::Folder, "Browse", false, Some(Message::PickModel)),
                    ]
                    .spacing(10)
                    .align_y(Alignment::End),
                );
            }
            Some(Chosen::Nothing) => {
                model = model.push(
                    text(
                        "No model is fetched: the window asks for a model file before it indexes.",
                    )
                    .size(12)
                    .style(theme::secondary_text),
                );
            }
            None => {}
        }
        // the model of speech, under what is said of the model: what
        // is fetched of it, and with the answer yes its agreement,
        // over the notes as the one of the model is
        if let Some(line) = self.speech_line() {
            model = model.push(text(line).size(12));
        }
        if self.speech() == Some(true) {
            model = model.push(
                container(check(
                    "I agree to the licence of the model of speech",
                    self.agreed.speech,
                    Message::AgreeSpeech,
                ))
                .id(Id::new("agree-speech")),
            );
            notes.push(self.speech_note());
        }
        for note in notes {
            model = model.push(text(note).size(12).style(theme::secondary_text));
        }
        content = content.push(card(model));
        scrolled(content)
    }

    /// The step of the options under its first cards: the server of
    /// MCP.
    fn view_options_rest<'a>(&'a self, mut content: Column<'a, Message>) -> El<'a> {
        if !self.clients.is_empty() {
            let mut clients = row![].spacing(20);
            for (at, client) in self.clients.iter().enumerate() {
                clients = clients.push(check(
                    client.name,
                    self.mcp_clients.contains(client),
                    move |on| Message::McpClient(at, on),
                ));
            }
            let mut server = column![
                text("MCP server").size(15),
                text(
                    "An agent searches a directory that aildb indexed through the server \
                     aildb mcp. Name a directory to add its server to the clients on this \
                     machine, or leave it empty: the MCP view of the window gives the lines \
                     for any directory later."
                )
                .size(12)
                .style(theme::secondary_text),
                row![
                    field("Directory", "none", &self.mcp_dir, Message::McpDir).width(Length::Fill),
                    action(Icon::Folder, "Browse", false, Some(Message::PickMcpDir)),
                ]
                .spacing(10)
                .align_y(Alignment::End),
                clients,
            ]
            .spacing(10);
            let dir = std::path::Path::new(self.mcp_dir.trim());
            if !self.mcp_dir.trim().is_empty() && !dir.join(".aildb").is_file() {
                server = server.push(
                    text(if dir.is_dir() {
                        "This directory has no index yet: the server starts once it is indexed in the window."
                    } else {
                        "This is no directory."
                    })
                    .size(12)
                    .style(theme::accent_text),
                );
            }
            content = content.push(card(server));
        }
        scrolled(content)
    }

    fn view_installing(&self) -> El<'_> {
        let mut progress = column![text(self.part).size(14)].spacing(10);
        // which model it is, once the installation knows: beside
        // the bytes of a fetch, or, where nothing is fetched, while
        // the files that are there are read
        let shown = self.fetched.is_some() || self.part == crate::install::CHECKING;
        if let Some(fetches) = self.fetches.as_ref().filter(|_| shown) {
            progress = progress.push(text(fetches).size(12).style(theme::secondary_text));
        }
        match self.fetched {
            Some((done, of)) if of > 0 => {
                progress = progress.push(progress_bar(0.0..=of as f32, done as f32));
                progress = progress.push(
                    text(format!("{} of {}", megabytes(done), megabytes(of)))
                        .size(12)
                        .style(theme::secondary_text),
                );
            }
            Some((done, _)) => {
                progress =
                    progress.push(text(megabytes(done)).size(12).style(theme::secondary_text));
            }
            None => {}
        }
        column![
            heading(
                Icon::Play,
                "Installing",
                format!("The variant {} into {}", self.variant, self.dir)
            ),
            card(progress),
        ]
        .spacing(14)
        .into()
    }

    fn view_done(&self) -> El<'_> {
        let mut content = column![].spacing(14);
        if let Some(done) = &self.done {
            content = content.push(heading(
                Icon::Check,
                "aildb is installed",
                format!(
                    "Version {}, the variant {}, in {}",
                    done.manifest.version,
                    done.manifest.variant,
                    done.places.files.display()
                ),
            ));
            for note in &done.notes {
                content = content.push(banner(
                    BannerKind::Neutral,
                    Icon::Alert,
                    Tone::Secondary,
                    note.clone(),
                ));
            }
            content = content.push(card(
                column![
                    text("What now").size(15),
                    text(if self.model_is_there() {
                        "Open aildb, choose a directory and index it: the model and its prefixes are already there."
                    } else {
                        "Open aildb, choose a directory, name a model file of GGUF in its Index view, and index it."
                    })
                    .size(13),
                    text("In a terminal, the command aildb does the same and is the MCP server: aildb --help.")
                        .size(13),
                    text(format!(
                        "To take it away: the action Uninstall aildb of its shortcut, or {} --uninstall.",
                        done.places
                            .files
                            .join(crate::system::executable(crate::system::UNINSTALLER))
                            .display()
                    ))
                    .size(12)
                    .style(theme::muted_text),
                ]
                .spacing(8),
            ));
        }
        if let Some(why) = &self.error {
            content = content.push(banner(
                BannerKind::Danger,
                Icon::Alert,
                Tone::Danger,
                why.clone(),
            ));
        }
        scrolled(content)
    }

    fn view_failed(&self) -> El<'_> {
        let mut content = column![
            heading(
                Icon::Alert,
                "aildb was not installed",
                if self.cuda_not_fetched() {
                    "Nothing was written."
                } else {
                    "What the installation wrote was taken away again."
                }
            ),
            banner(
                BannerKind::Danger,
                Icon::Alert,
                Tone::Danger,
                self.error.clone().unwrap_or_default()
            ),
        ]
        .spacing(14);
        if self.cuda_not_fetched() {
            content = content.push(card(
                column![
                    text("The variant of CUDA is not in this installer").size(15),
                    text(
                        "It is fetched from the release of aildb-desktop, and the fetch failed. \
                         In the step of the graphics card, Use a file names the archive \
                         aildb-payload-…-cuda.tar.gz where it is on this disk; or take the \
                         variant of Vulkan, which is in this installer and computes on the \
                         same card."
                    )
                    .size(13)
                    .style(theme::secondary_text),
                    action(
                        Icon::Layers,
                        "Choose the graphics card",
                        false,
                        Some(Message::ToCard)
                    ),
                ]
                .spacing(12),
            ));
        }
        content.into()
    }

    fn view_remove(&self) -> El<'_> {
        let mut content = column![].spacing(14);
        match self.step {
            Step::Removed => {
                content = content.push(match &self.error {
                    Some(why) => column![
                        heading(Icon::Alert, "aildb was not uninstalled", ""),
                        banner(BannerKind::Danger, Icon::Alert, Tone::Danger, why.clone()),
                    ]
                    .spacing(14),
                    None => column![heading(
                        Icon::Check,
                        "aildb is uninstalled",
                        "What the installer wrote is gone. The settings of the window and your indexes stay."
                    )],
                });
                for line in &self.left {
                    content = content.push(banner(
                        BannerKind::Neutral,
                        Icon::Alert,
                        Tone::Secondary,
                        line.clone(),
                    ));
                }
            }
            _ => {
                let under = match self.installed() {
                    Some(m) => format!(
                        "Version {}, the variant {}, in {}",
                        m.version, m.variant, self.dir
                    ),
                    None => format!("Nothing is installed in {}", self.dir),
                };
                content = content.push(heading(Icon::Close, "Uninstall aildb", under));
                content = content.push(card(
                    column![
                        text("The executables, the links to the commands, the shortcut and the model that was fetched are taken away, by the list that the installation kept.")
                            .size(13),
                        text("The settings of the window stay, and so does every index: an index is a file in the directory it is of.")
                            .size(13)
                            .style(theme::secondary_text),
                    ]
                    .spacing(8),
                ));
                if self.step == Step::Removing {
                    content = content.push(banner(
                        BannerKind::Neutral,
                        Icon::Refresh,
                        Tone::Secondary,
                        "Removing".to_string(),
                    ));
                }
            }
        }
        content.into()
    }
}
