//! The files that a test of the previews writes: a workbook of Excel,
//! a document of Word and a picture of PNG, the least of each that
//! the readers of aildb read, made here with no code of them.
#![allow(dead_code)]

use std::io::Write;

const HEAD: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const RELATIONS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

fn package(parts: &[(String, String)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, text) in parts {
        zip.start_file(name.as_str(), zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn xml(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

fn top(target: &str) -> String {
    format!(
        r#"{HEAD}<Relationships xmlns="{RELATIONS}"><Relationship Id="rId1" Type="{OFFICE}/officeDocument" Target="{target}"/></Relationships>"#
    )
}

/// The name of a column, from 0: `A`, `Z`, `AA`.
pub fn column(mut n: usize) -> String {
    let mut out = String::new();
    loop {
        out.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            return out;
        }
        n = n / 26 - 1;
    }
}

/// A workbook of these sheets, each a name and its rows of cells from
/// the first row and the first column on; an empty cell is none.
pub fn xlsx(sheets: &[(&str, Vec<Vec<String>>)]) -> Vec<u8> {
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let mut types = format!(
        r#"{HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>"#
    );
    let mut book = format!(r#"{HEAD}<workbook xmlns="{MAIN}" xmlns:r="{OFFICE}"><sheets>"#);
    let mut relations = format!(r#"{HEAD}<Relationships xmlns="{RELATIONS}">"#);
    let mut parts = Vec::new();
    for (i, (name, rows)) in sheets.iter().enumerate() {
        let n = i + 1;
        types.push_str(&format!(
            r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>"#
        ));
        book.push_str(&format!(
            r#"<sheet name="{}" sheetId="{n}" r:id="rId{n}"/>"#,
            xml(name)
        ));
        relations.push_str(&format!(
            r#"<Relationship Id="rId{n}" Type="{OFFICE}/worksheet" Target="worksheets/sheet{n}.xml"/>"#
        ));
        let mut sheet = format!(r#"{HEAD}<worksheet xmlns="{MAIN}"><sheetData>"#);
        for (r, cells) in rows.iter().enumerate() {
            let row = r + 1;
            sheet.push_str(&format!(r#"<row r="{row}">"#));
            for (c, said) in cells.iter().enumerate().filter(|(_, s)| !s.is_empty()) {
                let at = format!("{}{row}", column(c));
                match said.parse::<f64>() {
                    Ok(_) => sheet.push_str(&format!(r#"<c r="{at}"><v>{said}</v></c>"#)),
                    Err(_) => sheet.push_str(&format!(
                        r#"<c r="{at}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
                        xml(said)
                    )),
                }
            }
            sheet.push_str("</row>");
        }
        sheet.push_str("</sheetData></worksheet>");
        parts.push((format!("xl/worksheets/sheet{n}.xml"), sheet));
    }
    types.push_str("</Types>");
    book.push_str("</sheets></workbook>");
    relations.push_str("</Relationships>");
    let mut all = vec![
        ("[Content_Types].xml".to_string(), types),
        ("_rels/.rels".to_string(), top("xl/workbook.xml")),
        ("xl/workbook.xml".to_string(), book),
        ("xl/_rels/workbook.xml.rels".to_string(), relations),
    ];
    all.extend(parts);
    package(&all)
}

/// A document of Word of these lines: a heading after `# `, a row of
/// a table after `| `, its cells with ` | ` between them, and a
/// paragraph otherwise.
pub fn docx(lines: &[&str]) -> Vec<u8> {
    const MAIN: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
    let paragraph = |text: &str| {
        format!(
            r#"<w:p><w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            xml(text)
        )
    };
    let mut body = String::new();
    let mut table = false;
    for line in lines {
        let row = line.strip_prefix("| ");
        if table && row.is_none() {
            body.push_str("</w:tbl>");
            table = false;
        }
        if let Some(cells) = row {
            if !table {
                body.push_str("<w:tbl>");
                table = true;
            }
            body.push_str("<w:tr>");
            for cell in cells.split(" | ") {
                body.push_str(&format!("<w:tc>{}</w:tc>", paragraph(cell.trim())));
            }
            body.push_str("</w:tr>");
        } else if let Some(heading) = line.strip_prefix("# ") {
            body.push_str(&format!(
                r#"<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>{}</w:t></w:r></w:p>"#,
                xml(heading)
            ));
        } else {
            body.push_str(&paragraph(line));
        }
    }
    if table {
        body.push_str("</w:tbl>");
    }
    let types = format!(
        r#"{HEAD}<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/></Types>"#
    );
    let styles = format!(
        r#"{HEAD}<w:styles xmlns:w="{MAIN}"><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/></w:style><w:style w:type="paragraph" w:styleId="Heading1"><w:name w:val="heading 1"/><w:basedOn w:val="Normal"/></w:style></w:styles>"#
    );
    let document = format!(
        r#"{HEAD}<w:document xmlns:w="{MAIN}"><w:body>{body}<w:sectPr/></w:body></w:document>"#
    );
    package(&[
        ("[Content_Types].xml".to_string(), types),
        ("_rels/.rels".to_string(), top("word/document.xml")),
        ("word/styles.xml".to_string(), styles),
        ("word/document.xml".to_string(), document),
    ])
}

/// A picture of PNG of this width and height whose points are what
/// `point` gives of the column and the row of each, with these words
/// after its end, which a reader of PNG passes and the engine of the
/// tests embeds.
pub fn png(width: u32, height: u32, words: &str, point: impl Fn(u32, u32) -> [u8; 3]) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], body: &[u8]) {
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        let mut summed = kind.to_vec();
        summed.extend_from_slice(body);
        out.extend_from_slice(&summed);
        out.extend_from_slice(&aildb::format::bytes::crc(&summed).to_be_bytes());
    }
    let mut rows = Vec::new();
    for y in 0..height {
        rows.push(0);
        for x in 0..width {
            rows.extend_from_slice(&point(x, y));
        }
    }
    let mut packed = vec![0x78, 0x01];
    let mut pieces = rows.chunks(65535).peekable();
    while let Some(piece) = pieces.next() {
        packed.push(u8::from(pieces.peek().is_none()));
        packed.extend_from_slice(&(piece.len() as u16).to_le_bytes());
        packed.extend_from_slice(&(!(piece.len() as u16)).to_le_bytes());
        packed.extend_from_slice(piece);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for byte in &rows {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    packed.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut head = Vec::new();
    head.extend_from_slice(&width.to_be_bytes());
    head.extend_from_slice(&height.to_be_bytes());
    head.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &head);
    chunk(&mut out, b"IDAT", &packed);
    chunk(&mut out, b"IEND", &[]);
    out.extend_from_slice(format!(" {words} ").as_bytes());
    out
}

/// A directory of a text, a workbook, a document of Word and a
/// picture, indexed by the library with the engine of the tests,
/// which is given a projector and so embeds the picture. `top` is
/// in no work tree of git.
pub fn indexed(top: &std::path::Path, store: bool) -> std::path::PathBuf {
    let dir = top.join("project");
    std::fs::create_dir_all(dir.join("photos")).unwrap();
    std::fs::write(dir.join("notes.txt"), "zebra giraffe elephant\n").unwrap();
    let mut stock = vec![vec![
        "Code".to_string(),
        "Item".to_string(),
        "Quantity".to_string(),
    ]];
    for n in 1..=60 {
        stock.push(vec![
            format!("A-{n:03}"),
            format!("article{n}"),
            (n * 10).to_string(),
        ]);
    }
    let book = xlsx(&[
        ("Stock", stock),
        (
            "Suppliers",
            vec![
                vec!["Supplier".to_string(), "City".to_string()],
                vec!["Medisul".to_string(), "Porto".to_string()],
            ],
        ),
    ]);
    std::fs::write(dir.join("stock.xlsx"), book).unwrap();
    let document = docx(&[
        "# The tools",
        "Each tool hangs on the wall of the workshop.",
        "| Tool | Use",
        "| Hammer | Drives a nail",
        "| Wrench | Turns a nut",
    ]);
    std::fs::write(dir.join("tools.docx"), document).unwrap();
    let picture = png(64, 48, "sunset beach waves", |x, _| {
        [200, (x * 3) as u8, 40]
    });
    std::fs::write(dir.join("photos/sunset.png"), picture).unwrap();
    let projector = top.join("projector.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let options = aildb::index::Options {
        model: Some("fake:256".into()),
        projector: Some(projector.display().to_string()),
        store: Some(store),
        // a sheet is several records
        lines: Some(8),
        ..Default::default()
    };
    aildb::index::run(&dir, &options, &mut |_| {}).unwrap();
    dir
}

/// A directory of a recording and a video of `tests/media`, indexed
/// by the library with the engines of the tests: the one of texts,
/// which is given a projector and so embeds the frame of a scene,
/// and the one of speech, in which a tone is a word. The recording
/// says `lantern signal` in its second second; the video has three
/// scenes of two seconds, red, green and blue, and the same sound.
/// The two files were written by `tools/media-fixtures.sh` of aildb,
/// with ffmpeg, and are copied from its `tests/media`.
pub fn filmed(top: &std::path::Path, store: bool) -> std::path::PathBuf {
    let dir = top.join("recorded");
    std::fs::create_dir_all(dir.join("films")).unwrap();
    let kept = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/media");
    std::fs::copy(kept.join("words.mp3"), dir.join("words.mp3")).unwrap();
    std::fs::copy(kept.join("scenes.mp4"), dir.join("films/scenes.mp4")).unwrap();
    let projector = top.join("projector.gguf");
    std::fs::write(&projector, b"GGUF").unwrap();
    let options = aildb::index::Options {
        model: Some("fake:256".into()),
        projector: Some(projector.display().to_string()),
        speech_model: Some("fake-speech:".into()),
        store: Some(store),
        ..Default::default()
    };
    aildb::index::run(&dir, &options, &mut |_| {}).unwrap();
    dir
}
