//! What the window has the library do, each a function that blocks
//! and gives back what is shown: no widget and no message is here, so
//! a test calls them as the window does.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use aildb::build::{Input, build as build_index};
use aildb::embed;
use aildb::error::Error;
use aildb::format::Measure;
use aildb::format::record::{RecordRef, ValueRef};
use aildb::index::extract::Modality;
use aildb::index::source::{self, Place, Source};
use aildb::index::{self, Progress, Texts};
use aildb::search::filter::Filter;
use aildb::search::{Query, at_least, search};
use aildb::store::Index;

use crate::settings::Model;

/// An error as the window shows it: the line of the command and its
/// exit status.
fn said(e: Error) -> String {
    format!("{e} (status {})", e.status())
}

/// The model of the directory that was searched last, kept loaded,
/// with the device it was loaded for.
type Held = (PathBuf, Option<String>, Texts);

#[derive(Clone, Default)]
pub struct Engines(Arc<Mutex<Option<Held>>>);

impl Engines {
    /// The model let go, so that its memory is free before the next
    /// search loads one, if no search has it. It does not wait: a
    /// search holds the model while it loads it, refreshes the index
    /// and embeds the words, and the window that asks this is not kept
    /// for as long. A search finds what it is given by its directory
    /// and its device, and loads another where they are not its own.
    pub fn forget(&self) {
        if let Ok(mut held) = self.0.try_lock() {
            *held = None;
        }
    }

    /// The engine held for as long as `during` runs, as a search holds
    /// it: for a test of what the window does meanwhile.
    pub fn held<T>(&self, during: impl FnOnce() -> T) -> T {
        let _held = self.0.lock();
        during()
    }
}

/// A record of a result.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub rank: usize,
    pub score: f32,
    pub name: String,
    pub fields: Vec<(String, String)>,
    pub text: Option<String>,
    /// The file the record is of and its place in it, for a record
    /// of the index of a directory, as the library says it.
    pub source: Option<Source>,
    /// The file of the record as the index had it when the record was
    /// read: the SHA-256 of its bytes that the manifest says, empty
    /// where it says none. A preview is read for the record only from
    /// a copy of that file, and not from one that was written since.
    pub version: String,
}

/// What the preview of a record is drawn as: the text of a chunk as
/// it always was, or what the format of its file asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The text of the record: prose, code, or a page of a PDF file.
    Text,
    /// A picture of PNG or of JPEG.
    Picture,
    /// Rows of a sheet of a workbook.
    Cells,
    /// Paragraphs of a document of Word under their heading.
    Passage,
    /// Rows of a table of a document of Word.
    Table,
    /// What is said in an interval of a recording or a video: the
    /// text of the record is what was heard.
    Speech,
    /// What a video shows in an interval: the record is of one frame
    /// of it and has no text.
    Scene,
}

/// A time of the playing of a recording or a video as a person
/// reads it, hours, minutes and seconds: `0:01:05`. The thousandths
/// are left out, so the beginning of an interval is said by the
/// second it is in.
pub fn clock(ms: u64) -> String {
    let seconds = ms / 1000;
    format!(
        "{}:{:02}:{:02}",
        seconds / 3600,
        seconds % 3600 / 60,
        seconds % 60
    )
}

/// The characters of a line from which it is taken for one that was
/// wrapped, and the line after it for its continuation.
pub const WRAPPED: usize = 48;

impl Row {
    fn field(&self, name: &str) -> Option<&str> {
        self.fields
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// The file of a record of the index of a directory, as its
    /// directory names it.
    pub fn path(&self) -> Option<&str> {
        self.source.as_ref().map(|s| s.path.as_str())
    }

    /// What a reader takes the record for: the file of a record of
    /// the index of a directory, and the name of any other.
    pub fn title(&self) -> &str {
        self.path().unwrap_or(&self.name)
    }

    /// Where in its file a record of the index of a directory is:
    /// its lines, its page, the cells of its sheet, its blocks or
    /// the rows of its table under their heading, the size of a
    /// picture, or the interval of a recording or a video with what
    /// it is of, `speech` or `scene`: from the second it begins in
    /// to the one by which it has ended.
    pub fn place(&self) -> Option<String> {
        let range = |what: &str, first: u64, last: u64| match first == last {
            true => format!("{what} {first}"),
            false => format!("{what}s {first}\u{2013}{last}"),
        };
        Some(match &self.source.as_ref()?.place {
            Place::Lines { start, end } => range("line", *start, *end),
            Place::Page(page) => format!("page {page}"),
            Place::Cells { sheet, cells, .. } => format!("{sheet}, {cells}"),
            Place::Blocks {
                blocks,
                heading,
                table,
            } => {
                let at = match table {
                    Some((number, first, last)) => {
                        format!("{} of table {number}", range("row", *first, *last))
                    }
                    None => range("block", blocks.0, blocks.1),
                };
                match heading.is_empty() {
                    true => at,
                    false => format!("{heading}, {at}"),
                }
            }
            Place::Picture { width, height } => format!("{width} \u{d7} {height}"),
            Place::Interval {
                modality,
                start_ms,
                end_ms,
                ..
            } => format!(
                "{}, {}\u{2013}{}",
                match modality {
                    Modality::Speech => "speech",
                    Modality::Visual => "scene",
                },
                clock(*start_ms),
                // the second by which it has ended, so that an
                // interval within one second has two times
                clock(end_ms.saturating_add(999))
            ),
        })
    }

    /// A passage of a document of Word as the preview draws it: the
    /// heading it is under, empty for none, and its paragraphs, a
    /// line each, without the heading where the text of the record
    /// begins with it.
    pub fn passage(&self) -> Option<(&str, String)> {
        let Place::Blocks {
            heading,
            table: None,
            ..
        } = &self.source.as_ref()?.place
        else {
            return None;
        };
        let text = self.text.as_deref()?;
        let body = match text.split_once('\n') {
            Some((first, rest)) if !heading.is_empty() && first.trim() == heading.trim() => rest,
            _ => text,
        };
        Some((heading.as_str(), body.trim_end().to_string()))
    }

    /// The file of the record and its version, for a record of one.
    pub fn filed(&self) -> Option<Filed> {
        Some((self.path()?.to_string(), self.version.clone()))
    }

    /// What the preview of the record is drawn as.
    pub fn kind(&self) -> Kind {
        match self.source.as_ref().map(|s| &s.place) {
            Some(Place::Picture { .. }) => Kind::Picture,
            Some(Place::Cells { .. }) => Kind::Cells,
            Some(Place::Blocks { table: Some(_), .. }) => Kind::Table,
            Some(Place::Blocks { table: None, .. }) => Kind::Passage,
            Some(Place::Interval {
                modality: Modality::Speech,
                ..
            }) => Kind::Speech,
            Some(Place::Interval {
                modality: Modality::Visual,
                ..
            }) => Kind::Scene,
            Some(Place::Lines { .. } | Place::Page(_)) | None => Kind::Text,
        }
    }

    /// What is written under the title, in the order of reading and
    /// without what the title has: the place and the language of a
    /// record of the index of a directory, and for any other record
    /// its fields.
    pub fn tags(&self) -> Vec<String> {
        match self.place() {
            Some(place) => {
                let mut tags = vec![place];
                // the frame that the record of a scene is of
                if let Some(Place::Interval {
                    frame_ms: Some(frame_ms),
                    ..
                }) = self.source.as_ref().map(|s| &s.place)
                {
                    tags.push(format!("frame at {}", clock(*frame_ms)));
                }
                tags.extend(self.field("language").map(str::to_string));
                // what the place says already
                let known = [
                    "path",
                    "start",
                    "end",
                    "language",
                    "sheet",
                    "cells",
                    "heading",
                    "table",
                    "first_row",
                    "last_row",
                    "width",
                    "height",
                    "modality",
                    "start_ms",
                    "end_ms",
                    "frame_ms",
                ];
                tags.extend(
                    self.fields
                        .iter()
                        .filter(|(k, _)| !known.contains(&k.as_str()))
                        .map(|(k, v)| format!("{k}: {v}")),
                );
                tags
            }
            None => self
                .fields
                .iter()
                .filter(|(_, v)| *v != self.name)
                .map(|(k, v)| format!("{k}: {v}"))
                .collect(),
        }
    }

    /// The text of the record as it is copied: a line that says where
    /// it is from, and the text.
    pub fn excerpt(&self) -> String {
        let from = match self.place() {
            Some(place) => format!("{}, {place}", self.title()),
            None => self.name.clone(),
        };
        match &self.text {
            Some(text) => format!("{from}\n\n{}\n", text.trim_end()),
            None => format!("{from}\n"),
        }
    }

    /// The text of the record as the preview shows it, and whether it
    /// is prose. The lines of prose are those of its file, which a
    /// person or a program wrapped at some width: the lines of a
    /// paragraph are joined, so that the preview wraps them at its
    /// own: a line goes on in the next if it is long, `WRAPPED`
    /// characters or more. A line that begins as a list, a heading, a table, a
    /// quotation or indented text does, stays a line, as every line
    /// between two fences does. Any other text is shown as it is,
    /// with no line of it wrapped.
    pub fn shown(&self) -> Option<(String, bool)> {
        let text = self.text.as_deref()?;
        // a paragraph of a document of Word is a line, which the
        // preview wraps and joins to no other
        // and so is what was heard in an interval, which has no
        // lines of its own
        if matches!(self.kind(), Kind::Passage | Kind::Speech) {
            return Some((text.to_string(), true));
        }
        let prose = matches!(self.field("language"), Some("markdown" | "text" | "pdf"))
            && self.path().is_some();
        if !prose {
            return Some((text.to_string(), false));
        }
        let stands_alone = |line: &str| {
            let t = line.trim_start();
            line.starts_with("    ")
                || line.starts_with('\t')
                || t.starts_with(['#', '|', '>', '-', '*', '+', '=', '<'])
                || t.split_once(['.', ')'])
                    .is_some_and(|(n, _)| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        };
        let mut out = String::with_capacity(text.len());
        let mut fenced = false;
        // whether the line before this one can take this one after it
        let mut open = false;
        for line in text.lines() {
            let fence =
                line.trim_start().starts_with("```") || line.trim_start().starts_with("~~~");
            let alone = fenced || fence || line.trim().is_empty() || stands_alone(line);
            if open && !alone {
                out.push(' ');
                out.push_str(line.trim());
            } else {
                if !out.is_empty() {
                    out.push('\n');
                }
                out.push_str(line.trim_end());
            }
            if fence {
                fenced = !fenced;
            }
            // a line of a list takes the lines that go on with it
            // and only a line that is long was wrapped: a short one
            // ends where its writer ended it
            open = !(fenced || fence || line.trim().is_empty())
                && !line.trim_start().starts_with(['#', '|'])
                && !line.ends_with("  ")
                && line.chars().count() >= WRAPPED;
        }
        Some((out, true))
    }
}

/// Rows and columns of cells as the preview draws them: rows of a
/// sheet of a workbook or of a table of a document of Word, those of
/// the record and the ones about them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grid {
    /// What is written over the grid: the sheet and its cells, or
    /// the table and its rows.
    pub title: String,
    /// The names of the columns, `A`, `B`, as Excel writes them;
    /// none for a table of a document.
    pub columns: Vec<String>,
    /// The headings of the columns, the first row of the sheet or of
    /// the table, which stay in view; nothing where the rows shown
    /// begin with that row.
    pub head: Option<(u64, Vec<String>)>,
    /// The rows that are shown, each with its number, from 1.
    pub rows: Vec<(u64, Vec<String>)>,
    /// The first and the last row of the record, which are marked.
    pub marked: (u64, u64),
    /// Whether the sheet or the table has rows or columns that are
    /// not shown.
    pub cut: bool,
}

/// The most characters of a cell that a grid shows without a tip:
/// a cell is as wide as about that many of the widest letters, so
/// one that is cut has more.
pub const FITS: usize = 10;
/// The most characters and the most lines that the tip of a cell
/// says: a tip is drawn within the window and is not scrolled, so it
/// says the beginning of a long cell, and the whole is read in the
/// pane that a press of the cell opens.
pub const TIP: usize = 600;
pub const TIP_LINES: usize = 8;

/// What the tip of a cell of a grid says, which the pointer over the
/// cell shows: a cell that may say more than its width shows, up to
/// `TIP_LINES` lines and `TIP` characters, and then `…` where the
/// cell has more; nothing for a cell that is short, of one line and
/// without a tab or another control character, which is read as it
/// is drawn.
pub fn tip(cell: &str) -> Option<String> {
    // a tab or a line feed is drawn wider than a letter, or as
    // another line
    if cell.chars().count() <= FITS && !cell.chars().any(char::is_control) {
        return None;
    }
    let lines: Vec<&str> = cell.split('\n').take(TIP_LINES).collect();
    let mut said: String = lines.join("\n").chars().take(TIP).collect();
    if said.len() < cell.len() {
        said.push('…');
    }
    Some(said)
}

impl Grid {
    /// What the cell of this row, by its number, and of this column,
    /// from 0, says, among the headings and the rows that are shown.
    pub fn cell(&self, row: u64, column: usize) -> Option<&str> {
        self.head
            .iter()
            .chain(&self.rows)
            .find(|(number, _)| *number == row)
            .and_then(|(_, cells)| cells.get(column))
            .map(String::as_str)
    }

