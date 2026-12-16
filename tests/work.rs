//! What the window writes of a record, of a run and of a number, and
//! what it looks for on the machine: the functions of `work` that
//! need no index.

use std::path::Path;

use aildb::index::{Partial, Summary};
use aildb_desktop::work::{self, Asked, Found, Ran, Row};

fn row(name: &str, fields: &[(&str, &str)], text: Option<&str>) -> Row {
    Row {
        rank: 1,
        score: 0.5,
        name: name.to_string(),
        fields: fields
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        text: text.map(str::to_string),
        source: None,
        version: String::new(),
    }
}

/// A record of the index of a directory of these fields, which are
/// in the order of their names: a field that says a number is an
/// integer, as the library writes it, and the source is what the
/// library makes of them.
fn filed(name: &str, fields: &[(&str, &str)], text: Option<&str>) -> Row {
    use aildb::format::record::{RecordRef, ValueRef};
    let record = RecordRef {
        name,
        fields: fields
            .iter()
            .map(|(k, v)| match v.parse::<i64>() {
                Ok(n) => (*k, ValueRef::Integer(n)),
                Err(_) => (*k, ValueRef::Text(v)),
            })
            .collect(),
    };
    let source = aildb::index::source::of(&record);
    assert!(source.is_some(), "{name} is no record of a file");
    Row {
        source,
        ..row(name, fields, text)
    }
}

/// A record of the index of a directory, with its fields in the
/// order the file of an index has them, which is that of their names.
fn passage(path: &str, start: &str, end: &str, language: &str, text: &str) -> Row {
    filed(
        &format!("{path}:{start}-{end}"),
        &[
            ("end", end),
            ("language", language),
            ("path", path),
            ("start", start),
        ],
        Some(text),
    )
}

#[test]
fn a_record_by_its_file_and_its_place() {
    let code = passage("src/tools.rs", "12", "40", "rust", "fn hammer() {}\n");
    assert_eq!(code.title(), "src/tools.rs");
    assert_eq!(code.path(), Some("src/tools.rs"));
    assert_eq!(code.place().as_deref(), Some("lines 12\u{2013}40"));
    // the place and the language, and nothing that the title has
    assert_eq!(code.tags(), ["lines 12\u{2013}40", "rust"]);
    assert_eq!(
        code.excerpt(),
        "src/tools.rs, lines 12\u{2013}40\n\nfn hammer() {}\n"
    );

    let line = passage("a.txt", "3", "3", "text", "one line\n");
    assert_eq!(line.tags(), ["line 3", "text"]);
    let page = passage("manual.pdf", "7", "7", "pdf", "the seventh page");
    assert_eq!(page.tags(), ["page 7", "pdf"]);
    assert_eq!(page.excerpt(), "manual.pdf, page 7\n\nthe seventh page\n");

    // a record of any other index is its name and its fields
    let other = row("east", &[("colour", "red"), ("id", "east")], None);
    assert_eq!(
        (other.title(), other.path(), other.place()),
        ("east", None, None)
    );
    assert_eq!(other.tags(), ["colour: red"]);
    assert_eq!(other.excerpt(), "east\n");
    // one that only has a field named path is no passage of a file
    let named = row("x", &[("path", "somewhere")], None);
    assert_eq!((named.title(), named.path()), ("x", None));
}

