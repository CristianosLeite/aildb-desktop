//! The icon of the window of the installer on Linux: a desktop entry
//! and its icon, written while the window is open and taken away
//! after it.
#![cfg(target_os = "linux")]

use aildb_installer::system::{self, Env};

#[test]
fn the_window_has_an_entry_and_an_icon_while_it_is_open() {
    let top = tempfile::tempdir().unwrap();
    let data = top.path().join("data with a space");
    let env = Env::of(&[("XDG_DATA_HOME", data.as_os_str())]);
    let dir = data.join("applications");
    let entry = dir.join("aildb-installer.desktop");
    let icon = dir.join("aildb-installer.svg");

    let shown = system::shown(&env);
    assert_eq!(shown.files(), [entry.clone(), icon.clone()]);
    // the entry is of the name the window gives of itself, names its
    // icon by its path, and is among no applications
    assert_eq!(system::INSTALLER_ID, "aildb-installer");
    let text = std::fs::read_to_string(&entry).unwrap();
    assert!(text.starts_with("[Desktop Entry]\nType=Application\n"));
    assert!(text.contains(&format!("\nIcon={}\n", icon.display())));
    assert!(text.contains("\nStartupWMClass=aildb-installer\n"));
    assert!(text.contains("\nNoDisplay=true\n"));
    assert!(!text.contains("Exec="));
    let drawn = std::fs::read_to_string(&icon).unwrap();
    assert!(drawn.contains("<svg"));

    // let go of, the two are gone, and nothing else of the directory
    std::fs::write(dir.join("other.desktop"), "kept").unwrap();
    drop(shown);
    assert!(!entry.exists() && !icon.exists());
    assert!(dir.join("other.desktop").is_file());

    // a place that cannot be written gives nothing, and no failure
    let file = top.path().join("file");
    std::fs::write(&file, "x").unwrap();
    let env = Env::of(&[("XDG_DATA_HOME", file.as_os_str())]);
    assert!(system::shown(&env).files().is_empty());
}
