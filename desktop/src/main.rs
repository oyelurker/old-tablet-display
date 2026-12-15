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
    hidden: bool,
}

impl App {
    fn new(instance: Instance) -> Self {
        let control = Control::new();
        let tray = Tray::new()
            .map_err(|e| {
                platform::error(&format!(
                    "Tray unavailable: {e}. Closing the window will exit."
                ))
            })
            .ok();
        Self {
            instance,
            confirm_close: false,
            hidden: !control.pending && control.prefs.start_hidden && tray.is_some(),
            tray,
            control,
            labels: None,
            page: 0,
            exiting: false,
        }
    }
}

impl App {
    fn commands(&mut self) -> bool {
        // Route setup through the same teardown as Exit in the tray.
        if self.instance.setup_exit() {
            self.exiting = true;
        }
        let mut open = self.instance.requested();
        if let Some(tray) = &mut self.tray {
            for cmd in tray.actions.try_iter() {
                match cmd {
                    Command::Open => open = true,
                    Command::Start if !self.exiting => self.control.start(),
                    Command::Stop => self.control.stop(),
                    Command::Restore if !self.exiting => {
                        open = true;
                        if self.control.active() {
                            self.control.stop()
                        } else {
                            self.control.display_action(false)
                        }
                    }
                    Command::Exit => self.exiting = true,
                    _ => {}
                }
            }
            tray.set_active(self.control.active());
        }
        open
    }
    fn update(&mut self, ctx: &egui::Context) {
        let open = self.commands();
        let c = &mut self.control;
        c.tick(ctx);
        let before = c.prefs.clone();
        let mut hide = false;
        if !self.exiting && ctx.input(|i| i.viewport().close_requested()) {
            if c.recovering {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            } else if self.tray.is_some() && c.prefs.close_to_tray {
                if c.prefs.explained_tray {
                    hide = true;
                } else {
                    ctx.send_viewport_cmd(ViewportCommand::CancelClose);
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
                    if ui.add_enabled(!c.recovering,egui::Button::new("Hide in tray")).clicked(){hide=true;self.confirm_close=false;c.prefs.explained_tray=true;}
                    if ui.button("Exit now").clicked(){self.exiting=true;}
                    if ui.button("Cancel").clicked(){self.confirm_close=false;}
                });
            });
        }
        if open {
            self.hidden = false;
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::Focus);
        } else if hide {
            self.hidden = true;
            self.labels = None;
            if c.prefs != before {
                c.changed();
            }
            c.save();
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if self.exiting {
            if c.active() || c.recovering {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                c.stop();
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
        }
        if self.hidden && !self.exiting {
            return;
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
                    if ui
                        .add_enabled(!stopping && (active || !c.busy()), button)
                        .clicked()
                    {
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
                        if let Some(request) = c.pairing() {
                            ui.group(|ui| {
                                ui.heading(format!("Pair tablet   {:08}", request.code));
                                ui.label("Compare both screens. Approve only if all eight digits match.");
                                ui.horizontal(|ui| {
                                    if ui.button("Reject").clicked() {
                                        c.answer_pairing(request, false);
                                    }
                                    if ui.button("Codes match").clicked() {
                                        c.answer_pairing(request, true);
                                    }
                                });
                            });
                        } else if active && c.view.viewer_rejected {
                            ui.label("Viewer rejected. Stop Display, update to viewer 0.2.0 and start again.");
                        }
                        if c.pending {
                            ui.strong("A previous session left a saved display layout.");
                            if ui
                                .add_enabled(
                                    !c.busy(),
                                    egui::Button::new("Restore Previous Display Layout"),
                                )
                                .clicked()
                            {
                                c.display_action(false)
                            }
                        }
                        if let Some(message) = &c.display_feedback {
                            ui.label(message);
                        }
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
    let app = std::rc::Rc::new(std::cell::RefCell::new(App::new(instance)));
    if !app.borrow().control.pending && app.borrow().control.prefs.start_stream {
        app.borrow_mut().control.start();
    }
    loop {
        {
            let mut app = app.borrow_mut();
            if app.exiting {
                break;
            }
            if app.hidden {
                let requested = app.instance.wait()?;
                app.control.drain();
                if app.commands() || requested || app.control.pairing().is_some() {
                    app.hidden = false;
                }
                continue;
            }
        }
        let state = app.clone();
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
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(setup) = &mut options.wgpu_options.wgpu_setup
        {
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
            Box::new(move |cc| {
                view::system_font(&cc.egui_ctx);
                view::appearance(&cc.egui_ctx, state.borrow().control.prefs.light);
                Ok(Box::new(Window(state)))
            }),
        )?;
        if !app.borrow().hidden {
            break;
        }
    }
    Ok(())
}

// The engine and notification icon outlive the graphics surface.
struct Window(std::rc::Rc<std::cell::RefCell<App>>);
impl eframe::App for Window {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.0.borrow_mut().update(ctx);
    }
}
