#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Musi-Co's window. The song, the instruments and the sound engine are in musico-core.
mod app;
mod art;
mod assist;
mod audio;
mod bidi;
mod browser;
mod cloud;
mod device;
mod help;
mod look;
mod net;
mod sounds;
mod mcp;
mod menus;
mod midi;
mod mixer;
mod pads;
mod piano;
mod projects;
mod playlist;
mod rack;
mod recorder;
mod voice;
mod looper;
mod settings;
mod shelf;
mod top;
mod update;
mod viz;
mod vst;
mod widgets;
mod windows;

fn main() -> eframe::Result {
    // the same program is also the process a plugin runs in
    let args: Vec<String> = std::env::args().collect();
    match (args.get(1).map(String::as_str), args.get(2)) {
        (Some("--plugin"), Some(mem)) => std::process::exit(vst::child::run(mem)),
        (Some("--mcp"), _) => std::process::exit(mcp::run(&musico_core::store::Dirs::find())),
        (Some("--probe"), Some(path)) => std::process::exit(vst::child::probe(path)),
        _ => {}
    }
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
        viewport: eframe::egui::ViewportBuilder::default().with_title("Musi-Co").with_decorations(false).with_app_id("Musi-Co").with_inner_size([1600.0, 940.0]).with_min_inner_size([960.0, 600.0]).with_maximized(std::env::var_os("MUSICO_SHOT").is_none()).with_icon(icon),
        ..Default::default()
    };
    // a song that was double-clicked
    let song = args.get(1).map(std::path::PathBuf::from).filter(|p| p.is_file());
    let r = eframe::run_native("Musi-Co", opts, Box::new(move |cc| { top::frame(cc); let mut a = app::App::new(cc, dirs); if let Some(p) = song { a.import(&p); } Ok(Box::new(a)) }));
    update::finish();
    r
}
