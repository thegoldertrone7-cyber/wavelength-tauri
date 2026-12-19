pub mod api;
pub mod art;
pub mod audio;
pub mod bridge;
pub mod desktop;
pub mod diag;
pub mod generator;
pub mod lyrics;
pub mod store;
pub mod sync;
pub mod tools;
pub mod updater;

use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const PORT: u16 = 47823;

fn public_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(|p| p.join("public"))
        .unwrap_or_else(|| PathBuf::from("public"))
}

fn data_dir() -> PathBuf {
    std::env::var("WL_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| store::default_data_dir())
}

fn boot(
    dir: PathBuf,
    public: PathBuf,
    shell: Option<(tauri::AppHandle, bool)>,
) -> Result<(), String> {
    let store = store::Store::open(&dir)?;
    // Windows: fetch yt-dlp / ffmpeg / ffprobe into the data folder if they are not already available.
    tools::init(&dir);
    tools::ensure_async();
    // An explicit WL_DATA_DIR is a test or a second profile: keep it isolated
    // instead of adopting the real library from another folder.
    if std::env::var_os("WL_DATA_DIR").is_none() {
        if let Some(from) = store.recover_library() {
            println!("restored the library from {}", from.display());
        }
    }
    let state = Arc::new(api::AppState::new(store));
    api::resume_sync_host(state.clone());
    if let Some((handle, updater_ready)) = shell {
        state.updater.set_log_dir(dir.clone());
        state.updater.attach(handle, updater_ready);
    }
    let app = api::router(state, public.clone());
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async move {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", PORT))
            .await
            .map_err(|e| format!("bind 127.0.0.1:{PORT}: {e}"))?;
        println!("wavelength core on http://127.0.0.1:{PORT} (public: {})", public.display());
        axum::serve(listener, app).await.map_err(|e| e.to_string())
    })
}

/// (width, height, min width, min height, maximised) in logical pixels, chosen from the primary monitor.
fn fit_window(app: &tauri::App) -> (f64, f64, f64, f64, bool) {
    let (mut w, mut h) = (1280.0_f64, 840.0_f64);
    let (mut min_w, mut min_h) = (900.0_f64, 620.0_f64);
    let mut maximize = false;
    if let Ok(Some(m)) = app.primary_monitor() {
        let scale = m.scale_factor().max(0.5);
        let size = m.size();
        let (lw, lh) = (size.width as f64 / scale, size.height as f64 / scale);
        if lw > 200.0 && lh > 200.0 {
            // The taskbar / dock / panel and the title bar take roughly 110 logical pixels of height.
            let (usable_w, usable_h) = ((lw - 24.0).max(480.0), (lh - 110.0).max(400.0));
            w = w.min(usable_w);
            h = h.min(usable_h);
            min_w = min_w.min(w);
            min_h = min_h.min(h);
            maximize = lh < 900.0 || lw < 1400.0;
        }
    }
    (w, h, min_w, min_h, maximize)
}

