//! The one window, pointed at the app's own loopback server.

use tauri::webview::DownloadEvent;
use tauri::window::Color;
use tauri::{AppHandle, Theme, Url, WebviewUrl, WebviewWindowBuilder};

/// Whether `target` belongs to the page's own origin. A `blob:` URL's origin is that of the page
/// that made it, which is what lets the page's file exports navigate while a link to anywhere
/// else is refused.
pub fn same_origin(own: &Url, target: &Url) -> bool {
    own.origin() == target.origin()
}

/// Whether `target` is the page a bug report is filed on: the one address outside the app the
/// window may hand on, and only to the person's own browser.
fn is_new_issue(target: &Url) -> bool {
    let plain = target.username().is_empty() && target.port().is_none();
    let host = target.scheme() == "https" && target.host_str() == Some("github.com");
    plain && host && target.path() == "/smohler/simlab/issues/new"
}

/// Give an address to the system's default browser. No shell reads it.
fn browse(target: &Url) {
    let opener = if cfg!(target_os = "macos") { "/usr/bin/open" } else { "xdg-open" };
    if let Err(e) = std::process::Command::new(opener).arg(target.as_str()).spawn() {
        simlab::journal::say(format!("could not open the browser with {opener}: {e}"));
    }
}

/// Whether the window may go to `target` itself. The bug report's link is refused here like any
/// other, after it is handed to the browser. Here and not in `on_new_window`: macOS asks this
/// policy about a `target="_blank"` link FIRST, and a refusal means that handler never runs.
fn navigate(own: &Url, target: &Url) -> bool {
    if is_new_issue(target) {
        browse(target);
    }
    same_origin(own, target)
}

/// What the page is told before it loads: that it is in the app, and whether the app's server
/// plans with CP-SAT (the `cpsat` feature, which links OR-tools; never the web page's).
const INIT: &str = if cfg!(feature = "cpsat") {
    "window.simlabDesktop = true; window.simlabCpSat = true"
} else {
    "window.simlabDesktop = true; window.simlabCpSat = false"
};

/// Open the main window on `http://127.0.0.1:<port>/`.
pub fn open(app: &AppHandle, port: u16) -> Result<(), String> {
    let url: Url = format!("http://127.0.0.1:{port}/").parse().map_err(|e| format!("bad url: {e}"))?;
    let own = url.clone();
    WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url))
        .title("simlab")
        .inner_size(1440.0, 900.0)
        .min_inner_size(1024.0, 680.0)
        .theme(Some(Theme::Dark))
        // The page's field token, so a window that has not painted yet is not a white flash.
        .background_color(Color(19, 22, 29, 255))
        // The page imports files with HTML5 drag and drop, which the native handler would eat.
        .disable_drag_drop_handler()
        // A bug report says which front end it came from (web/apps/report/facts.ts), and the page
        // offers CP-SAT planning when this app's server has it (web/lib/settings/dayplan.ts).
        .initialization_script(INIT)
        .on_navigation(move |target| navigate(&own, target))
        // wry has already put the file in the user's Downloads under a name that does not
        // exist yet, so a download only has to be allowed to go ahead.
        .on_download(|_, event| matches!(event, DownloadEvent::Requested { .. } | DownloadEvent::Finished { .. }))
        .build()
        .map(|_| ())
        .map_err(|e| format!("could not open the window: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(s: &str) -> Url {
        s.parse().expect("url")
    }

    #[test]
    fn the_own_origin_and_its_blobs_pass() {
        let own = url("http://127.0.0.1:5000/");
        assert!(same_origin(&own, &url("http://127.0.0.1:5000/docs.html#x")));
        assert!(same_origin(&own, &url("blob:http://127.0.0.1:5000/1b2c")));
    }

    #[test]
    fn another_port_host_or_scheme_is_refused() {
        let own = url("http://127.0.0.1:5000/");
        assert!(!same_origin(&own, &url("http://127.0.0.1:5001/")));
        assert!(!same_origin(&own, &url("https://example.com/")));
        assert!(!same_origin(&own, &url("blob:https://example.com/1b2c")));
    }

    #[test]
    fn only_the_new_issue_page_reaches_the_browser() {
        assert!(is_new_issue(&url("https://github.com/smohler/simlab/issues/new?title=a&body=b")));
        for refused in [
            "http://github.com/smohler/simlab/issues/new",
            "https://github.com.evil.example/smohler/simlab/issues/new",
            "https://github.com@evil.example/smohler/simlab/issues/new",
            "https://me@github.com/smohler/simlab/issues/new",
            "https://github.com:444/smohler/simlab/issues/new",
            "https://github.com/smohler/simlab/issues/new/../../settings",
            "file:///smohler/simlab/issues/new",
        ] {
            assert!(!is_new_issue(&url(refused)), "{refused}");
        }
    }

    /// The page and the window agree on the address, or the button does nothing in the app.
    #[test]
    fn the_page_links_to_the_page_the_window_opens() {
        let page = include_str!("../../../web/lib/bugreport/issue.ts");
        let at = page.split("NEW_ISSUE = \"").nth(1).and_then(|s| s.split('"').next());
        assert!(is_new_issue(&url(at.expect("NEW_ISSUE in issue.ts"))));
    }

    /// The page offers CP-SAT exactly when this app's server can plan with it, under the name
    /// the page reads.
    #[test]
    fn the_page_is_told_whether_the_server_plans_with_cp_sat() {
        let page = include_str!("../../../web/lib/settings/dayplan.ts");
        assert!(page.contains("simlabCpSat?: unknown }).simlabCpSat === true"));
        assert!(INIT.contains(&format!("window.simlabCpSat = {}", cfg!(feature = "cpsat"))));
    }
}