#[test]
fn the_lines_of_prose_are_joined_and_those_of_code_are_not() {
    let text = "A paragraph that its file wrapped at a width of its own,\n\
                and that goes on in the line after, as long as the first,\n\
                to its end.\n\n\
                # A heading that is long enough to be taken for a wrapped line\n\
                The text after a heading is a paragraph of its own and goes\n\
                on too.\n\n\
                - a first item that is long enough for its file to have wrapped\n  \
                it into a second line\n\
                - a second item\n\n\
                ```\nlet a_long_name_for_a_value = some_function(with, its, arguments);\nlet b = 2;\n```\n\
                After the fence.\n\n\
                | a column that is wide enough to be long | b |\n| 1 | 2 |\n\n\
                apples\noranges\npears\n";
    let (shown, prose) = passage("notes.md", "1", "20", "markdown", text)
        .shown()
        .unwrap();
    assert!(prose);
    assert_eq!(
        shown,
        "A paragraph that its file wrapped at a width of its own, \
         and that goes on in the line after, as long as the first, \
         to its end.\n\n\
         # A heading that is long enough to be taken for a wrapped line\n\
         The text after a heading is a paragraph of its own and goes \
         on too.\n\n\
         - a first item that is long enough for its file to have wrapped \
         it into a second line\n\
         - a second item\n\n\
         ```\nlet a_long_name_for_a_value = some_function(with, its, arguments);\nlet b = 2;\n```\n\
         After the fence.\n\n\
         | a column that is wide enough to be long | b |\n| 1 | 2 |\n\n\
         apples\noranges\npears"
    );
    // the page of a PDF file is prose too, and short lines stay lines
    let page = "the first line of a page, which the reader of the file cut\nhere\nand a title\n";
    let (shown, prose) = passage("m.pdf", "1", "1", "pdf", page).shown().unwrap();
    assert_eq!(
        (shown.as_str(), prose),
        (
            "the first line of a page, which the reader of the file cut here\nand a title",
            true
        )
    );
    // code is shown as it is, as is the text of a record that is of
    // no file
    let code = "fn a() {\n    b();\n}\n";
    assert_eq!(
        passage("a.rs", "1", "3", "rust", code).shown().unwrap(),
        (code.to_string(), false)
    );
    let other = row("east", &[("language", "text")], Some("one\ntwo\n"));
    assert_eq!(other.shown().unwrap(), ("one\ntwo\n".to_string(), false));
    assert_eq!(row("east", &[], None).shown(), None);
}

#[test]
fn numbers_as_a_person_reads_them() {
    assert_eq!(work::counted(0, "file"), "0 files");
    assert_eq!(work::counted(1, "file"), "1 file");
    assert_eq!(work::counted(2, "file"), "2 files");
    assert_eq!(work::size(1), "1 byte");
    assert_eq!(work::size(999), "999 bytes");
    assert_eq!(work::size(1500), "1.5 kB");
    assert_eq!(work::size(84_106_624), "84.1 MB");
    assert_eq!(work::size(4_294_967_296), "4.3 GB");
    assert_eq!(work::pages(&[]), "no page");
    assert_eq!(work::pages(&[2]), "page 2");
    assert_eq!(work::pages(&[2, 4]), "pages 2 and 4");
    assert_eq!(work::pages(&[2, 4, 7]), "pages 2, 4 and 7");
    // days that a calendar gives: the first, one of a leap year and
    // its last, and the day this was written
    assert_eq!(work::day(0), "1970-01-01 at 00:00 UTC");
    assert_eq!(work::day(951_782_400), "2000-02-29 at 00:00 UTC");
    assert_eq!(work::day(978_307_199), "2000-12-31 at 23:59 UTC");
    assert_eq!(work::day(1_797_282_300), "2026-12-14 at 21:05 UTC");
}

