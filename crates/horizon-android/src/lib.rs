//! Always and Forever on Android: the library Android's NativeActivity loads.
//!
//! The phone's launcher screen (packaging/android/java, `LauncherActivity`) signs in with Ely.by,
//! writes the session file and `launch-args.txt` into the app's own storage, and opens
//! `GameActivity`, a NativeActivity whose `android_main` is here. It reads the arguments, points
//! the game at the app's folders, sends the game's output to `last-run.log` (the launcher shows
//! it after a crash), and runs the game on a thread with the stack the game needs.
#![cfg(target_os = "android")]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use winit::platform::android::activity::AndroidApp;

/// This build's game folder (worlds, options, servers) and settings folder (`HORIZON_HOME`).
const GAME_DIR: &str = "game-26.4.1";
const HOME_DIR: &str = "home-26.4.1";
/// Its imported game files, when the launcher screen names none.
const RESOURCES_DIR: &str = "resources-26.4.1";

/// Written by the launcher screen: one argument per line.
const LAUNCH_ARGS: &str = "launch-args.txt";
/// The game's standard output and error, kept for the launcher screen.
const LAST_RUN_LOG: &str = "last-run.log";
/// Written when the game panics; the launcher screen shows it and deletes it.
const CRASH_NOTE: &str = "crash.txt";

/// The stack every Rust thread without a size of its own gets, `android_main`'s among them.
/// android-activity starts `android_main` with std's default (2 MiB), and the game builds itself
/// and its world renderer in frames of about a megabyte each. std reads `RUST_MIN_STACK` once, at
/// the first thread it starts, so it is set when Android loads this library ([`SET_MIN_STACK`]),
/// before NativeActivity's `onCreate` starts `android_main`'s thread. Starling sets the same from
/// Java before loading its library (StarlingActivity.loadGame); here it needs no Java.
const MIN_STACK_BYTES: usize = 64 * 1024 * 1024;

/// Runs when the library is loaded (`dlopen` runs `.init_array`), before any thread of ours.
#[used]
#[unsafe(link_section = ".init_array")]
static SET_MIN_STACK: extern "C" fn() = set_min_stack;

extern "C" fn set_min_stack() {
    if std::env::var_os("RUST_MIN_STACK").is_none() {
        // SAFETY: the library is being loaded; none of its threads runs yet, and Java's own
        // threads don't read the environment while `System.loadLibrary` runs.
        unsafe { std::env::set_var("RUST_MIN_STACK", MIN_STACK_BYTES.to_string()) };
    }
}

/// android-activity calls it on its own thread, the one whose looper the activity's events come
/// to. winit's event loop must poll that looper from this same thread (android-activity asserts
/// "Application tried to poll events from non-main thread"), so the game runs right here, not on
/// a thread of its own: the earlier build started it on a new thread, whose first event-loop poll
/// panicked, and the activity sat on its empty (grey) window.
#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    let private = app
        .internal_data_path()
        .unwrap_or_else(|| PathBuf::from("/data/local/tmp/always-and-forever"));
    let _ = std::fs::create_dir_all(&private);
    redirect_output(&private.join(LAST_RUN_LOG));
    horizon_client::android_host::progress("android_main: started");
    let crash = private.join(CRASH_NOTE);
    std::panic::set_hook(Box::new(move |info| {
        let text = format!("{info}\n\n{}", std::backtrace::Backtrace::force_capture());
        eprintln!("Always and Forever crashed: {text}");
        let _ = std::fs::write(&crash, text);
    }));
    horizon_client::android_host::progress(&format!(
        "stack: RUST_MIN_STACK={:?}, this thread's stack {}",
        std::env::var("RUST_MIN_STACK").ok(),
        thread_stack_bytes().map_or_else(|| "unknown".to_owned(), |b| format!("{} MiB", b >> 20))
    ));

    let args = launch_args(&private);
    // Minecraft 26.4.1's own folders: the 26.3 build (libhorizon_android_263.so) keeps `game` and
    // `home`, and the launcher screen starts this one's as a copy of them (LauncherActivity).
    let game = private.join(GAME_DIR);
    let home = private.join(HOME_DIR);
    let _ = std::fs::create_dir_all(&game);
    let _ = std::fs::create_dir_all(&home);
    // The launcher screen's first-switch copy of the 26.3 folders: every file in them must be
    // ours to write, as the world upgrade and saves rewrite them in place. Only this build's own
    // folders (game-26.4.1, home-26.4.1); the 26.3 build's `game` and `home` are never touched.
    for folder in [&game, &home] {
        let fixed = repair_writable(folder, 0);
        if fixed > 0 {
            horizon_client::android_host::progress(&format!(
                "made {fixed} files and folders writable again in {}",
                folder.display()
            ));
        }
    }
    render_settings(&private);
    // SAFETY: no other thread of ours runs yet; the game reads these afterwards.
    unsafe {
        std::env::set_var("HORIZON_HOME", &home);
        std::env::set_var("HORIZON_PRIVATE", &private);
        std::env::set_var("HORIZON_TELEMETRY_URL", "off");
        std::env::set_var("HORIZON_NO_DISCORD", "1");
    }
    if let Err(error) = std::env::set_current_dir(&game) {
        eprintln!(
            "Always and Forever: cannot enter {}: {error}",
            game.display()
        );
    }
    eprintln!("Always and Forever: starting with {args:?}");

    pad_describer(&app);
    horizon_client::android_host::set_app(app);
    horizon_client::android_host::progress("starting the game on the activity's thread");
    let result = std::panic::catch_unwind(move || horizon_game::main_with_args(args));
    match result {
        Ok(()) => horizon_client::android_host::progress("the game ended"),
        Err(_) => horizon_client::android_host::progress("the game panicked (see crash.txt)"),
    }
    // A finished game ends the process, so the next start is a fresh one (winit makes one event
    // loop per process). `_exit`, not `process::exit`: exit's thread-local destructors would detach
    // this thread from Java while android-activity still holds it attached, which jni turns into a
    // panic (the "left: 2, right: 0" crash on closing).
    use std::io::Write;
    let _ = std::io::stdout().flush();
    let _ = std::io::stderr().flush();
    // SAFETY: ends the process at once; nothing of ours needs to run after this.
    unsafe { libc::_exit(0) }
}