pub fn run() {
    diag::install_panic_hook(data_dir());
    // WebKitGTK's DMA-BUF renderer is the usual cause of blank windows and web-process crashes on Linux: it violates
    // Wayland's acquire-point rule on Hyprland and can SIGSEGV in NVIDIA's EGL/GBM path. Turning it off costs little.
    // An explicit setting from the user always wins. The launcher script reads these variables before exec so they
    // reach WebKit in every session; setting them here alone can be too late for an early web-process spawn.
    #[cfg(target_os = "linux")]
    {
        for (k, v) in [("WEBKIT_DISABLE_DMABUF_RENDERER", "1")] {
            if std::env::var_os(k).is_none() {
                std::env::set_var(k, v);
            }
        }
        // Software compositing is the safest mode for WebKitGTK, but it is also what stops <video> from drawing (the
        // themed video in the full-screen player stays black or empty), so it is not forced by default. Anyone whose
        // window still goes blank or closes can set WL_SAFE_RENDER=1 to turn software compositing back on; an explicit
        // WEBKIT_DISABLE_COMPOSITING_MODE from the user always wins.
        if std::env::var_os("WL_SAFE_RENDER").is_some()
            && std::env::var_os("WL_GPU").is_none()
            && std::env::var_os("WEBKIT_DISABLE_COMPOSITING_MODE").is_none()
        {
            std::env::set_var("WEBKIT_DISABLE_COMPOSITING_MODE", "1");
        }
        // NVIDIA's explicit sync is a known cause of WebKitGTK freezing or crashing on Wayland.
        if std::path::Path::new("/proc/driver/nvidia/version").exists()
            && std::env::var_os("__NV_DISABLE_EXPLICIT_SYNC").is_none()
        {
            std::env::set_var("__NV_DISABLE_EXPLICIT_SYNC", "1");
        }
    }
    // WebView2 slows timers in a minimised or covered window, which delays end-of-song detection and the media
    // buttons. Wavelength plays through its own engine, so the page's timers have to keep their pace.
    #[cfg(windows)]
    {
        if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
            std::env::set_var(
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                "--disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows",
            );
        }
    }
    let headless = std::env::args().any(|a| a == "--headless")
        || std::env::var("WL_HEADLESS").is_ok();

    if headless {
        if let Err(e) = boot(data_dir(), public_dir(), None) {
            eprintln!("wavelength core: {e}");
            std::process::exit(1);
        }
        return;
    }

    let dev_public = public_dir();
    let dev_data = data_dir();

    // The updater plugin refuses to start without a public key, so it is only
    // registered when tauri.conf.json has one (release builds). A local build
    // without a key simply reports "Updates are not set up in this build".
    let context = tauri::generate_context!();
    let updater_ready = updater::configured(context.config());
    let mut builder = tauri::Builder::default();
    if updater_ready {
        builder = builder.plugin(tauri_plugin_updater::Builder::new().build());
    }

    builder
        .setup(move |app| {
            use tauri::Manager;
            let data = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| dev_data.clone());
            let resource_public = app
                .path()
                .resource_dir()
                .ok()
                .map(|r| r.join("public"))
                .filter(|p| p.join("index.html").is_file());
            let public = resource_public.unwrap_or_else(|| dev_public.clone());

            let public_for_server = public.clone();
            let handle = app.handle().clone();
            let shell = (app.handle().clone(), updater_ready);
            std::thread::spawn(move || {
                if let Err(e) = boot(data, public_for_server, Some(shell)) {
                    eprintln!("wavelength core: {e}");
                    handle.exit(1);
                }
            });

            // Wait until the core is listening, then create the window so the
            // first load never races the server.
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(8) {
                if TcpStream::connect(("127.0.0.1", PORT)).is_ok() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(60));
            }

            let url = format!("http://127.0.0.1:{PORT}");
            // Size the window for the screen it opens on. A fixed 1280x840 window is taller than the usable area of
            // a 1080p display at 150% scaling (1280x720 logical) and of most laptops, which pushed the player bar
            // and the bottom of every page off-screen on Windows. Small screens get a maximised window instead.
            let (win_w, win_h, win_min_w, win_min_h, maximize) = fit_window(app);
            // Hyprland sizes and places windows itself. A large minimum size makes a tiled window spill out of its
            // tile, and a GTK title bar there is dead weight. WL_DECORATIONS=1 brings the title bar back.
            let hyprland = cfg!(target_os = "linux") && std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some();
            let (win_min_w, win_min_h, maximize) = if hyprland {
                (360.0, 420.0, false)
            } else {
                (win_min_w, win_min_h, maximize)
            };
            let decorations = !hyprland || std::env::var_os("WL_DECORATIONS").is_some();
            let window = tauri::WebviewWindowBuilder::new(
                app,
                "main",
                tauri::WebviewUrl::External(url.parse().expect("valid url")),
            )
            .title("Wavelength")
            .inner_size(win_w, win_h)
            .min_inner_size(win_min_w, win_min_h)
            .maximized(maximize)
            .center()
            .resizable(true)
            .decorations(decorations)
            // The app is dark by default; without this the window flashes white before the page paints, and the
            // title bar stays light. The page corrects the frame to match its theme once it loads.
            .theme(Some(tauri::Theme::Dark))
            .background_color(tauri::window::Color(11, 11, 12, 255))
            .build()?;
            #[cfg(windows)]
            let hwnd = window.hwnd().ok().map(|h| h.0 as *mut std::ffi::c_void);
            #[cfg(not(windows))]
            let hwnd: Option<*mut std::ffi::c_void> = None;
            desktop::init(app.handle().clone(), hwnd);
            Ok(())
        })
        .run(context)
        .expect("error while running Wavelength");
}
