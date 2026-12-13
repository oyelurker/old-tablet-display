#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([760., 540.])
            .with_min_inner_size([480., 360.]),
        ..Default::default()
    };
    eframe::run_simple_native("Old Tablet Display", options, |ctx, _| {
        eframe::egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Old Tablet Display");
        });
    })
}