/// Gives the app (owner) read and write on every file under `dir`, and read, write and enter on
/// every folder, where a mode lacked them. Links are not followed. Returns how many it changed.
fn repair_writable(dir: &Path, depth: u32) -> usize {
    use std::os::unix::fs::PermissionsExt;
    let mut fixed = 0;
    let want = |meta: &std::fs::Metadata| if meta.is_dir() { 0o700 } else { 0o600 };
    if let Ok(meta) = std::fs::symlink_metadata(dir)
        && meta.is_dir()
        && meta.permissions().mode() & 0o700 != 0o700
        && std::fs::set_permissions(dir, std::fs::Permissions::from_mode(meta.permissions().mode() | 0o700)).is_ok()
    {
        fixed += 1;
    }
    if depth > 64 {
        return fixed;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return fixed;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            fixed += repair_writable(&path, depth + 1);
        } else {
            let mode = meta.permissions().mode();
            let need = want(&meta);
            if mode & need != need
                && std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode | need)).is_ok()
            {
                fixed += 1;
            }
        }
    }
    fixed
}

/// Rendering choices for this phone, as environment variables the renderer reads at start.
///
/// Always and Forever (Android, 2026-12-26): on Seth's Adreno 660 (Vulkan) the 26.4.1 build drew
/// scrambled terrain (giant stretched faces, wrong textures, floating shards) where the 26.3
/// build (d667149) drew it right. Since d667149 upstream added the 12-byte "narrow" terrain
/// records (#27397, Dec 23; also far tiles and water records) and single-pass subgroup scans in
/// GPU Culling (#25688); desktop Vulkan players report the same stretched faces and black patches
/// since then (upstream #28198, still open; upstream's own precaution is wide vertices on Windows
/// Vulkan, #28323). So on Android the renderer now keeps d667149's terrain layout (compact
/// records, not narrow: `HORIZON_NARROW_QUADS`, gfx.rs `narrow_allowed`) and does not offer GPU
/// Culling (`HORIZON_ANDROID_GPU_CULLING`, gpu_culling.rs `supported`).
///
/// To try other choices without a new APK, the launcher's Settings > Graphics (Minecraft 26.4.1)
/// switches write `render-settings.txt` in the app's files folder, one `HORIZON_NAME=value` a
/// line, e.g.
/// `HORIZON_NARROW_QUADS=1` (narrow records back on), `HORIZON_ANDROID_GPU_CULLING=1` (GPU
/// Culling offered again), `HORIZON_PACKED_QUADS=0` (wide vertices, as upstream does on Windows
/// Vulkan; more memory) or `HORIZON_GPU_CULL=0` (no occlusion culling). Lines naming anything but a
/// `HORIZON_` variable are ignored.
fn render_settings(private: &Path) {
    let text = std::fs::read_to_string(private.join("render-settings.txt")).unwrap_or_default();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        let (name, value) = (name.trim(), value.trim());
        if !name.starts_with("HORIZON_")
            || !name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
        {
            continue;
        }
        eprintln!("Always and Forever: render-settings.txt sets {name}={value}");
        // SAFETY: no other thread of ours runs yet; the game reads these afterwards.
        unsafe { std::env::set_var(name, value) };
    }
}