    /// The name of a cell over its text: `B12` in a sheet, whose
    /// columns have letters, and the row and the column in a table.
    pub fn named(&self, row: u64, column: usize) -> String {
        match self.columns.get(column) {
            Some(letters) => format!("{letters}{row}"),
            None => format!("Row {row}, column {}", column + 1),
        }
    }
}

/// The rows about those of a record that a grid shows, before and
/// after them, and the most columns it has.
pub const ABOUT: u64 = 20;
/// The rows of a grid before those of the record: few, so that the
/// rows of the record are in view when the grid is drawn.
pub const BEFORE: u64 = 5;
pub const COLUMNS: usize = 40;

/// What the preview of a record shows beside its text, which is read
/// from the file that the index keeps of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Nothing: the text of the record is its preview.
    Text,
    /// A picture: its points, made from the bytes of its file.
    Picture(Pixels),
    /// The cells of a sheet or of a table.
    Grid(Grid),
    /// Nothing, and why: a line for the reader, who has the text and
    /// the place of the record still.
    Missing(String),
}

/// The points of a picture, four bytes each, red, green, blue and
/// how opaque it is, row after row from the top.
#[derive(Clone, PartialEq, Eq)]
pub struct Pixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Arc<Vec<u8>>,
}

impl std::fmt::Debug for Pixels {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Pixels({} by {})", self.width, self.height)
    }
}

/// The most points a side of a picture has in the preview and on a
/// card: a larger one is made smaller, with its proportions.
pub const SIDE: u32 = 2048;
pub const THUMB: u32 = 96;

/// The most bytes that are taken to make the points of a picture: one
/// of more is not drawn, and the preview says so.
const DECODED: u64 = 512 << 20;

/// The points of the picture that these bytes are, of PNG or of
/// JPEG, with no side of more than `side` points.
pub fn pixels(bytes: &[u8], side: u32) -> Result<Pixels, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(DECODED);
    reader.limits(limits);
    let picture = reader.decode().map_err(|e| e.to_string())?;
    let picture = match picture.width() > side || picture.height() > side {
        true => picture.resize(side, side, image::imageops::FilterType::Triangle),
        false => picture,
    };
    let rgba = picture.into_rgba8();
    Ok(Pixels {
        width: rgba.width(),
        height: rgba.height(),
        rgba: Arc::new(rgba.into_raw()),
    })
}

/// A file as a record was read of it: its path and its version, the
/// SHA-256 that the manifest said of it then.
pub type Filed = (String, String);

/// These pictures made small for a card, from the copies that the
/// index of `file` keeps; one that the index keeps no copy of, or a
/// copy of another version than the one asked for, or that cannot be
/// drawn, is left out.
pub fn thumbs(file: &Path, wanted: &[Filed]) -> Vec<(Filed, Pixels)> {
    let Ok(index) = Index::open(file) else {
        return Vec::new();
    };
    let files = Files::of(&index);
    wanted
        .iter()
        .filter(|(path, version)| files.version(path) == version)
        .filter_map(|filed| match index::original(&index, &filed.0) {
            Ok(index::Original::Kept(bytes)) => {
                pixels(bytes, THUMB).ok().map(|p| (filed.clone(), p))
            }
            _ => None,
        })
        .collect()
}

/// A grid of these rows, each with its number and its cells from the
/// first column on: the first of them is the headings, the rows
/// `marked`, `BEFORE` before them and `ABOUT` after them are shown.
fn grid(
    title: String,
    columns: Vec<String>,
    all: Vec<(u64, Vec<String>)>,
    marked: (u64, u64),
) -> Grid {
    let wide = all.iter().map(|(_, cells)| cells.len()).max().unwrap_or(0);
    let shown = |cells: &[String]| -> Vec<String> {
        let mut cells: Vec<String> = cells.iter().take(COLUMNS).cloned().collect();
        cells.resize(wide.min(COLUMNS), String::new());
        cells
    };
    let (from, to) = (
        marked.0.saturating_sub(BEFORE),
        marked.1.saturating_add(ABOUT),
    );
    let first = all.first().map(|(n, _)| *n);
    let rows: Vec<(u64, Vec<String>)> = all
        .iter()
        .filter(|(n, _)| (from..=to).contains(n) && Some(*n) != first)
        .map(|(n, cells)| (*n, shown(cells)))
        .collect();
    let head = all.first().map(|(n, cells)| (*n, shown(cells)));
    // the headings are a row of their own over the others
    let cut = wide > COLUMNS || rows.len() + usize::from(head.is_some()) < all.len();
    Grid {
        title,
        columns: columns.into_iter().take(COLUMNS).collect(),
        head,
        rows,
        marked,
        cut,
    }
}

