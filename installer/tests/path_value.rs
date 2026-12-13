//! The value `Path` of a user of Windows as text: a directory added
//! once and taken out again, with the rest as it was written.

use aildb_installer::system::path_value::{added, removed};

const DIR: &str = r"C:\Users\a\AppData\Local\Programs\aildb";

#[test]
fn a_directory_is_added_at_the_end_and_only_once() {
    assert_eq!(added("", DIR).as_deref(), Some(DIR));
    assert_eq!(
        added(r"%USERPROFILE%\bin;C:\x y", DIR),
        Some(format!(r"%USERPROFILE%\bin;C:\x y;{DIR}"))
    );
    // a value that ends with its separator gets no empty part
    assert_eq!(added(r"C:\x;", DIR), Some(format!(r"C:\x;{DIR}")));
    // it is there already, in other letters or with a \ at its end
    for has in [
        DIR.to_string(),
        format!(r"C:\x;{}\;C:\y", DIR.to_uppercase()),
        format!(r"C:\x; {DIR} "),
    ] {
        assert_eq!(added(&has, DIR), None, "{has}");
    }
    // a directory that only begins alike is another
    assert!(added(&format!("{DIR}-old"), DIR).is_some());
}

#[test]
fn a_directory_is_taken_out_and_the_rest_stays_as_written() {
    assert_eq!(removed(DIR, DIR).as_deref(), Some(""));
    assert_eq!(
        removed(&format!(r"%USERPROFILE%\bin;{DIR};C:\X y"), DIR).as_deref(),
        Some(r"%USERPROFILE%\bin;C:\X y")
    );
    assert_eq!(
        removed(&format!(r"C:\x;{}\", DIR.to_lowercase()), DIR).as_deref(),
        Some(r"C:\x")
    );
    // nothing is written where it is not
    assert_eq!(removed(r"C:\x;C:\y", DIR), None);
    assert_eq!(removed(&format!("{DIR}-old"), DIR), None);
    // what was added is what is taken out
    let before = r"C:\x;C:\y";
    let with = added(before, DIR).unwrap();
    assert_eq!(removed(&with, DIR).as_deref(), Some(before));
}