#[test]
fn a_run_in_sentences() {
    let ran = Ran {
        summary: Summary {
            files: 3,
            records: 41,
            added: 1,
            changed: 2,
            removed: 1,
            unchanged: 1,
            embedded: 17,
            passed_over: 1,
            bytes: 1_250_000,
            partial: vec![Partial {
                path: "manual.pdf".to_string(),
                pages: vec![2, 4],
            }],
            ..Summary::default()
        },
        ended: 1_797_282_300,
    };
    assert_eq!(
        ran.sentences(),
        [
            "The index is as the directory was on 2026-12-14 at 21:05 UTC.",
            "It has 41 passages of 3 files, in 1.2 MB.",
            "1 file was new, 2 had changed and 1 was gone; 1 was as the index had it.",
            "The model embedded 17 passages.",
            "1 name gave no passage: a link, a file that is no text, or one with nothing but \
             blank lines.",
            "Of manual.pdf the index has not pages 2 and 4, which could not be read; its other \
             pages are searched.",
        ]
    );
    let again = Ran {
        summary: Summary {
            files: 3,
            records: 41,
            unchanged: 3,
            bytes: 1_250_000,
            stopped: true,
            ..Summary::default()
        },
        ended: 0,
    };
    assert_eq!(
        again.sentences(),
        [
            "The run was stopped on 1970-01-01 at 00:00 UTC: the index is what it had published \
             by then.",
            "It has 41 passages of 3 files, in 1.2 MB.",
            "No file had changed since the run before.",
        ]
    );
    let anew = Ran {
        summary: Summary {
            files: 2,
            records: 2,
            added: 2,
            embedded: 2,
            rebuilt: true,
            ..Summary::default()
        },
        ended: 0,
    };
    assert!(anew.sentences().contains(
        &"The index was made anew, since the model or an option was another.".to_string()
    ));
}

#[test]
fn what_is_asked_beside_the_words() {
    let mut asked = Asked {
        query: "zebra".to_string(),
        ..Asked::default()
    };
    assert!(asked.set().is_empty());
    asked.limit = " 5 ".to_string();
    assert_eq!(asked.set(), [("Results", "top 5".to_string())]);
    asked.filters = "language=rust".to_string();
    asked.recall = "0.9".to_string();
    asked.least = "0.6".to_string();
    asked.stale = true;
    let names: Vec<&str> = asked.set().iter().map(|(name, _)| *name).collect();
    assert_eq!(
        names,
        ["Filter", "Results", "Recall", "Least score", "No refresh"]
    );
    assert_eq!(asked.set()[3].1, "at least 0.6");
    // cleared, the words stay
    asked.clear();
    assert_eq!(
        asked,
        Asked {
            query: "zebra".to_string(),
            ..Asked::default()
        }
    );
}

#[test]
fn the_pages_of_a_file_that_were_not_read() {
    let found = Found {
        partial: vec![("manual.pdf".to_string(), vec![2])],
        ..Found::default()
    };
    let hit = passage("manual.pdf", "3", "3", "pdf", "the third page");
    assert_eq!(found.unread(&hit), Some(&[2][..]));
    let other = passage("notes.md", "1", "4", "markdown", "notes");
    assert_eq!(found.unread(&other), None);
    assert_eq!(found.unread(&row("manual.pdf", &[], None)), None);
    // a score is read by the measure of the index
    let line = |measure: &str| {
        Found {
            measure: measure.to_string(),
            ..Found::default()
        }
        .score_line()
    };
    assert!(line("cosine").contains("cosine similarity") && line("cosine").contains("higher"));
    assert!(line("l2").contains("distance") && line("l2").contains("lower"));
    assert!(line("dot").contains("product"));
    assert!(line("l2").ends_with("is no probability."));
}

#[test]
fn the_command_a_client_looks_for() {
    let top = tempfile::tempdir().unwrap();
    let (empty, with) = (top.path().join("empty"), top.path().join("with"));
    std::fs::create_dir_all(&empty).unwrap();
    std::fs::create_dir_all(&with).unwrap();
    std::fs::write(with.join("aildb"), b"").unwrap();
    let path = |dirs: &[&Path]| std::env::join_paths(dirs).unwrap();
    assert!(!work::on_path("aildb", &path(&[&empty])));
    assert!(work::on_path("aildb", &path(&[&empty, &with])));
    // a directory of that name is no command, and an empty entry of
    // the variable is no directory
    std::fs::create_dir_all(empty.join("aildb")).unwrap();
    assert!(!work::on_path("aildb", &path(&[&empty])));
    assert!(!work::on_path("aildb", std::ffi::OsStr::new("")));
    // a path names the command itself
    assert!(work::engine_found(&with.join("aildb")));
}