/// What a preview says of a record whose file the index has another
/// copy of than the one the record was read from.
pub const WRITTEN_SINCE: &str = "The file was written again since this record was found, and the \
     index keeps its copy of now alone: what is here is the record as it was found.";

/// The frame of a scene of the video `source`, the one shown at
/// `frame_ms`, or nothing where `stop` was set before it was read.
/// It is of the bytes that `index` keeps of the video, so an index
/// that was moved from its directory has it; of an index that keeps
/// none, it is of the video in the directory of the index `file`,
/// if the file there is the one the record was made of: its bytes
/// have the sum `version`, which the manifest says. That file is
/// opened once, summed and read for its frames as it is open, so
/// what takes its name meanwhile is not read, and it is refused if
/// it was written on the way. Every frame before the one asked is
/// decoded, since the library seeks none.
#[cfg(feature = "video")]
fn frame(
    index: Index,
    file: &Path,
    source: &Source,
    version: &str,
    frame_ms: u64,
    reading: &Reading,
) -> Result<Option<Shown>, Error> {
    use index::video::{Kept, Video};
    use std::io::Seek;
    let missing = |why: &str| {
        Ok(Some(Shown::Missing(format!(
            "The index keeps no copy of this video, and its frame is read from the video in \
             the directory of the index, {why}."
        ))))
    };
    let stop = Some(reading.stop);
    let mut film = match Video::kept(index, &source.path, source.format, stop)? {
        Kept::Video(film) => *film,
        Kept::Stopped => return Ok(None),
        Kept::Unread(why) => {
            return Ok(Some(Shown::Missing(format!(
                "The frame cannot be read from the copy of the video in the index: {why}."
            ))));
        }
        Kept::NotKept(_) => {
            let dir = match file.parent() {
                Some(dir) if index::index_path(dir) == file => dir,
                _ => return missing("and this index is not in its directory"),
            };
            let Ok(mut video) = std::fs::File::open(dir.join(&source.path)) else {
                return missing("and the file is not there");
            };
            // what the file is as it is opened, by which a file that
            // is written while it is read is known
            let state = |f: &std::fs::File| f.metadata().map(|m| (m.len(), m.modified().ok()));
            let before = state(&video);
            match index::sum_until(&mut video, stop) {
                Ok(None) => return Ok(None),
                Ok(Some(sum)) if sum == version => {}
                Ok(Some(_)) => {
                    return missing("and the file there is another than the one that was indexed");
                }
                Err(e) => return missing(&format!("which cannot be read: {e}")),
            }
            (reading.summed)();
            if let Err(e) = video.rewind() {
                return missing(&format!("which cannot be read: {e}"));
            }
            let mut film = match video
                .try_clone()
                .map_err(|e| e.to_string())
                .and_then(|open| Video::of(open, source.format))
            {
                Ok(film) => film,
                Err(why) => return missing(&format!("which cannot be read: {why}")),
            };
            let Ok(picture) = film.next_until(frame_ms, stop) else {
                return Ok(None);
            };
            // the bytes that were summed are those that were decoded
            // only if nothing wrote the file between the two
            match (before, state(&video)) {
                (Ok(before), Ok(after)) if before == after => {}
                _ => return missing("which was written while it was read"),
            }
            return Ok(Some(drawn(picture)));
        }
    };
    match film.next_until(frame_ms, stop) {
        Ok(picture) => Ok(Some(drawn(picture))),
        Err(_) => Ok(None),
    }
}

/// A frame as the preview draws it, or that the video has none at
/// the time of the scene.
#[cfg(feature = "video")]
fn drawn(picture: Option<index::video::Picture>) -> Shown {
    let Some(picture) = picture else {
        return Shown::Missing("The video has no frame at the time of this scene.".to_string());
    };
    // as the model was given it: a file of PNG of no more points a
    // side than the library gives a model
    match pixels(&index::scene::png(&picture), SIDE) {
        Ok(pixels) => Shown::Picture(pixels),
        Err(e) => Shown::Missing(format!("The frame cannot be drawn: {e}.")),
    }
}

/// In an executable without the decoders of video, why no frame is
/// drawn.
#[cfg(not(feature = "video"))]
fn frame(
    _: Index,
    _: &Path,
    _: &Source,
    _: &str,
    _: u64,
    _: &Reading,
) -> Result<Option<Shown>, Error> {
    Ok(Some(Shown::Missing(
        "This aildb-desktop was built without the decoders of video, and draws no frame of one."
            .to_string(),
    )))
}

/// What a preview that is read is told: `stop`, which is set when
/// nobody wants the preview any more, and is looked at while a video
/// is summed and decoded; and `summed`, which is called when the
/// video of a directory was summed and before its frames are read,
/// where a test has another file take its name or writes it.
pub struct Reading<'a> {
    pub stop: &'a std::sync::atomic::AtomicBool,
    pub summed: &'a dyn Fn(),
}

/// What `shown` gives, of a reading that nothing tells to end.
pub fn shown(file: &Path, row: &Row) -> Shown {
    let never = std::sync::atomic::AtomicBool::new(false);
    let reading = Reading {
        stop: &never,
        summed: &|| {},
    };
    // it was not told to end, so it has ended with what it shows
    shown_until(file, row, &reading)
        .unwrap_or_else(|| Shown::Missing("The preview was not read to its end.".to_string()))
}

/// What the preview of `row` shows beside its text, from the index
/// of the file `file`: the picture, the cells of its sheet or the
/// rows of its table, as the bytes that the index keeps of its file
/// have them, so that an index that was moved from its directory
/// shows them still; and the frame of a scene of a video. Nothing is
/// given where `reading.stop` was set before the frame of a scene
/// was read: the preview of a late scene of a long video is let go
/// of so, and the thread that reads it is free for the next.
pub fn shown_until(file: &Path, row: &Row, reading: &Reading) -> Option<Shown> {
    let Some(source) = &row.source else {
        return Some(Shown::Text);
    };
    if matches!(row.kind(), Kind::Text | Kind::Passage | Kind::Speech) {
        return Some(Shown::Text);
    }
    let read = || -> Result<Option<Shown>, Error> {
        let index = Index::open(file)?;
        if Files::of(&index).version(&source.path) != row.version {
            return Ok(Some(Shown::Missing(WRITTEN_SINCE.to_string())));
        }
        if let Place::Interval {
            frame_ms: Some(frame_ms),
            ..
        } = &source.place
        {
            return frame(index, file, source, &row.version, *frame_ms, reading);
        }
        let bytes = match index::original(&index, &source.path)? {
            index::Original::Kept(bytes) => bytes,
            index::Original::NotKept(why) => {
                return Ok(Some(Shown::Missing(format!(
                    "The index keeps no copy of this file: {why}."
                ))));
            }
        };
        Ok(Some(match &source.place {
            Place::Picture { .. } => match pixels(bytes, SIDE) {
                Ok(pixels) => Shown::Picture(pixels),
                Err(e) => Shown::Missing(format!("The picture cannot be drawn: {e}.")),
            },
            Place::Cells { sheet, cells, rows } => {
                let found = index::xlsx::sheets(bytes)
                    .and_then(|all| all.into_iter().find(|s| &s.name == sheet));
                let Some(found) = found else {
                    return Ok(Some(Shown::Missing(format!(
                        "The copy of this file in the index has no sheet {sheet:?} that can be read."
                    ))));
                };
                // one column more than is shown says that there are
                // more: a cell far to the right makes no row that long
                let (first, last) = found.columns().unwrap_or((0, 0));
                let last = last.min(first.saturating_add(COLUMNS as u32));
                let columns = (first..=last).map(index::xlsx::column_name).collect();
                let all = found
                    .rows
                    .iter()
                    .map(|r| {
                        let mut line = vec![String::new(); (last - first + 1) as usize];
                        for (column, said) in &r.cells {
                            if let Some(cell) = line.get_mut(column.saturating_sub(first) as usize)
                                && *column >= first
                            {
                                *cell = said.clone();
                            }
                        }
                        (u64::from(r.number), line)
                    })
                    .collect();
                Shown::Grid(grid(format!("{sheet}, {cells}"), columns, all, *rows))
            }
            Place::Blocks {
                table: Some((number, first, last)),
                heading,
                ..
            } => {
                let found = index::docx::blocks(bytes).and_then(|blocks| {
                    blocks
                        .into_iter()
                        .filter_map(|b| match b {
                            index::docx::Block::Table(rows) => Some(rows),
                            _ => None,
                        })
                        .nth((*number as usize).checked_sub(1)?)
                });
                let Some(found) = found else {
                    return Ok(Some(Shown::Missing(format!(
                        "The copy of this file in the index has no table {number} that can be read."
                    ))));
                };
                let all = found
                    .into_iter()
                    .enumerate()
                    .map(|(i, cells)| (i as u64 + 1, cells))
                    .collect();
                let title = match heading.is_empty() {
                    true => format!("Table {number}"),
                    false => format!("{heading}, table {number}"),
                };
                Shown::Grid(grid(title, Vec::new(), all, (*first, *last)))
            }
            _ => Shown::Text,
        }))
    };
    read().unwrap_or_else(|e| {
        Some(Shown::Missing(format!(
            "The preview could not be read: {e}."
        )))
    })
}

