#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod glass;
mod labels;
mod platform;
use platform::{Command, Instance, Tray};
mod view;
use eframe::egui::{self, ViewportCommand};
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
        let page = &mut self.page;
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
        egui::CentralPanel::default().frame(egui::Frame::NONE).show(ctx, |ui|{
            glass::backdrop(ui);
            let r=ui.max_rect();
            let pad=egui::vec2(r.width()*0.042,r.height()*0.034);
            ui.scope_builder(egui::UiBuilder::new().max_rect(r.shrink2(pad)),|ui|{
                glass::header(ui,page);
                ui.add_space(22.);
                egui::ScrollArea::vertical().id_salt(*page).auto_shrink([false,false]).show(ui,|ui|{
                    egui::Frame::new().inner_margin(10).show(ui,|ui|{
                        if let Some(e)=&c.save_error{ui.colored_label(ui.visuals().error_fg_color,e);}
                        if let Some(request) = c.pairing() {
                            glass::panel(ui).show(ui,|ui| {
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
                            ui.label("Viewer rejected. Stop Display, update to viewer 0.2.1 and start again.");
                        }
                        if c.pending {
                            glass::panel(ui).show(ui, |ui| {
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
                            });
                        }
                        if let Some(message) = &c.display_feedback {
                            ui.label(message);
                        }
                        match *page {
                            1 => view::options(ui, c),
                            2 => view::diagnostics(ui, c),
                            _ => view::dashboard(ui, c, &mut identify,stopping),
                        }
                        if *page!=0 && active {glass::action(ui,c,stopping);}
                    });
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
                .with_decorations(false)
                .with_inner_size([1036., 552.])
                .with_resizable(false)
                .with_maximize_button(false),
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
                Ok(Box::new(Window(state, Default::default())))
            }),
        )?;
        if !app.borrow().hidden {
            break;
        }
    }
    Ok(())
}

// The engine and notification icon outlive the graphics surface.
struct Window(std::rc::Rc<std::cell::RefCell<App>>, platform::Outline);
impl eframe::App for Window {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.1.sync(ctx, frame);
        self.0.borrow_mut().update(ctx);
    }
}
