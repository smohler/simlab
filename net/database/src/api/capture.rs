//! The log capture `stampstests.rs` reads back, moved out of it to keep that file under 250
//! lines.
//!
//! It used to install a THREAD-LOCAL subscriber (`set_default`) per test. That flaked about 1
//! run in 15 ("3 transitions, 2 lines", once "1 line"): tracing caches each callsite's
//! interest globally, and a callsite that another test thread hit first, under no subscriber,
//! could stay cached `never` for this thread too. `rebuild_interest_cache()` after installing
//! still failed 1 in 40. So the subscriber is now GLOBAL, installed once, and routes each line
//! to whichever capture the emitting thread installed: a `#[tokio::test]` polls on the thread
//! that called [`at_info`], so its handler's lines land in its own buffer, and every other
//! thread's go nowhere.

use std::cell::RefCell;
use std::io::Write;
use std::sync::{Arc, Mutex, Once};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;

/// A log sink the test can read back, since being READ is the whole point of the line.
#[derive(Clone, Default)]
pub(super) struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    pub(super) fn text(&self) -> String {
        String::from_utf8(self.0.lock().unwrap().clone()).expect("utf8")
    }
}

thread_local! {
    static SINK: RefCell<Option<Captured>> = const { RefCell::new(None) };
}

/// The global subscriber's writer: this thread's [`Captured`], or nowhere.
#[derive(Clone, Copy, Default)]
struct Routed;

impl Write for Routed {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        SINK.with(|sink| sink.borrow().iter().for_each(|c| c.0.lock().unwrap().extend_from_slice(buf)));
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> MakeWriter<'a> for Routed {
    type Writer = Self;

    fn make_writer(&'a self) -> Self::Writer {
        *self
    }
}

/// Uninstalls this thread's capture when the test ends.
pub(super) struct Installed;

impl Drop for Installed {
    fn drop(&mut self) {
        SINK.with(|sink| *sink.borrow_mut() = None);
    }
}

/// The production filter, so DEBUG is genuinely dropped, capturing this thread's lines.
pub(super) fn at_info() -> (Captured, Installed) {
    static GLOBAL: Once = Once::new();
    GLOBAL.call_once(|| {
        let subscriber = tracing_subscriber::fmt()
            .with_env_filter(EnvFilter::new("info"))
            .with_writer(Routed)
            .with_ansi(false)
            .finish();
        tracing::subscriber::set_global_default(subscriber).expect("no other global subscriber");
    });
    let captured = Captured::default();
    SINK.with(|sink| *sink.borrow_mut() = Some(captured.clone()));
    (captured, Installed)
}