/// What a search is asked for, as the window has it in its inputs.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    /// Words for a directory, numbers with commas for a file.
    pub query: String,
    pub limit: String,
    /// Filters with spaces between them.
    pub filters: String,
    /// A share for an approximate search, or nothing.
    pub recall: String,
    /// For a directory: no refresh before the search.
    pub stale: bool,
    /// The least score of a record that is shown, or nothing.
    pub least: String,
}

impl Asked {
    /// What is asked beside the words, each by a short name: what the
    /// window shows of a search and beside the composer.
    pub fn set(&self) -> Vec<(&'static str, String)> {
        let mut set = Vec::new();
        let mut text = |name, shown: String, value: &str| {
            if !value.trim().is_empty() {
                set.push((name, shown));
            }
        };
        text(
            "Filter",
            format!("filter: {}", self.filters.trim()),
            &self.filters,
        );
        text("Results", format!("top {}", self.limit.trim()), &self.limit);
        text(
            "Recall",
            format!("recall {}", self.recall.trim()),
            &self.recall,
        );
        text(
            "Least score",
            format!("at least {}", self.least.trim()),
            &self.least,
        );
        if self.stale {
            set.push(("No refresh", "no refresh".to_string()));
        }
        set
    }

    /// Every option as it is when nothing was asked; the words stay.
    pub fn clear(&mut self) {
        *self = Asked {
            query: std::mem::take(&mut self.query),
            ..Asked::default()
        };
    }
}

/// What the refresh before a search of a directory did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Refresh {
    /// The index is as the directory was when the search began, or
    /// the search was of a file, which has no refresh.
    #[default]
    Done,
    /// None was asked for.
    LeftOut,
    /// Another program was writing the index: the search is of what
    /// it published last.
    Busy,
}

/// What a search found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// The records that are shown, the nearest first.
    pub rows: Vec<Row>,
    /// The records that came after them and are below the least score
    /// that was asked for.
    pub below: Vec<Row>,
    pub refresh: Refresh,
    /// The least score that was asked for, which told `rows` from
    /// `below`, if one was.
    pub least: Option<f32>,
    /// The model file of the index of a directory, as its index names
    /// it; empty for the file of an index, whose vectors are given.
    pub model: String,
    /// The measure of the index, by which a score is read.
    pub measure: String,
    /// The PDF files of which the index has not every page, each
    /// with the numbers of the pages that were not read.
    pub partial: Vec<(String, Vec<u64>)>,
    /// The files of which a reader could read nothing, each with
    /// why, as the index that was searched says them: the index has
    /// no record of them, so a search finds none. A picture that the
    /// engine could not read is one of them.
    pub skipped: Vec<(String, String)>,
    /// Whether the refresh before the search wrote the index: a file
    /// was new, changed or gone, or the index was made anew.
    pub wrote: bool,
    /// The pictures of the directory that the index has no record
    /// of because its model was given no projector, as the refresh
    /// before the search counted them; none where no refresh was
    /// done.
    pub images_skipped: u64,
    /// The recordings and the videos of the directory of which the
    /// index has not what is said, because it has no model of
    /// speech, counted as the pictures are.
    pub speech_skipped: u64,
    /// The tracks of recordings and videos that the index has
    /// records of and that were not read whole: the path, the track
    /// and why, as the index that was searched says them.
    pub incomplete: Vec<(String, String, String)>,
}

/// How many pictures were left out for the lack of a projector, as
/// a sentence begins that says where one is named.
pub fn pictures_left_out(pictures: u64) -> String {
    format!(
        "{} left out: the model was given no projector, by which it would embed a picture.",
        match pictures {
            1 => "1 picture was".to_string(),
            n => format!("{n} pictures were"),
        }
    )
}

/// How many files could not be read, as the sentence over their
/// list.
pub fn could_not_be_read(files: usize) -> String {
    match files {
        1 => "1 file could not be read, and the index has no passage of it:".to_string(),
        n => format!("{n} files could not be read, and the index has no passage of them:"),
    }
}

impl Found {
    /// The tracks that were not read whole, each as a line.
    pub fn incomplete_lines(&self) -> Vec<String> {
        self.incomplete
            .iter()
            .map(|(path, track, reason)| track_line(path, track, reason))
            .collect()
    }

    /// The files that could not be read, each as a line: its path
    /// and why.
    pub fn skipped_lines(&self) -> Vec<String> {
        self.skipped
            .iter()
            .map(|(path, reason)| format!("{path}: {reason}"))
            .collect()
    }

    /// The pages of the file of a record that the index has not.
    pub fn unread(&self, row: &Row) -> Option<&[u64]> {
        let path = row.path()?;
        self.partial
            .iter()
            .find(|(p, _)| p == path)
            .map(|(_, pages)| pages.as_slice())
    }

    /// A score of this search as it is written.
    pub fn score(&self, score: f32) -> String {
        score_text(score, self.least)
    }

    /// How a score of this index is read, in a line.
    pub fn score_line(&self) -> String {
        let how = match self.measure.as_str() {
            "l2" => "The number of a result is its distance from the question: lower is nearer.",
            "dot" => {
                "The number of a result is the product of its vector and the question's: higher is nearer."
            }
            _ => {
                "The number of a result is its cosine similarity to the question: higher is nearer, and 1 is the most in theory, which the rounding of the sums can pass by a last digit."
            }
        };
        format!("{how} It compares results of one model and one collection, and is no probability.")
    }
}

/// A score as the window writes it: with three decimals, but where
/// they would put it on the other side of the least score that was
/// asked for. A record of 0.79961604 is below a least score of 0.8,
/// and "0.800" would say that it is not; it is then written with
/// every digit that tells it from the next, as `aildb search` writes
/// a score.
pub fn score_text(score: f32, least: Option<f32>) -> String {
    let short = format!("{score:.3}");
    let other_side = |least: f32| {
        short
            .parse::<f32>()
            .is_ok_and(|rounded| (rounded >= least) != (score >= least))
    };
    match least {
        Some(least) if other_side(least) => score.to_string(),
        _ => short,
    }
}

/// The pages of a file as a person reads them: `page 2`, `pages 2
/// and 4`, `pages 2, 4 and 7`.
pub fn pages(numbers: &[u64]) -> String {
    let all: Vec<String> = numbers.iter().map(u64::to_string).collect();
    match all.as_slice() {
        [] => "no page".to_string(),
        [one] => format!("page {one}"),
        [first @ .., last] => format!("pages {} and {last}", first.join(", ")),
    }
}

/// The files of the index of a directory, each with the SHA-256 that
/// its manifest says of it; nothing for an index that is of no
/// directory, whose records are of no file.
struct Files(Option<std::collections::BTreeMap<String, String>>);

impl Files {
    fn of(index: &Index) -> Files {
        let sections = &index.root().sections;
        Files(
            index::of_directory(sections)
                .then(|| index::state(sections, Path::new("")).ok())
                .flatten()
                .map(|(_, manifest)| {
                    manifest
                        .files
                        .into_iter()
                        .map(|(path, filed)| (path, filed.sha256))
                        .collect()
                }),
        )
    }

    /// The version of the file of this path now, empty for none.
    fn version(&self, path: &str) -> &str {
        self.0
            .as_ref()
            .and_then(|files| files.get(path))
            .map_or("", String::as_str)
    }
}

fn row(record: &RecordRef<'_>, data: Option<&[u8]>, rank: usize, score: f32, files: &Files) -> Row {
    // a record of an index that is of no directory is of no file,
    // whatever its fields are
    let source = files.0.as_ref().and_then(|_| source::of(record));
    let version = source
        .as_ref()
        .map(|s| files.version(&s.path).to_string())
        .unwrap_or_default();
    let fields = record
        .fields
        .iter()
        .map(|(k, v)| {
            let v = match *v {
                ValueRef::Text(t) => t.to_string(),
                ValueRef::Integer(n) => n.to_string(),
                ValueRef::Real(x) => x.to_string(),
            };
            (k.to_string(), v)
        })
        .collect();
    Row {
        rank,
        score,
        name: record.name.to_string(),
        fields,
        text: data
            .and_then(|d| std::str::from_utf8(d).ok())
            .map(str::to_string),
        source,
        version,
    }
}

