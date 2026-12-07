//! What the window keeps between two runs.

use std::path::{Path, PathBuf};

use aildb_desktop::settings::{RECENT, Settings, Tab};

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
    s.save(&file).unwrap();
    assert_eq!(Settings::load(&file), s);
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
