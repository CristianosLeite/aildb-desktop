//! What the window keeps between two runs.

use std::path::{Path, PathBuf};

use aildb_desktop::settings::{Model, RECENT, Settings, Tab};
use aildb_desktop::work::{Indexing, Origin};

#[test]
fn settings_read_back() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("deep/er/gui.json");
    assert_eq!(Settings::load(&file), Settings::default());
    let mut s = Settings {
        light: true,
        tab: Tab::Browser,
        ..Default::default()
    };
    s.open(Path::new("/data/ação"));
    s.open(Path::new("/data/b.aildb"));
    s.pin(Path::new("/data/ação"));
    s.model = Some(Model {
        file: PathBuf::from("/models/m.gguf"),
        document_prefix: "search_document: ".to_string(),
        query_prefix: "search_query: ".to_string(),
        name: "nomic-embed-text v1.5".to_string(),
        card: Some(false),
        ..Model::default()
    });
    // the model of the directory that was indexed last has no name
    // and may have a projector, and the device is kept by the name
    // the engine gives it
    s.last = Some(Model {
        file: PathBuf::from("/models/other.gguf"),
        query_prefix: "ask: ".to_string(),
        projector: "/models/mmproj.gguf".to_string(),
        speech_model: "/models/ggml-base.bin".to_string(),
        ..Model::default()
    });
    s.device = Some("CUDA0".to_string());
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file), s);
    // settings that an installer or a window of before wrote have
    // none of that
    std::fs::write(
        &file,
        b"{\"model\":{\"file\":\"/m.gguf\",\"document_prefix\":\"d\",\"query_prefix\":\"q\"}}",
    )
    .unwrap();
    let old = Settings::load(&file);
    let model = old.model.unwrap();
    assert_eq!((model.name.as_str(), model.card), ("", None));
    assert_eq!(model.projector, "");
    assert_eq!(model.speech_model, "");
    assert_eq!((old.last, old.device), (None, None));
    s.save(&file).unwrap();
    assert!(!file.with_extension("json.tmp").exists());
    // a file that is not what this wrote is a first run
    std::fs::write(&file, b"not json").unwrap();
    assert_eq!(Settings::load(&file), Settings::default());
    std::fs::write(
        &file,
        b"{\"theme\":7,\"targets\":[{\"path\":3},{\"path\":\"/x\"}]}",
    )
    .unwrap();
    let odd = Settings::load(&file);
    assert!(!odd.light);
    assert_eq!(odd.targets.len(), 1);
    assert_eq!(odd.targets[0].path, PathBuf::from("/x"));
}

#[test]
fn recent_and_pinned_targets() {
    let mut s = Settings::default();
    let path = |i: usize| PathBuf::from(format!("/t/{i}"));
    for i in 0..3 {
        s.open(&path(i));
    }
    let order = |s: &Settings| -> Vec<String> {
        s.targets
            .iter()
            .map(|t| format!("{}{}", t.path.display(), if t.pinned { "*" } else { "" }))
            .collect()
    };
    // the last one opened is the first
    assert_eq!(order(&s), ["/t/2", "/t/1", "/t/0"]);
    assert_eq!(s.selected, Some(path(2)));
    s.pin(&path(0));
    assert_eq!(order(&s), ["/t/0*", "/t/2", "/t/1"]);
    // one that is opened again moves, and a pinned one stays pinned
    s.open(&path(1));
    s.open(&path(0));
    assert_eq!(order(&s), ["/t/0*", "/t/1", "/t/2"]);
    assert_eq!(s.selected, Some(path(0)));
    // the oldest without a pin leave
    for i in 10..10 + RECENT {
        s.open(&path(i));
    }
    assert_eq!(s.targets.len(), 1 + RECENT);
    assert_eq!(s.targets[0].path, path(0));
    assert!(!s.targets.iter().any(|t| t.path == path(1)));
    s.pin(&path(0));
    assert!(!s.targets.iter().any(|t| t.pinned));
    s.open(&path(0));
    s.remove(&path(0));
    assert_eq!(s.selected, None);
    assert!(!s.targets.iter().any(|t| t.path == path(0)));
}