fn rows(index: &Index, vector: &[f32], asked: &Asked) -> Result<Found, Error> {
    let limit = match asked.limit.trim() {
        "" => 10,
        n => n
            .parse()
            .map_err(|_| Error::Usage(format!("{n:?} is no number of results")))?,
    };
    let filters = asked
        .filters
        .split_whitespace()
        .map(Filter::parse)
        .collect::<Result<Vec<Filter>, Error>>()?;
    let recall = match asked.recall.trim() {
        "" => None,
        r => Some(
            r.parse::<f32>()
                .map_err(|_| Error::Usage(format!("{r:?} is no share")))?,
        ),
    };
    let hits = search(
        index,
        &Query {
            vector,
            limit,
            filters: &filters,
            threads: 0,
            integers: true,
            probes: None,
            recall,
        },
    )?;
    // the records of the least score are the first of those found,
    // which are in the order of their scores
    let least = match asked.least.trim() {
        "" => None,
        l => Some(
            l.parse::<f32>()
                .map_err(|_| Error::Usage(format!("{l:?} is no score")))?,
        ),
    };
    let kept = match least {
        None => hits.len(),
        Some(least) => at_least(index, hits.clone(), least)?.len(),
    };
    let mut out = Vec::with_capacity(hits.len());
    let files = Files::of(index);
    for (rank, hit) in hits.iter().enumerate() {
        let s = &index.segments()[hit.segment];
        let record = index.records(s)?.get(hit.record as usize)?;
        let data = match index.data(s)? {
            Some(d) => Some(d.get(hit.record as usize)?),
            None => None,
        };
        out.push(row(&record, data, rank + 1, hit.score, &files));
    }
    let below = out.split_off(kept);
    // what the index says of itself, however it was opened: the
    // tracks that were not read whole, of the same root as the
    // records; an index that is of no directory has none
    let incomplete = index::incomplete(&index.root().sections)?
        .into_iter()
        .map(|i| (i.path, i.track, i.reason))
        .collect();
    Ok(Found {
        rows: out,
        below,
        least,
        incomplete,
        measure: index.header().measure.name().to_string(),
        ..Found::default()
    })
}

/// Whether a directory has the file of an index.
pub fn indexed(dir: &Path) -> bool {
    index::index_path(dir).is_file()
}

/// The options of the engine for a device that was chosen, or for
/// the one llama.cpp chooses.
fn engine_on(device: Option<&str>) -> embed::Options {
    embed::Options {
        device: device.map(str::to_string),
        ..embed::Options::default()
    }
}

/// A search of an indexed directory for words, with the engine on
/// `device`, or on the one llama.cpp chooses. The index is refreshed
/// first unless `asked.stale`; the model stays loaded in `engines`.
/// A refresh that finds another program writing the index is left
/// out, and what is found says so: it is of the index as that program
/// published it last.
pub fn search_directory(
    engines: &Engines,
    dir: &Path,
    asked: &Asked,
    device: Option<&str>,
) -> Result<Found, String> {
    let run = || -> Result<Found, Error> {
        if asked.query.trim().is_empty() {
            return Err(Error::Usage("a search needs words".into()));
        }
        let options = engine_on(device);
        let mut held = engines
            .0
            .lock()
            .map_err(|_| Error::Embedding("a search before this one failed badly".into()))?;
        if !held
            .as_ref()
            .is_some_and(|(d, on, _)| d == dir && on.as_deref() == device)
        {
            *held = None;
            *held = Some((
                dir.to_path_buf(),
                device.map(str::to_string),
                Texts::open(dir, &options)?,
            ));
        }
        let Some((_, _, texts)) = held.as_mut() else {
            return Err(Error::Embedding("the model is not loaded".into()));
        };
        let mut wrote = false;
        let mut images_skipped = 0;
        let mut speech_skipped = 0;
        let refresh = if asked.stale {
            texts.reload(dir, &options)?;
            Refresh::LeftOut
        } else {
            match texts.refresh(dir, &options) {
                Ok(s) => {
                    wrote = s.rebuilt || s.added + s.changed + s.removed > 0;
                    images_skipped = s.images_skipped;
                    speech_skipped = s.speech_skipped;
                    Refresh::Done
                }
                Err(Error::Busy(_)) => {
                    // the index may be of another model by now
                    texts.reload(dir, &options)?;
                    Refresh::Busy
                }
                Err(e) => return Err(e),
            }
        };
        let vector = texts.query(&asked.query)?;
        let model = texts.config.model.clone();
        drop(held);
        let index = Index::open(&index::index_path(dir))?;
        let partial = index::partial(&index.root().sections)?
            .into_iter()
            .map(|p| (p.path, p.pages))
            .collect();
        // of the same root as the records, so what is said is of the
        // index that was searched
        let skipped = index::skipped(&index.root().sections)?
            .into_iter()
            .map(|s| (s.path, s.reason))
            .collect();
        Ok(Found {
            refresh,
            model,
            partial,
            skipped,
            wrote,
            images_skipped,
            speech_skipped,
            ..rows(&index, &vector, asked)?
        })
    };
    run().map_err(said)
}

/// A search of the file of an index for a vector, numbers with commas
/// between them.
pub fn search_file(path: &Path, asked: &Asked) -> Result<Found, String> {
    let run = || -> Result<Found, Error> {
        let vector = asked
            .query
            .split(',')
            .map(|t| {
                t.trim()
                    .parse::<f32>()
                    .map_err(|_| Error::Usage(format!("{t:?} in the query is not a number")))
            })
            .collect::<Result<Vec<f32>, Error>>()?;
        let index = Index::open(path)?;
        rows(&index, &vector, asked)
    };
    run().map_err(said)
}

/// A prefix as the text of an input of one line: a line feed is
/// written `\n`, a carriage return `\r`, a tab `\t` and a backslash
/// `\\`. The prefix that Qwen3-Embedding asks before a query has a
/// line feed in it, and an input of one line draws the two lines of
/// it one under the other, cut by its border.
pub fn one_line(prefix: &str) -> String {
    let mut text = String::with_capacity(prefix.len());
    for c in prefix.chars() {
        match c {
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            '\\' => text.push_str("\\\\"),
            c => text.push(c),
        }
    }
    text
}

/// The prefix that the text of an input says, the reverse of
/// `one_line`. A backslash before any other character, or at the end,
/// is itself: the text is read while it is typed, and none of it is
/// refused.
pub fn prefix(text: &str) -> String {
    let mut prefix = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let escaped = match (c, chars.peek()) {
            ('\\', Some('n')) => Some('\n'),
            ('\\', Some('r')) => Some('\r'),
            ('\\', Some('t')) => Some('\t'),
            ('\\', Some('\\')) => Some('\\'),
            _ => None,
        };
        match escaped {
            Some(e) => {
                prefix.push(e);
                chars.next();
            }
            None => prefix.push(c),
        }
    }
    prefix
}

/// Whether this executable hears what is said in a recording: it has
/// the engine of speech of aildb, or the one of the tests.
pub fn hears() -> bool {
    aildb::transcribe::built() || cfg!(feature = "fake-embedder")
}

/// Whether this executable reads the frames of a video for its
/// scenes: the readers of the library have the one of its pictures.
pub fn sees() -> bool {
    index::extract::versions().contains_key("visual")
}

/// Whether a name is the engine of speech of the tests, which has
/// no file.
fn fake_speech(name: &str) -> bool {
    cfg!(feature = "fake-embedder") && name.starts_with("fake-speech:")
}

/// How many recordings and videos were left out for the lack of a
/// model of speech, as a sentence begins that says where one is
/// named.
pub fn recordings_left_out(recordings: u64) -> String {
    format!(
        "What is said in {} left out: the index has no model of speech.",
        match recordings {
            1 => "1 recording or video was".to_string(),
            n => format!("{n} recordings and videos were"),
        }
    )
}

/// How many tracks of recordings and videos were not read whole, as
/// the sentence over their list.
pub fn not_read_whole(tracks: usize) -> String {
    match tracks {
        1 => "1 track of a recording or a video was not read whole, and the index has what \
              was read of it:"
            .to_string(),
        n => format!(
            "{n} tracks of recordings and videos were not read whole, and the index has what \
             was read of them:"
        ),
    }
}

/// A track that was not read whole as a line: its path, the track
/// and why.
fn track_line(path: &str, track: &str, reason: &str) -> String {
    format!("{path}, {track}: {reason}")
}

