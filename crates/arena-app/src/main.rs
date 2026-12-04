mod app;

use app::ArenaClientApp;

fn main() -> eframe::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("arena_app=info")
        .init();

    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1024.0, 720.0])
            .with_min_inner_size([360.0, 560.0])
            .with_title("Arena Unofficially — FOSS Client"),
        ..Default::default()
    };

    eframe::run_native(
        "Arena Unofficially",
        native_options,
        Box::new(|cc| Ok(Box::new(ArenaClientApp::new(cc)))),
    )
}
