#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod labels;
mod view;
use eframe::egui::{self, Color32, RichText, ViewportCommand};
use old_tablet_display::Status;
use std::time::Duration;
use tablet_display_desktop::control::Control;

struct App {
    control: Control,
    labels: Option<labels::Labels>,
    page: usize,
    exiting: bool,
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        let control = Control::new();
        view::appearance(ctx, control.prefs.light);
        Self {
            control,
            labels: None,
            page: 0,
            exiting: false,
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let c = &mut self.control;
        c.tick(ctx);
        let before = c.prefs.clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.exiting = true;
        }
        if self.exiting {
            if c.active() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                c.stop();
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
        }
        let mut identify = false;
        let active = c.active();
        let stopping = c.view.status == Status::Stopping || self.exiting;
        egui::TopBottomPanel::bottom("session").show(ctx, |ui| {
            ui.add_space(6.);
            if let Some(e) = &c.save_error {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            ui.horizontal(|ui| {
                ui.add_space(12.);
                ui.vertical(|ui| {
                    ui.strong(c.status().0);
                    if !active && !c.prefs.auto_display && c.found.displays.len() == 1 {
                        ui.label("One active display · mirrors the desktop");
                    } else if active {
                        if let Some(m) = c.view.display {
                            ui.label(format!("DISPLAY{}", m.number));
                        }
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(12.);
                    let label = if stopping {
                        "Stopping…"
                    } else if active {
                        "Stop Display"
                    } else {
                        "Start Display"
                    };
                    let button = egui::Button::new(
                        RichText::new(label)
                            .strong()
                            .size(16.)
                            .color(Color32::from_rgb(4, 25, 42)),
                    )
                    .min_size(egui::vec2(166., 42.))
                    .corner_radius(21)
                    .fill(if active {
                        Color32::from_rgb(255, 168, 164)
                    } else {
                        Color32::from_rgb(106, 218, 253)
                    });
                    if ui.add_enabled(!stopping, button).clicked() {
                        if active { c.stop() } else { c.start() }
                    }
                });
            });
            ui.add_space(6.);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Frame::new().inner_margin(12).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (i, name) in
                                ["Display", "Settings", "Diagnostics"].iter().enumerate()
                            {
                                ui.selectable_value(
                                    &mut self.page,
                                    i,
                                    RichText::new(*name).strong(),
                                );
                            }
                        });
                        ui.add_space(4.);
                        match self.page {
                            1 => view::options(ui, c),
                            2 => view::diagnostics(ui, c),
                            _ => view::dashboard(ui, c, &mut identify),
                        }
                    });
                });
        });
        if identify {
            match labels::Labels::show(&c.found.displays) {
                Ok(labels) => self.labels = Some(labels),
                Err(e) => c.error = Some(e.to_string()),
            }
        }
        if self.labels.as_ref().is_some_and(labels::Labels::expired) {
            self.labels = None;
        }
        if c.prefs.light != before.light {
            view::appearance(ctx, c.prefs.light);
        }
        if c.prefs != before {
            c.changed();
        }
        ctx.request_repaint_after(Duration::from_millis(if stopping {
            60
        } else if active {
            350
        } else {
            700
        }));
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([760., 540.])
            .with_min_inner_size([480., 360.]),
        ..Default::default()
    };
    eframe::run_native(
        "Old Tablet Display",
        options,
        Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx)))),
    )
}