/// What the window asks of `aildb index`, as it has it in its inputs:
/// an input that is empty leaves what the index has. A prefix is the
/// text of its input, as `one_line` writes it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Indexing {
    pub model: String,
    pub document_prefix: String,
    pub query_prefix: String,
    pub lines: String,
    pub bytes: String,
    pub store: bool,
    pub groups: bool,
    pub integers: bool,
    /// The projector by which the model embeds pictures, or nothing
    /// for a model of texts: the one the index of the directory was
    /// made with, and for a new index the one of the model that is
    /// offered. A run names what this input has, so one that is
    /// emptied asks for an index without pictures.
    pub projector: String,
    /// The model of speech, by which what is said in a recording or
    /// a video is heard, or nothing: the one the index of the
    /// directory has, and for a new index the one of the directory
    /// that was indexed last. A run names what this input has, so
    /// one that is emptied asks for an index that hears nothing.
    pub speech_model: String,
}

/// Where the model and the prefixes of the inputs of a directory are
/// from, which the Index view says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    /// The index of the directory has them.
    #[default]
    Index,
    /// The directory has no index: they are those the installer
    /// wrote, for the model by this name, which it chose for a
    /// graphics card, for the processor alone, or which it was given;
    /// or which it fetched with a projector, because the model that
    /// embeds pictures was chosen.
    Installed {
        name: String,
        card: Option<bool>,
        pictures: bool,
    },
    /// The directory has no index: they are those of the directory
    /// that was indexed last.
    Last,
    /// The directory has no index, and no model is known.
    Nothing,
}

impl Origin {
    /// What the Index view says of the model it offers, or nothing
    /// for a directory that has an index.
    pub fn line(&self) -> Option<String> {
        match self {
            Origin::Index => None,
            Origin::Installed {
                name,
                card,
                pictures,
            } => {
                let name = match name.is_empty() {
                    true => "the model".to_string(),
                    false => name.clone(),
                };
                Some(match card {
                    _ if *pictures => format!(
                        "This directory has no index yet. The model is {name}, which the installer \
                         fetched with its projector because the model that embeds pictures as \
                         well as texts was chosen."
                    ),
                    Some(true) => format!(
                        "This directory has no index yet. The model is {name}, which the installer \
                         fetched because this installation computes on a graphics card."
                    ),
                    Some(false) => format!(
                        "This directory has no index yet. The model is {name}, which the installer \
                         fetched because this installation computes on the processor alone."
                    ),
                    None => format!(
                        "This directory has no index yet. The model is {name}, the file that was \
                         named to the installer."
                    ),
                })
            }
            Origin::Last => Some(
                "This directory has no index yet. The model and the prefixes are those of the \
                 directory that was indexed last."
                    .to_string(),
            ),
            Origin::Nothing => Some(
                "This directory has no index yet. Name a model file of GGUF, and the prefixes \
                 its authors ask for, to make one."
                    .to_string(),
            ),
        }
    }
}

impl Indexing {
    /// The inputs of a directory, and where its model is from: what
    /// its index has, or what a new index gets, which is the model
    /// that the installer wrote into the settings if its file is
    /// there, and otherwise the one of the directory that was indexed
    /// last, if its file is. Either comes with its projector, where
    /// it has one whose file is there.
    pub fn of(dir: &Path, installed: Option<&Model>, last: Option<&Model>) -> (Indexing, Origin) {
        let path = index::index_path(dir);
        let config = Index::open(&path)
            .ok()
            .and_then(|i| index::state(&i.root().sections, &path).ok())
            .map(|(c, _)| c);
        if let Some(c) = config {
            let inputs = Indexing {
                projector: c.projector,
                speech_model: c.speech_model,
                model: c.model,
                document_prefix: one_line(&c.document_prefix),
                query_prefix: one_line(&c.query_prefix),
                lines: c.limits.lines.to_string(),
                bytes: c.limits.bytes.to_string(),
                store: c.store,
                groups: c.groups,
                integers: c.integers,
            };
            return (inputs, Origin::Index);
        }
        // the engine of the tests is named, and has no file
        let there = |m: &&Model| {
            m.file.is_file()
                || (cfg!(feature = "fake-embedder")
                    && m.file.to_string_lossy().starts_with("fake:"))
        };
        let (model, origin) = match (installed.filter(there), last.filter(there)) {
            (Some(m), _) => (
                Some(m),
                Origin::Installed {
                    name: m.name.clone(),
                    card: m.card,
                    pictures: !m.projector.is_empty(),
                },
            ),
            (None, Some(m)) => (Some(m), Origin::Last),
            (None, None) => (None, Origin::Nothing),
        };
        let of = |text: fn(&Model) -> String| model.map(text).unwrap_or_default();
        let inputs = Indexing {
            model: of(|m| m.file.to_string_lossy().into_owned()),
            document_prefix: of(|m| one_line(&m.document_prefix)),
            query_prefix: of(|m| one_line(&m.query_prefix)),
            // a projector whose file is gone is not offered: a run
            // with it would fail before it made the index
            projector: Some(of(|m| m.projector.clone()))
                .filter(|p| Path::new(p).is_file())
                .unwrap_or_default(),
            // nor is a model of speech whose file is gone, and none
            // is offered by an executable that hears nothing
            // it is of no model of texts: the one of the directory
            // that was indexed last is offered beside the model of
            // the installer too
            speech_model: model
                .into_iter()
                .chain(last)
                .map(|m| m.speech_model.clone())
                .find(|s| hears() && (Path::new(s).is_file() || fake_speech(s)))
                .unwrap_or_default(),
            store: true,
            groups: true,
            ..Default::default()
        };
        (inputs, origin)
    }

    /// The model and the prefixes of these inputs, as the settings
    /// keep those of the directory that was indexed last.
    pub fn model(&self) -> Model {
        Model {
            file: PathBuf::from(self.model.trim()),
            document_prefix: prefix(&self.document_prefix),
            query_prefix: prefix(&self.query_prefix),
            projector: self.projector(),
            speech_model: self.speech_model(),
            ..Model::default()
        }
    }

    /// The model of speech that the input names, as it is written,
    /// for the reason `projector` has. Blanks alone are none.
    pub fn speech_model(&self) -> String {
        match self.speech_model.trim().is_empty() {
            true => String::new(),
            false => self.speech_model.clone(),
        }
    }

    /// The projector that the input names: its text as it is
    /// written, since the name that an index has or a dialog gave
    /// may begin or end with a space, and a name that is taken
    /// without it may be that of another file. Blanks alone are no
    /// projector.
    pub fn projector(&self) -> String {
        match self.projector.trim().is_empty() {
            true => String::new(),
            false => self.projector.clone(),
        }
    }

    fn options(&self, device: Option<&str>) -> Result<index::Options, Error> {
        let number = |text: &str, what: &str| match text.trim() {
            "" => Ok(None),
            n => n
                .parse::<usize>()
                .map(Some)
                .map_err(|_| Error::Usage(format!("{n:?} is no number of {what}"))),
        };
        Ok(index::Options {
            model: Some(self.model.trim().to_string()).filter(|m| !m.is_empty()),
            // the input is all that is asked: an empty one is a model
            // without a projector, whatever the index had
            projector: Some(self.projector()),
            // the input is all that is asked here too: an empty one
            // is an index that hears nothing, whatever it had. An
            // executable without the engine of speech has no input,
            // and leaves an index the model it has
            speech_model: hears().then(|| self.speech_model()),
            document_prefix: Some(prefix(&self.document_prefix)),
            query_prefix: Some(prefix(&self.query_prefix)),
            lines: number(&self.lines, "lines")?,
            bytes: number(&self.bytes, "bytes")?,
            store: Some(self.store),
            groups: Some(self.groups),
            integers: Some(self.integers),
            engine: engine_on(device),
            stop: None,
        })
    }
}

/// What a run of the index is told to end by: it is set, and the run
/// ends before its next part.
pub type Stop = std::sync::Arc<std::sync::atomic::AtomicBool>;

/// A number of things with their name, which has an `s` for any
/// number but one: `1 file`, `3 files`.
pub fn counted(n: u64, what: &str) -> String {
    match n {
        1 => format!("1 {what}"),
        n => format!("{n} {what}s"),
    }
}

/// A number of bytes as a person reads it: `512 bytes`, `1.4 MB`.
pub fn size(bytes: u64) -> String {
    match bytes {
        b if b < 1000 => counted(b, "byte"),
        b if b < 1_000_000 => format!("{:.1} kB", b as f64 / 1e3),
        b if b < 1_000_000_000 => format!("{:.1} MB", b as f64 / 1e6),
        b => format!("{:.1} GB", b as f64 / 1e9),
    }
}

