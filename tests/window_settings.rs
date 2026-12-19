//! What the window says of itself when it is opened.

use aildb_desktop::window_settings;

#[test]
fn the_window_opens_at_its_size() {
    let settings = window_settings();
    assert_eq!(settings.size, iced::Size::new(1200.0, 780.0));
}

/// The window is named as the desktop entry of the installer is
/// (`aildb-desktop.desktop`), by which a shell gives it its icon.
#[cfg(target_os = "linux")]
#[test]
fn the_window_has_the_name_of_its_desktop_entry() {
    use aildb_desktop::APPLICATION_ID;

    assert_eq!(APPLICATION_ID, "aildb-desktop");
    assert_eq!(
        window_settings().platform_specific.application_id,
        APPLICATION_ID
    );
}
