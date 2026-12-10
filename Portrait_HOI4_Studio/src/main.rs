#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use eframe::egui;
use portrait_hoi4_studio::assets::load_app_icon_rgba;
use portrait_hoi4_studio::ui::PortraitStudioApp;

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Portrait HOI4 Studio")
        .with_inner_size([1240.0, 760.0])
        .with_min_inner_size([900.0, 620.0])
        .with_drag_and_drop(true);

    if let Some((rgba, w, h)) = load_app_icon_rgba() {
        viewport = viewport.with_icon(egui::IconData {
            rgba,
            width: w,
            height: h,
        });
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };

    eframe::run_native(
        "Portrait HOI4 Studio",
        options,
        Box::new(|cc| Ok(Box::new(PortraitStudioApp::new(cc)))),
    )
}
