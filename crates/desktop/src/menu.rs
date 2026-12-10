//! The menu bar: the platform's standard menus (on macOS the app menu, Edit with copy and paste,
//! View and Window), and under Help one item that opens the reference in a window of its own, so
//! the run on the main window is left as it is.

use tauri::menu::{HELP_SUBMENU_ID, Menu, MenuEvent, MenuItem};
use tauri::window::Color;
use tauri::{AppHandle, Manager, Theme, Url, WebviewUrl, WebviewWindowBuilder};

use crate::window::same_origin;

/// The Help menu item's id.
const REFERENCE: &str = "reference";
/// The reference window's label.
const REFERENCE_WINDOW: &str = "reference";

/// Where the reference is served, on the app's own origin.
pub fn reference_url(port: u16) -> Result<Url, String> {
    format!("http://127.0.0.1:{port}/docs.html")
        .parse()
        .map_err(|e| format!("bad url: {e}"))
}

/// The standard menus, with "simlab Reference" added under Help.
pub fn build(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::default(app)?;
    let item = MenuItem::with_id(app, REFERENCE, "simlab Reference", true, None::<&str>)?;
    if let Some(help) = menu
        .get(HELP_SUBMENU_ID)
        .and_then(|kind| kind.as_submenu().cloned())
    {
        help.append(&item)?;
    }
    Ok(menu)
}

/// Install the menu and answer its Help item by opening the reference on `port`.
pub fn install(app: &AppHandle, port: u16) -> Result<(), String> {
    app.set_menu(build(app).map_err(|e| format!("could not build the menu: {e}"))?)
        .map_err(|e| format!("could not set the menu: {e}"))?;
    app.on_menu_event(move |app, event| on_event(app, &event, port));
    Ok(())
}

fn on_event(app: &AppHandle, event: &MenuEvent, port: u16) {
    if event.id() != REFERENCE {
        return;
    }
    if let Err(why) = open_reference(app, port) {
        simlab::journal::say(format!("could not open the reference: {why}"));
    }
}

/// Bring the reference window forward, opening it the first time.
fn open_reference(app: &AppHandle, port: u16) -> Result<(), String> {
    if let Some(window) = app.get_webview_window(REFERENCE_WINDOW) {
        return window.set_focus().map_err(|e| e.to_string());
    }
    let url = reference_url(port)?;
    let own = url.clone();
    WebviewWindowBuilder::new(app, REFERENCE_WINDOW, WebviewUrl::External(url))
        .title("simlab Reference")
        .inner_size(1100.0, 860.0)
        .theme(Some(Theme::Dark))
        .background_color(Color(19, 22, 29, 255))
        .on_navigation(move |target| same_origin(&own, target))
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The menu opens the page the app serves, on the window's own origin.
    #[test]
    fn the_reference_is_the_served_book_on_the_app_origin() {
        let url = reference_url(5000).expect("url");
        assert_eq!(url.as_str(), "http://127.0.0.1:5000/docs.html");
        assert!(same_origin(
            &"http://127.0.0.1:5000/".parse().expect("url"),
            &url
        ));
    }

    /// The page the item opens exists in the web app, with the book's mount points.
    #[test]
    fn the_served_book_exists() {
        let page = include_str!("../../../web/docs.html");
        assert!(page.contains("id=\"book-body\""));
    }
}
