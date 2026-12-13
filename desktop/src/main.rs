#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod labels;
mod platform;
use platform::{Command, Instance, Tray};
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
    instance: Instance,
    tray: Option<Tray>,
    confirm_close: bool,
    launch: bool,
}

impl App {
    fn new(ctx: &egui::Context, instance: Instance) -> Self {
        let control = Control::new();
        view::appearance(ctx, control.prefs.light);
        let tray = Tray::new(ctx)
            .map_err(|e| {
                platform::error(&format!(
                    "Tray unavailable: {e}. Closing the window will exit."
                ))
            })
            .ok();
        Self {
            instance,
            tray,
            confirm_close: false,
            launch: true,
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
        let mut hide = false;
        let mut open = self.instance.requested();
        if self.launch && ctx.cumulative_frame_nr() > 0 {
            self.launch = false;
            hide = c.prefs.start_hidden && self.tray.is_some();
            if c.prefs.start_stream {
                c.start();
            }
        }
        if let Some(tray) = &mut self.tray {
            tray.set_active(c.active());
            for cmd in tray.actions.try_iter() {
                // Keep winit visibility in sync with the native wake-up, even
                // when Start or Stop was selected from a hidden window.
                open = true;
                match cmd {
                    Command::Open => {}
                    Command::Start if !self.exiting => c.start(),
                    Command::Stop => c.stop(),
                    Command::Exit => self.exiting = true,
                    _ => {}
                }
            }
        }
        if !self.exiting && ctx.input(|i| i.viewport().close_requested()) {
            if self.tray.is_some() && c.prefs.close_to_tray {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                if c.prefs.explained_tray {
                    hide = true;
                } else {
                    self.confirm_close = true;
                }
            } else {
                self.exiting = true;
            }
        }
        if self.confirm_close && !self.exiting {
            egui::Modal::new(egui::Id::new("close")).show(ctx,|ui|{
                ui.set_max_width(360.);
                ui.heading("Keep running in the tray?");
                ui.label("Closing hides the window. Your display stays connected. Click the tray icon to reopen, or right-click it and choose Exit to stop and quit.");
                ui.horizontal(|ui|{
                    if ui.button("Hide in tray").clicked(){hide=true;self.confirm_close=false;c.prefs.explained_tray=true;}
                    if ui.button("Exit now").clicked(){self.exiting=true;}
                    if ui.button("Cancel").clicked(){self.confirm_close=false;}
                });
            });
        }
        if open {
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        } else if hide {
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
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

fn main() {
    if let Err(e) = run() {
        platform::error(&format!("Desktop startup failed: {e}"));
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let Some(instance) = Instance::claim()? else {
        return Ok(());
    };
    let mut options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(platform::icon())
            .with_inner_size([760., 540.])
            .with_min_inner_size([480., 360.]),
        ..Default::default()
    };
    // This control window never uploads the display stream to the UI GPU.
    // Prefer small DX12 allocation blocks over throughput-oriented heaps.
    options.wgpu_options.desired_maximum_frame_latency = Some(1);
    if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup {
        let descriptor = setup.device_descriptor.clone();
        setup.device_descriptor = std::sync::Arc::new(move |adapter| {
            let mut device = descriptor(adapter);
            device.memory_hints = wgpu::MemoryHints::MemoryUsage;
            device
        });
    }
    eframe::run_native(
        "Old Tablet Display",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(&cc.egui_ctx, instance)))),
    )?;
    Ok(())
}