/// The day and the minute of a time in seconds since 1970, in UTC:
/// `2026-12-14 at 21:05 UTC`. The window has no library of the
/// calendar and does not ask the system for its zone.
pub fn day(seconds: u64) -> String {
    let (days, rest) = (seconds / 86400, seconds % 86400);
    // the days since 1970-03-01 of a year that begins in March, in
    // eras of 400 years
    let z = days as i64 + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} at {:02}:{:02} UTC",
        rest / 3600,
        rest % 3600 / 60
    )
}

/// What a run of the index did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ran {
    /// What the engine says of the run.
    pub summary: index::Summary,
    /// When the run ended, in seconds since 1970.
    pub ended: u64,
}

impl Ran {
    /// What the run did, as sentences for a person: when it ended,
    /// what the index has, what had changed, the pages of the PDF
    /// files that the index has not, and how many files could not be
    /// read, which `unread` names.
    pub fn sentences(&self) -> Vec<String> {
        let s = &self.summary;
        let when = day(self.ended);
        let mut said = vec![match s.stopped {
            true => format!(
                "The run was stopped on {when}: the index is what it had published by then."
            ),
            false => format!("The index is as the directory was on {when}."),
        }];
        said.push(format!(
            "It has {} of {}, in {}.",
            counted(s.records, "passage"),
            counted(s.files, "file"),
            size(s.bytes)
        ));
        said.push(match (s.added, s.changed, s.removed) {
            (0, 0, 0) if !s.rebuilt => "No file had changed since the run before.".to_string(),
            (new, 0, 0) if s.unchanged == 0 => format!(
                "{} {} new.",
                counted(new, "file"),
                if new == 1 { "was" } else { "were" }
            ),
            _ => format!(
                "{} {} new, {} had changed and {} {} gone; {} {} as the index had {}.",
                counted(s.added, "file"),
                if s.added == 1 { "was" } else { "were" },
                s.changed,
                s.removed,
                if s.removed == 1 { "was" } else { "were" },
                s.unchanged,
                if s.unchanged == 1 { "was" } else { "were" },
                if s.unchanged == 1 { "it" } else { "them" },
            ),
        });
        if s.embedded > 0 {
            said.push(format!(
                "The model embedded {}.",
                counted(s.embedded, "passage")
            ));
        }
        if s.rebuilt {
            said.push(
                "The index was made anew, since the model or an option was another.".to_string(),
            );
        }
        if s.images_skipped > 0 {
            said.push(format!(
                "{} Name one in the field of the projector over this, and run again.",
                pictures_left_out(s.images_skipped)
            ));
        }
        if s.transcribed_ms > 0 {
            said.push(format!(
                "The model of speech heard {} of recordings and videos.",
                clock(s.transcribed_ms)
            ));
        }
        if s.speech_skipped > 0 {
            said.push(format!(
                "{} {}",
                recordings_left_out(s.speech_skipped),
                match hears() {
                    true =>
                        "Name one in the field of the model of speech over this, and run again.",
                    false => "This aildb-desktop was built without the engine of speech.",
                }
            ));
        }
        if s.passed_over > 0 {
            said.push(format!(
                "{} gave no passage: a link, a file that is no text, or one with nothing but \
                 blank lines.",
                counted(s.passed_over, "name")
            ));
        }
        for p in &s.partial {
            said.push(format!(
                "Of {} the index has not {}, which could not be read; its other pages are \
                 searched.",
                p.path,
                pages(&p.pages)
            ));
        }
        if !s.skipped.is_empty() {
            said.push(could_not_be_read(s.skipped.len()));
        }
        said
    }

    /// The files of the index of which a reader could read nothing,
    /// whichever run read them, each as a line: its path and why. A
    /// picture that the engine could not read is one of them, and a
    /// picture that a model without a projector leaves out is none.
    /// They follow the last of the sentences.
    pub fn unread(&self) -> Vec<String> {
        self.summary
            .skipped
            .iter()
            .map(|s| format!("{}: {}", s.path, s.reason))
            .collect()
    }
}

impl Ran {
    /// The tracks of recordings and videos that have records and
    /// were not read whole, whichever run read them, each as a line:
    /// its path, the track and why. They follow the files that could
    /// not be read, under a sentence of their own (`not_read_whole`).
    pub fn incomplete(&self) -> Vec<String> {
        self.summary
            .incomplete
            .iter()
            .map(|i| track_line(&i.path, &i.track, &i.reason))
            .collect()
    }
}

/// The index of a directory made or refreshed, with the engine on
/// `device`, or on the one llama.cpp chooses; what the run did. A
/// run that `stop` ended leaves the index as it published it last.
pub fn index(
    dir: &Path,
    asked: &Indexing,
    device: Option<&str>,
    stop: &Stop,
    progress: &mut dyn FnMut(Progress),
) -> Result<Ran, String> {
    let mut run = || -> Result<Ran, Error> {
        let mut options = asked.options(device)?;
        options.stop = Some(stop.clone());
        let summary = index::run(dir, &options, progress)?;
        let ended = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        Ok(Ran { summary, ended })
    };
    run().map_err(said)
}

/// Why the engine of this executable does not compute on a device
/// that was chosen, by its name: it is none of those the engine
/// lists, as the card of an installation that another variant took
/// the place of. Nothing for a device that the engine takes, by the
/// rule of the engine itself: a name of its list in either case,
/// `cpu`, or a kind for the first device of it. Nothing either where
/// the engine does not list its devices: it then says so itself.
pub fn unavailable(device: &str) -> Option<String> {
    absent(device, &embed::devices().ok()?)
}

/// `unavailable` among the devices that an engine lists.
pub fn absent(device: &str, listed: &[embed::Device]) -> Option<String> {
    let taken = device == "cpu"
        || listed.iter().any(|d| {
            d.name.eq_ignore_ascii_case(device) || (d.kind != "unknown" && d.kind == device)
        });
    if taken {
        return None;
    }
    let names: Vec<&str> = listed.iter().map(|d| d.name.as_str()).collect();
    Some(format!(
        "{device}, the device that was chosen, is not one that this program computes on: it \
         has {}. The engine chooses the device until another is chosen in Index.",
        match names.is_empty() {
            true => "the processor alone".to_string(),
            false => names.join(", "),
        }
    ))
}

/// A device the engine of this executable computes on, as the Index
/// view offers it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    /// What the engine is given: nothing for the choice of
    /// llama.cpp, and otherwise the name of the device.
    pub name: Option<String>,
    /// What the list shows.
    pub label: String,
}

impl std::fmt::Display for Device {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

/// The devices the Index view offers: the choice of llama.cpp, the
/// processor, and each device that `aildb devices` lists. An engine
/// that lists none, as the one of the tests, leaves the first two.
pub fn devices() -> Vec<Device> {
    let mut all = vec![
        Device {
            name: None,
            label: "Chosen by the engine".to_string(),
        },
        Device {
            name: Some("cpu".to_string()),
            label: "The processor".to_string(),
        },
    ];
    for d in embed::devices().unwrap_or_default() {
        if d.kind == "cpu" {
            continue;
        }
        let memory = match d.memory {
            0 => String::new(),
            m => format!(", {} of memory", size(m)),
        };
        all.push(Device {
            label: format!("{}: {} ({}{memory})", d.name, d.description, d.backend),
            name: Some(d.name),
        });
    }
    all
}

/// The file of a target: the index of a directory, or the file.
pub fn file_of(target: &Path) -> PathBuf {
    match target.is_dir() {
        true => index::index_path(target),
        false => target.to_path_buf(),
    }
}

/// What the browser shows of a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Browsed {
    /// What `aildb check` says, a name and a value each.
    pub report: Vec<(String, String)>,
    /// The records of one page, of those that were not taken out.
    pub records: Vec<Row>,
    /// How many records are before those, and how many there are.
    pub first: usize,
    pub total: usize,
}

/// The records of a page of the browser.
pub const BROWSED: usize = 200;

/// The file checked whole, as `aildb check` does it, and its first
/// records.
pub fn browse(path: &Path) -> Result<Browsed, String> {
    page(path, 0, true)
}

/// The page of the records of a file that starts after `first`
/// records, or the last page if there are not so many. With `check`
/// the file is checked whole first; without it the report is empty.
pub fn page(path: &Path, first: usize, check: bool) -> Result<Browsed, String> {
    let run = || -> Result<Browsed, Error> {
        let index = Index::open(path)?;
        let total = usize::try_from(index.root().live()).unwrap_or(usize::MAX);
        let first = first.min(total.saturating_sub(1)) / BROWSED * BROWSED;
        let mut report = Vec::new();
        if check {
            report = checked(&index, path)?;
        }
        let mut records = Vec::new();
        let files = Files::of(&index);
        let mut before = 0;
        'all: for s in index.segments() {
            let all = index.records(s)?;
            let data = index.data(s)?;
            for (a, n) in s.live_ranges() {
                let (a, n) = (a as usize, n as usize);
                // the runs before the page are passed without a read
                if before + n <= first {
                    before += n;
                    continue;
                }
                for i in a + (first.saturating_sub(before))..a + n {
                    if records.len() == BROWSED {
                        break 'all;
                    }
                    let record = all.get(i)?;
                    let bytes = match &data {
                        Some(d) => Some(d.get(i)?),
                        None => None,
                    };
                    let rank = first + records.len() + 1;
                    records.push(row(&record, bytes, rank, 0.0, &files));
                }
                before += n;
            }
        }
        Ok(Browsed {
            report,
            records,
            first,
            total,
        })
    };
    run().map_err(said)
}

