//! The value `Path` of a user of Windows, as text: directories with
//! `;` between them, compared without regard to the case of their
//! letters or to a `\` at their end. It is text and no call of
//! Windows, so that a test of any system reads it.

fn same(a: &str, b: &str) -> bool {
    let bare = |s: &str| s.trim().trim_end_matches(['\\', '/']).to_lowercase();
    bare(a) == bare(b)
}

/// The value with `dir` at its end, or nothing if it has it already.
pub fn added(value: &str, dir: &str) -> Option<String> {
    if value.split(';').any(|part| same(part, dir)) {
        return None;
    }
    let kept = value.trim_end_matches(';');
    Some(if kept.is_empty() {
        dir.to_string()
    } else {
        format!("{kept};{dir}")
    })
}

/// The value without `dir`, or nothing if it does not have it. What
/// else is in the value stays as it was written.
pub fn removed(value: &str, dir: &str) -> Option<String> {
    if !value.split(';').any(|part| same(part, dir)) {
        return None;
    }
    Some(
        value
            .split(';')
            .filter(|part| !same(part, dir))
            .collect::<Vec<_>>()
            .join(";"),
    )
}
