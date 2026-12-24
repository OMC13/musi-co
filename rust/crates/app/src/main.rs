#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Musi-Co's window. The song, the instruments and the sound engine are in musico-core.
mod app;
mod audio;
mod browser;
mod device;
mod look;
mod mixer;
mod piano;
mod playlist;
mod rack;
mod recorder;
mod settings;
mod top;
mod widgets;
mod windows;

fn main() -> eframe::Result {
    let dirs = musico_core::store::Dirs::find();
    let _ = std::fs::create_dir_all(&dirs.own);
    // a crash leaves a note behind that can be sent with a report
    let log = dirs.own.join("crash.txt");
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |i| {
        let _ = std::fs::write(&log, format!("Musi-Co {}\n{i}\n{}", musico_core::VERSION, std::backtrace::Backtrace::force_capture()));
        before(i);
    }));
    let icon = eframe::egui::IconData { rgba: look::logo_pixels(128), width: 128, height: 128 };
    let opts = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default().with_title("Musi-Co").with_app_id("Musi-Co").with_inner_size([1600.0, 940.0]).with_min_inner_size([960.0, 600.0]).with_maximized(std::env::var_os("MUSICO_SHOT").is_none()).with_icon(icon),
        ..Default::default()
    };
    eframe::run_native("Musi-Co", opts, Box::new(move |cc| Ok(Box::new(app::App::new(cc, dirs)))))
}