#[test]
fn the_program_that_opens_a_file() {
    let command = work::opener(Path::new("/data/a file.txt"));
    let program = if cfg!(windows) {
        "explorer.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    assert_eq!(command.get_program(), program);
    // the path is one argument, as it is
    let args: Vec<_> = command.get_args().collect();
    assert_eq!(args, [std::ffi::OsStr::new("/data/a file.txt")]);
    // a record that names no file, and one whose file is gone, open
    // nothing
    let dir = tempfile::tempdir().unwrap();
    assert!(
        work::open_file(dir.path(), &row("east", &[], None))
            .unwrap_err()
            .contains("names no file")
    );
    let gone = passage("gone.txt", "1", "1", "text", "x");
    assert!(
        work::open_file(dir.path(), &gone)
            .unwrap_err()
            .contains("is not there any more")
    );
}

#[test]
fn the_devices_that_are_offered() {
    let devices = work::devices();
    // the choice of the engine and the processor, whatever the
    // executable computes on
    assert_eq!(devices[0].name, None);
    assert_eq!(devices[0].to_string(), "Chosen by the engine");
    assert_eq!(devices[1].name.as_deref(), Some("cpu"));
    // and no device twice
    for (i, d) in devices.iter().enumerate() {
        assert!(
            devices[..i].iter().all(|other| other.name != d.name),
            "{devices:?}"
        );
    }
}

#[test]
fn a_prefix_is_one_line_in_its_input() {
    // what Qwen3-Embedding asks before a query has a line feed
    let asked = "Instruct: Given a web search query, retrieve relevant passages that answer the query\nQuery:";
    let text = work::one_line(asked);
    assert_eq!(
        text,
        "Instruct: Given a web search query, retrieve relevant passages that answer the query\\nQuery:"
    );
    assert!(!text.chars().any(char::is_control));
    assert_eq!(work::prefix(&text), asked);
    // a prefix without one is written as it is
    assert_eq!(work::one_line("search_query: "), "search_query: ");
    assert_eq!(work::prefix("search_query: "), "search_query: ");
    // every prefix comes back from its text, a backslash before an
    // `n` too
    for p in [
        "",
        "a\\nb",
        "a\\\\nb",
        "\\",
        "tab\there\r\n",
        "c:\\new\n",
        "\\\\",
    ] {
        let text = work::one_line(p);
        assert!(!text.chars().any(char::is_control), "{text:?}");
        assert_eq!(work::prefix(&text), p, "{text:?}");
    }
    // and a text is read as far as it is typed: a backslash that
    // nothing follows yet, or that no letter of these follows, is
    // itself
    assert_eq!(work::prefix("a\\"), "a\\");
    assert_eq!(work::prefix("a\\q"), "a\\q");
    assert_eq!(work::prefix("a\\nb\\tc\\rd\\\\e"), "a\nb\tc\rd\\e");
}

#[test]
fn a_device_that_the_engine_has_not() {
    let listed = |name: &str, kind: &'static str| aildb::embed::Device {
        name: name.to_string(),
        kind,
        backend: String::new(),
        description: String::new(),
        memory: 0,
        memory_free: 0,
    };
    // the build for the processor, which an installation left where
    // the one of Vulkan was
    let processor = [listed("CPU", "cpu")];
    let why = work::absent("Vulkan0", &processor).unwrap();
    assert!(
        why.starts_with("Vulkan0, the device that was chosen, is not one")
            && why.contains("it has CPU."),
        "{why}"
    );
    let why = work::absent("Vulkan0", &[]).unwrap();
    assert!(why.contains("it has the processor alone."), "{why}");
    // what the engine takes stays: a name in either case, the
    // processor also where it is not listed, a kind
    let card = [listed("CPU", "cpu"), listed("Vulkan0", "gpu")];
    for taken in ["Vulkan0", "vulkan0", "cpu", "CPU", "gpu"] {
        assert_eq!(work::absent(taken, &card), None, "{taken}");
    }
    assert_eq!(work::absent("cpu", &[]), None);
    assert!(work::absent("igpu", &card).is_some());
    assert!(work::absent("unknown", &[listed("X", "unknown")]).is_some());
    // and of the engine of this executable, whatever it computes on
    assert_eq!(work::unavailable("cpu"), None);
    for d in work::devices().iter().filter_map(|d| d.name.as_deref()) {
        assert_eq!(work::unavailable(d), None, "{d}");
    }
}