/// What `aildb check` says of a file, a name and a value each, in
/// words for a reader who does not know the format; for the index of
/// a directory, its model and its prefixes first.
fn checked(index: &Index, path: &Path) -> Result<Vec<(String, String)>, Error> {
    let r = index.verify()?;
    let config = index::state(&index.root().sections, path)
        .ok()
        .map(|(c, _)| c);
    let mut report: Vec<(&str, String)> = Vec::new();
    let quoted = |prefix: &str| match prefix.is_empty() {
        true => "none".to_string(),
        false => format!("{prefix:?}"),
    };
    if let Some(c) = &config {
        report.push(("Model", c.model.clone()));
        report.push(("Before a document", quoted(&c.document_prefix)));
        report.push(("Before a question", quoted(&c.query_prefix)));
        report.push((
            "A passage",
            format!(
                "{} lines or {} bytes at the most",
                c.limits.lines, c.limits.bytes
            ),
        ));
    }
    report.push((
        "Numbers of a vector",
        format!("{} (the dimension)", r.dimension),
    ));
    report.push((
        "Scores",
        match r.measure {
            "l2" => "distance: lower is nearer",
            "dot" => "product: higher is nearer",
            _ => "cosine similarity: higher is nearer",
        }
        .to_string(),
    ));
    report.push(("Records", r.records.to_string()));
    report.push(("Records taken out", r.removed.to_string()));
    report.push(("Parts written apart", format!("{} (segments)", r.segments)));
    report.push((
        "Groups for a faster search",
        match (r.groups, &config) {
            (0, Some(c)) if c.groups => format!(
                "none: a part is cut into groups from {} records on, and no part of this \
                 index has so many",
                index::GROUPED
            ),
            (0, _) => "none".to_string(),
            (n, _) => n.to_string(),
        },
    ));
    report.push((
        "Parts with 8-bit vectors",
        format!("{} of {}", r.integers, r.segments),
    ));
    report.push(("Times it was published", r.sequence.to_string()));
    report.push(("Size", format!("{} ({} bytes)", size(r.bytes), r.bytes)));
    if r.tail > 0 {
        report.push((
            "Bytes after the index",
            format!(
                "{} (an interrupted write; the next one takes them away)",
                r.tail
            ),
        ));
    }
    Ok(report
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect())
}

/// What the window asks of `aildb build`.
#[derive(Clone, Debug, PartialEq)]
pub struct Building {
    pub out: String,
    pub records: String,
    pub vectors: String,
    pub dimension: String,
    pub measure: &'static str,
    pub integers: bool,
    pub groups: bool,
}

impl Default for Building {
    fn default() -> Building {
        Building {
            out: String::new(),
            records: String::new(),
            vectors: String::new(),
            dimension: String::new(),
            measure: "cosine",
            integers: false,
            groups: false,
        }
    }
}

pub const MEASURES: [&str; 3] = ["cosine", "l2", "dot"];

/// An index built from a file of records; what was written.
pub fn build(asked: &Building) -> Result<String, String> {
    let run = || -> Result<String, Error> {
        if asked.out.trim().is_empty() || asked.records.trim().is_empty() {
            return Err(Error::Usage(
                "a build needs the file of the records and the file to write".into(),
            ));
        }
        let dimension = match asked.dimension.trim() {
            "" => None,
            d => Some(
                d.parse::<u32>()
                    .map_err(|_| Error::Usage(format!("{d:?} is no dimension")))?,
            ),
        };
        let vectors = Some(asked.vectors.trim())
            .filter(|v| !v.is_empty())
            .map(PathBuf::from);
        let built = build_index(
            Path::new(asked.out.trim()),
            &Input {
                records: Path::new(asked.records.trim()),
                vectors: vectors.as_deref(),
                dimension,
                measure: Measure::from_name(asked.measure).unwrap_or(Measure::Cosine),
                integers: asked.integers,
                groups: asked.groups.then_some(0),
            },
        )?;
        Ok(format!(
            "{} records of the dimension {} in {} bytes",
            built.records, built.dimension, built.bytes
        ))
    };
    run().map_err(said)
}

/// The command `aildb`, whose `mcp` is the server: the executable of
/// that name beside this one, if one is there, as in a directory both
/// were unpacked into, and otherwise the name alone, which a client
/// then looks for where it looks for commands.
pub fn engine() -> PathBuf {
    let name = format!("aildb{}", std::env::consts::EXE_SUFFIX);
    let beside = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)));
    match beside {
        Some(path) if path.is_file() => path,
        _ => PathBuf::from("aildb"),
    }
}

/// Whether a file named `name` is in a directory of `path`, the
/// value of the variable `PATH`: where a client looks for a command.
pub fn on_path(name: &str, path: &std::ffi::OsStr) -> bool {
    std::env::split_paths(path).any(|dir| !dir.as_os_str().is_empty() && dir.join(name).is_file())
}

/// Whether a client finds the command that `export` names: a path,
/// which `engine` gives when the executable is beside this one, or
/// the name `aildb` in a directory of `PATH`.
pub fn engine_found(engine: &Path) -> bool {
    engine.is_absolute()
        || on_path(
            &format!("aildb{}", std::env::consts::EXE_SUFFIX),
            &std::env::var_os("PATH").unwrap_or_default(),
        )
}

/// The command of the system that opens a file with the program a
/// person chose for its kind. None of them takes a line of the file:
/// the file is opened, and the window says the line.
pub fn opener(file: &Path) -> std::process::Command {
    let program = if cfg!(windows) {
        // not `cmd /C start`, which reads a path as a command line
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut command = std::process::Command::new(program);
    command.arg(file);
    command
}

/// The file of a record of the index of a directory, opened by the
/// system. It is started and not waited for.
pub fn open_file(dir: &Path, row: &Row) -> Result<(), String> {
    let Some(path) = row.path() else {
        return Err("this record names no file".to_string());
    };
    let file = dir.join(path);
    if !file.is_file() {
        return Err(format!("{} is not there any more", file.display()));
    }
    opener(&file)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|e| format!("cannot open {}: {e}", file.display()))
}

/// A path as one argument of a command line that is typed: as it is
/// where no character of it means something to a shell, and in
/// single quotes otherwise, in which a shell of POSIX and PowerShell
/// both take every character for itself but the quote. A quote is
/// written as each of them reads one there: for a shell of POSIX
/// outside the quotes, and for PowerShell, which is the shell of
/// the line on Windows, twice. Double quotes would not do there: in
/// them PowerShell puts the value of a variable in the place of
/// `$name`.
pub fn shell_argument(text: &str, windows: bool) -> String {
    let plain = |c: char| {
        c.is_ascii_alphanumeric()
            || "_-.:/".contains(c)
            || if windows {
                "\\~".contains(c)
            } else {
                "@%+=,".contains(c)
            }
    };
    if !text.is_empty() && text.chars().all(plain) {
        text.to_string()
    } else if windows {
        format!("'{}'", text.replace('\'', "''"))
    } else {
        format!("'{}'", text.replace('\'', "'\\''"))
    }
}

/// How the MCP server of a target is added to a client: a title and
/// the text to copy, for each client.
pub fn export(target: &Path, executable: &Path) -> Vec<(&'static str, String)> {
    let exe = executable.display().to_string();
    let path = target.display().to_string();
    let flag = if target.is_dir() { "-d" } else { "-s" };
    let quoted = |s: &str| serde_json::Value::from(s).to_string();
    vec![
        (
            // a line for a shell, which is not read as JSON is
            "Claude Code",
            format!(
                "claude mcp add aildb -- {} mcp {flag} {}",
                shell_argument(&exe, cfg!(windows)),
                shell_argument(&path, cfg!(windows))
            ),
        ),
        (
            "Codex (~/.codex/config.toml)",
            format!(
                "[mcp_servers.aildb]\ncommand = {}\nargs = [\"mcp\", \"{flag}\", {}]",
                quoted(&exe),
                quoted(&path)
            ),
        ),
        (
            "JSON (mcpServers)",
            format!(
                "{:#}",
                serde_json::json!({
                    "mcpServers": {
                        "aildb": {"command": exe, "args": ["mcp", flag, path]}
                    }
                })
            ),
        ),
    ]
}
