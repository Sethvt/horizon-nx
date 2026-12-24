//! Always and Forever on Android: the one thing the game needs from the phone's activity, the
//! app handle winit's event loop is built on. Everywhere else the event loop is a plain one.
//!
//! The cdylib (`crates/horizon-android`) hands the app over in `android_main` before the game
//! starts; each window the game opens builds its event loop through [`new_event_loop`].

use winit::error::EventLoopError;
use winit::event_loop::EventLoop;

#[cfg(target_os = "android")]
static APP: std::sync::OnceLock<winit::platform::android::activity::AndroidApp> =
    std::sync::OnceLock::new();

/// Hands the activity to the game. Call it once, in `android_main`, before the game starts.
#[cfg(target_os = "android")]
pub fn set_app(app: winit::platform::android::activity::AndroidApp) {
    let _ = APP.set(app);
}

/// The activity `android_main` handed over.
#[cfg(target_os = "android")]
pub fn app() -> Option<winit::platform::android::activity::AndroidApp> {
    APP.get().cloned()
}

/// A progress line in the phone's `last-run.log` (crates/horizon-android sends standard error
/// there): what the start reached, with the seconds since the process started, flushed at once
/// so a crash or a kill right after still leaves it. Nothing elsewhere: the desktop has its log.
pub fn progress(line: &str) {
    #[cfg(target_os = "android")]
    {
        use std::io::Write;
        static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
        let since = START.get_or_init(std::time::Instant::now).elapsed();
        let mut err = std::io::stderr().lock();
        let _ = writeln!(err, "[{:>8.3}s] Always and Forever: {line}", since.as_secs_f64());
        let _ = err.flush();
    }
    #[cfg(not(target_os = "android"))]
    let _ = line;
}

/// The event loop for a window: on Android it is built on the activity, elsewhere it is
/// `EventLoop::new()`.
pub fn new_event_loop() -> Result<EventLoop<()>, EventLoopError> {
    #[cfg(target_os = "android")]
    {
        use winit::platform::android::EventLoopBuilderExtAndroid;
        // A controller's events are taken before winit makes touches of them (android_pads.rs).
        crate::android_pads::install();
        let mut builder = EventLoop::builder();
        match app() {
            Some(app) => {
                builder.with_android_app(app);
            }
            None => progress("no activity was handed over: the event loop has no window"),
        }
        progress("event loop: building on the activity's thread");
        let built = builder.build();
        if let Err(e) = &built {
            // winit makes one event loop a process: a second one fails here.
            progress(&format!("event loop: could not be built: {e}"));
        }
        built
    }
    #[cfg(not(target_os = "android"))]
    {
        EventLoop::new()
    }
}