#[test]
fn the_preview_of_a_record_is_chosen_by_its_source() {
    use work::Kind;
    let text = passage("src/tools.rs", "12", "40", "rust", "fn hammer() {}\n");
    assert_eq!(text.kind(), Kind::Text);
    let page = passage("manual.pdf", "3", "3", "pdf", "the pump\n");
    assert_eq!(
        (page.kind(), page.place().unwrap()),
        (Kind::Text, "page 3".into())
    );

    let cells = filed(
        "prices.xlsx:Prices!A2:F40",
        &[
            ("cells", "A2:F40"),
            ("end", "40"),
            ("language", "xlsx"),
            ("path", "prices.xlsx"),
            ("sheet", "Prices"),
            ("start", "2"),
        ],
        Some("Fruit | Price\nApple | 1.5\n"),
    );
    assert_eq!(cells.kind(), Kind::Cells);
    assert_eq!(cells.title(), "prices.xlsx");
    assert_eq!(cells.place().unwrap(), "Prices, A2:F40");
    // the place says the sheet and the cells, and the tags say them
    // once
    assert_eq!(cells.tags(), ["Prices, A2:F40", "xlsx"]);

    let passage = filed(
        "tools.docx:3-7",
        &[
            ("end", "7"),
            ("heading", "The tools"),
            ("language", "docx"),
            ("path", "tools.docx"),
            ("start", "3"),
        ],
        Some(
            "The tools\nEach tool hangs on the wall, where the next shift finds it at once.\nNo tool leaves the hall.\n",
        ),
    );
    assert_eq!(passage.kind(), Kind::Passage);
    assert_eq!(passage.place().unwrap(), "The tools, blocks 3\u{2013}7");
    // a paragraph is a line: it is wrapped by the preview and joined
    // to no other
    let (shown, wrapped) = passage.shown().unwrap();
    assert!(wrapped);
    assert_eq!(shown.lines().count(), 3);

    let table = filed(
        "tools.docx:8-8:2-5",
        &[
            ("end", "8"),
            ("first_row", "2"),
            ("language", "docx"),
            ("last_row", "5"),
            ("path", "tools.docx"),
            ("start", "8"),
            ("table", "1"),
        ],
        Some("Tool | Use\nHammer | Drives a nail\n"),
    );
    assert_eq!(table.kind(), Kind::Table);
    assert_eq!(table.place().unwrap(), "rows 2\u{2013}5 of table 1");
    assert_eq!(table.tags(), ["rows 2\u{2013}5 of table 1", "docx"]);

    let picture = filed(
        "photos/sunset.png",
        &[
            ("height", "480"),
            ("language", "png"),
            ("path", "photos/sunset.png"),
            ("width", "640"),
        ],
        Some(""),
    );
    assert_eq!(picture.kind(), Kind::Picture);
    assert_eq!(picture.title(), "photos/sunset.png");
    assert_eq!(picture.place().unwrap(), "640 \u{d7} 480");

    // a record of an index that is of no directory is of no file,
    // whatever its fields are
    let other = row(
        "east",
        &[
            ("end", "2"),
            ("language", "text"),
            ("path", "a.txt"),
            ("start", "1"),
        ],
        Some("the east"),
    );
    assert_eq!(
        (other.kind(), other.path(), other.place()),
        (Kind::Text, None, None)
    );
    assert_eq!(other.title(), "east");
}