/// The calling thread's stack size, for the log.
fn thread_stack_bytes() -> Option<usize> {
    // SAFETY: `attr` is filled by pthread_getattr_np before it is read, and destroyed after.
    unsafe {
        let mut attr: libc::pthread_attr_t = std::mem::zeroed();
        if libc::pthread_getattr_np(libc::pthread_self(), &mut attr) != 0 {
            return None;
        }
        let mut size = 0usize;
        let ok = libc::pthread_attr_getstacksize(&attr, &mut size) == 0;
        libc::pthread_attr_destroy(&mut attr);
        ok.then_some(size)
    }
}

/// The launcher screen's arguments, or the folders alone when it wrote none.
fn launch_args(private: &Path) -> Vec<OsString> {
    let text = std::fs::read_to_string(private.join(LAUNCH_ARGS)).unwrap_or_default();
    let mut args: Vec<OsString> = text
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.is_empty())
        .map(OsString::from)
        .collect();
    if !args.iter().any(|a| a == "--resources") {
        args.push("--resources".into());
        args.push(private.join(RESOURCES_DIR).into_os_string());
    }
    if !args.iter().any(|a| a == "--game-dir") {
        args.push("--game-dir".into());
        args.push(private.join(GAME_DIR).into_os_string());
    }
    if !args.iter().any(|a| a == "--fullscreen") {
        args.push("--fullscreen".into());
    }
    args
}

/// The Java VM, for [`describe_pad`].
static VM: std::sync::OnceLock<jni::JavaVM> = std::sync::OnceLock::new();

/// Hands the game what Android knows of a controller (horizon_client::android_pads), which needs
/// JNI and so `unsafe`, which the game's crate forbids.
fn pad_describer(app: &AndroidApp) {
    // SAFETY: android-activity's pointer is the process's JavaVM, valid for its whole life.
    match unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) } {
        Ok(vm) => {
            let _ = VM.set(vm);
            horizon_client::android_pads::set_describer(describe_pad);
        }
        Err(e) => eprintln!("Always and Forever: no Java VM for controllers: {e}"),
    }
}

/// `InputDevice.getDevice(id)`'s name and USB ids; `None` once Android no longer knows it.
fn describe_pad(device: i32) -> Option<horizon_client::android_pads::PadInfo> {
    use jni::objects::{JString, JValue};
    let vm = VM.get()?;
    // The game's thread is android-activity's, already attached: this attaches nothing then.
    let mut jenv = vm.attach_current_thread_permanently().ok()?;
    let found = jenv.with_local_frame(8, |jenv| -> jni::errors::Result<_> {
        let pad = jenv
            .call_static_method(
                "android/view/InputDevice",
                "getDevice",
                "(I)Landroid/view/InputDevice;",
                &[JValue::Int(device)],
            )?
            .l()?;
        if pad.is_null() {
            return Ok(None);
        }
        let name = JString::from(
            jenv.call_method(&pad, "getName", "()Ljava/lang/String;", &[])?
                .l()?,
        );
        let name: String = if name.is_null() {
            String::new()
        } else {
            jenv.get_string(&name)?.into()
        };
        let vendor = jenv.call_method(&pad, "getVendorId", "()I", &[])?.i()?;
        let product = jenv.call_method(&pad, "getProductId", "()I", &[])?.i()?;
        let id = |v: i32| u16::try_from(v).ok().filter(|v| *v != 0);
        Ok(Some(horizon_client::android_pads::PadInfo {
            name,
            vendor: id(vendor),
            product: id(product),
        }))
    });
    match found {
        Ok(found) => found,
        Err(e) => {
            if jenv.exception_check().unwrap_or(false) {
                let _ = jenv.exception_clear();
            }
            eprintln!("Always and Forever: controller {device}: {e}");
            // Not known to be gone: a failed call must not disconnect a pad that is there.
            Some(horizon_client::android_pads::PadInfo {
                name: format!("Controller {device}"),
                ..Default::default()
            })
        }
    }
}

/// Sends standard output and error to `path`, replacing the last run's.
fn redirect_output(path: &Path) {
    use std::os::fd::AsRawFd;
    let Ok(file) = std::fs::File::create(path) else {
        return;
    };
    let fd = file.as_raw_fd();
    // SAFETY: dup2 onto the standard descriptors; `file` stays open until both are duplicated.
    unsafe {
        libc::dup2(fd, libc::STDOUT_FILENO);
        libc::dup2(fd, libc::STDERR_FILENO);
    }
}
