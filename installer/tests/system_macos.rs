//! What the installer does on macOS, which is files and links: any
//! Unix runs it, into a directory of the test.
#![cfg(unix)]

mod common;

use std::fs;
use std::path::Path;

use aildb_installer::manifest::Manifest;
use aildb_installer::system::macos::{BUNDLE, info, integrate, places};
use aildb_installer::system::{Env, Wanted};

use common::tree;

const ALL: Wanted = Wanted {
    path: true,
    shortcut: true,
    replace: false,
};

fn names(top: &Path) -> Vec<String> {
    tree(top)
        .into_iter()
        .map(|(path, _)| path.to_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_files_are_in_a_bundle_and_the_models_beside_the_settings() {
    let env = Env::of(&[("HOME", "/Users/a")]);
    let p = places(&env, None).unwrap();
    assert_eq!(
        p.files,
        Path::new("/Users/a/Applications/aildb.app/Contents/MacOS")
    );
    assert_eq!(
        p.models,
        Path::new("/Users/a/Library/Application Support/aildb/models")
    );
    let p = places(&env, Some(Path::new("/opt/x"))).unwrap();
    assert_eq!(p.files, Path::new("/opt/x"));
    assert_eq!(p.models, Path::new("/opt/x/models"));
    assert!(places(&Env::of::<&str>(&[]), None).is_err());
}

#[test]
fn the_bundle_the_links_and_the_line_of_zsh_made_and_undone() {
    let top = tempfile::tempdir().unwrap();
    let home = top.path().join("home");
    fs::create_dir_all(&home).unwrap();
    // no SHELL is named and ~/.local/bin is not among the commands
    let env = Env::of(&[("HOME", home.as_path()), ("PATH", Path::new("/usr/bin"))]);
    let p = places(&env, None).unwrap();
    let mut manifest = Manifest::new("0.1.0", "metal");
    for name in ["aildb-desktop", "aildb"] {
        manifest
            .file(&p.files.join(name), b"an executable")
            .unwrap();
    }
    let mut notes = Vec::new();
    integrate(&env, &p, ALL, &mut manifest, &mut notes).unwrap();

    let contents = home.join("Applications").join(BUNDLE).join("Contents");
    assert_eq!(
        fs::read_to_string(contents.join("Info.plist")).unwrap(),
        info("0.1.0")
    );
    for name in ["aildb-desktop", "aildb"] {
        assert_eq!(
            fs::read_link(home.join(".local/bin").join(name)).unwrap(),
            p.files.join(name)
        );
    }
    let profile = fs::read_to_string(home.join(".zprofile")).unwrap();
    assert!(profile.contains(".local/bin"), "{profile}");
    assert!(!home.join(".profile").exists());
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].contains(".zprofile"), "{notes:?}");

    let left = manifest.undo();
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(names(&home), Vec::<String>::new());
}

#[test]
fn the_plist_names_the_window_and_the_version() {
    let plist = info("1.2.3 <&>");
    assert!(plist.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"));
    assert!(plist.contains("<key>CFBundleExecutable</key>\n\t<string>aildb-desktop</string>"));
    assert!(plist.contains("<key>CFBundlePackageType</key>\n\t<string>APPL</string>"));
    assert!(
        plist.contains(
            "<key>CFBundleShortVersionString</key>\n\t<string>1.2.3 &lt;&amp;&gt;</string>"
        )
    );
    assert!(plist.ends_with("</dict>\n</plist>\n"));
}

#[test]
fn a_directory_that_is_named_is_no_bundle_and_bash_has_its_profile() {
    let top = tempfile::tempdir().unwrap();
    let home = top.path().join("home");
    let bin = home.join(".local/bin");
    fs::create_dir_all(&bin).unwrap();
    let env = Env::of(&[
        ("HOME", home.as_os_str()),
        ("PATH", bin.as_os_str()),
        ("SHELL", "/bin/bash".as_ref()),
    ]);
    let p = places(&env, Some(&top.path().join("files"))).unwrap();
    let mut manifest = Manifest::new("0.1.0", "metal");
    manifest.file(&p.files.join("aildb"), b"x").unwrap();
    manifest.file(&p.files.join("aildb-desktop"), b"x").unwrap();
    let mut notes = Vec::new();
    integrate(&env, &p, ALL, &mut manifest, &mut notes).unwrap();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].ends_with("is in no bundle, so the window is not among the applications"));
    // the directory of the commands was found, so no profile is changed
    assert!(!home.join(".zprofile").exists());
    assert!(!home.join(".profile").exists());
    assert!(bin.join("aildb").is_symlink());

    // without either, nothing but the files
    let mut bare = Manifest::new("0.1.0", "metal");
    let nothing = Wanted {
        path: false,
        shortcut: false,
        replace: false,
    };
    let q = places(&env, None).unwrap();
    integrate(&env, &q, nothing, &mut bare, &mut notes).unwrap();
    assert!(bare.entries.is_empty());
}