/// The model of the settings is what the inputs of a directory
/// without an index begin with, while its file is there: the one the
/// installer wrote, and without it the one of the directory that was
/// indexed last. The inputs say which it is.
#[test]
fn the_model_of_a_new_index() {
    let top = tempfile::tempdir().unwrap();
    let file = top.path().join("m.gguf");
    let model = Model {
        file: file.clone(),
        document_prefix: "d: ".to_string(),
        query_prefix: "q: ".to_string(),
        name: "Some-Embedding".to_string(),
        card: Some(true),
        ..Model::default()
    };
    let (none, origin) = Indexing::of(top.path(), None, None);
    assert_eq!(
        (none.model.as_str(), none.document_prefix.as_str()),
        ("", "")
    );
    assert_eq!(origin, Origin::Nothing);
    assert!(origin.line().unwrap().contains("Name a model file"));
    // a file that is gone is not named
    assert_eq!(
        Indexing::of(top.path(), Some(&model), Some(&model)),
        (none, Origin::Nothing)
    );
    std::fs::write(&file, b"a model").unwrap();
    let (with, origin) = Indexing::of(top.path(), Some(&model), None);
    assert_eq!(with.model, file.to_str().unwrap());
    assert_eq!(
        (with.document_prefix.as_str(), with.query_prefix.as_str()),
        ("d: ", "q: ")
    );
    assert!(with.store && with.groups);
    // the view says which model it is and why it is that one
    let line = origin.line().unwrap();
    assert!(
        line.contains("Some-Embedding") && line.contains("computes on a graphics card"),
        "{line}"
    );
    let processor = Model {
        card: Some(false),
        ..model.clone()
    };
    let line = Indexing::of(top.path(), Some(&processor), None)
        .1
        .line()
        .unwrap();
    assert!(line.contains("on the processor alone"), "{line}");
    let named = Model {
        card: None,
        ..model.clone()
    };
    let line = Indexing::of(top.path(), Some(&named), None)
        .1
        .line()
        .unwrap();
    assert!(line.contains("named to the installer"), "{line}");

    // the model of the directory that was indexed last, where the
    // installer wrote none or its file is gone
    let other = top.path().join("other.gguf");
    std::fs::write(&other, b"another model").unwrap();
    let last = Model {
        file: other.clone(),
        query_prefix: "ask: ".to_string(),
        ..Model::default()
    };
    let (with, origin) = Indexing::of(top.path(), None, Some(&last));
    assert_eq!(origin, Origin::Last);
    assert!(origin.line().unwrap().contains("indexed last"));
    assert_eq!(
        (with.model.as_str(), with.query_prefix.as_str()),
        (other.to_str().unwrap(), "ask: ")
    );
    // the one of the installer comes first
    let (with, origin) = Indexing::of(top.path(), Some(&model), Some(&last));
    assert_eq!(with.model, file.to_str().unwrap());
    assert!(matches!(origin, Origin::Installed { .. }));
    std::fs::remove_file(&file).unwrap();
    assert_eq!(
        Indexing::of(top.path(), Some(&model), Some(&last)).1,
        Origin::Last
    );
}

/// The model that embeds pictures, as the installer names it in
/// `gui.json` with its projector: a directory that has no index
/// begins with both files, and with the model alone once the
/// projector is gone.
#[test]
fn the_model_of_the_installer_offers_its_projector() {
    let top = tempfile::tempdir().unwrap();
    let file = top.path().join("Qwen3-VL-Embedding-2B-Q4_K_M.gguf");
    let projector = top.path().join("mmproj-Qwen3-VL-Embedding-2B-F16.gguf");
    std::fs::write(&file, b"a model").unwrap();
    std::fs::write(&projector, b"its projector").unwrap();
    let at = top.path().join("gui.json");
    let written = serde_json::json!({
        "model": {
            "file": file.to_str().unwrap(),
            "document_prefix": "",
            "query_prefix": "",
            "name": "Qwen3-VL-Embedding-2B",
            "projector": projector.to_str().unwrap(),
        },
    });
    std::fs::write(&at, written.to_string()).unwrap();
    let settings = Settings::load(&at);
    let model = settings.model.clone().unwrap();
    assert_eq!(model.projector, projector.to_str().unwrap());
    assert_eq!(model.card, None);

    let dir = top.path().join("pictures");
    std::fs::create_dir(&dir).unwrap();
    let (inputs, origin) = Indexing::of(&dir, settings.model.as_ref(), None);
    assert_eq!(
        (inputs.model.as_str(), inputs.projector.as_str()),
        (file.to_str().unwrap(), projector.to_str().unwrap())
    );
    assert_eq!(
        origin.line().unwrap(),
        "This directory has no index yet. The model is Qwen3-VL-Embedding-2B, which the \
         installer fetched with its projector because the model that embeds pictures as well \
         as texts was chosen."
    );
    // it comes before the one of the directory that was indexed
    // last, with its own projector and not that one's
    let other = top.path().join("other.gguf");
    std::fs::write(&other, b"another projector").unwrap();
    let last = Model {
        file: other.clone(),
        projector: other.display().to_string(),
        ..Model::default()
    };
    let (inputs, _) = Indexing::of(&dir, Some(&model), Some(&last));
    assert_eq!(inputs.projector, projector.to_str().unwrap());

    // a projector that is gone is not offered, and the model is
    std::fs::remove_file(&projector).unwrap();
    let (inputs, origin) = Indexing::of(&dir, Some(&model), None);
    assert_eq!(
        (inputs.model.as_str(), inputs.projector.as_str()),
        (file.to_str().unwrap(), "")
    );
    assert!(matches!(origin, Origin::Installed { pictures: true, .. }));
}
