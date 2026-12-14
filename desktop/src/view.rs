use eframe::egui::{self, Color32 as C, *};
use old_tablet_display::{Monitor, Status};
use tablet_display_desktop::control::Control;
use tablet_display_desktop::settings::{Quality, Settings};

pub fn system_font(ctx: &Context) {
    let Some(windows) = std::env::var_os("WINDIR") else {
        return;
    };
    let Ok(data) = std::fs::read(std::path::PathBuf::from(windows).join("Fonts/segoeui.ttf"))
    else {
        return;
    };
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("Segoe UI".into(), FontData::from_owned(data).into());
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Segoe UI".into());
    ctx.set_fonts(fonts);
}

pub fn appearance(ctx: &Context, light: bool) {
    let mut style = if light {
        Visuals::light()
    } else {
        Visuals::dark()
    };
    style.panel_fill = if light {
        C::from_rgb(245, 248, 253)
    } else {
        C::from_rgb(16, 19, 31)
    };
    style.window_fill = style.panel_fill;
    style.widgets.inactive.weak_bg_fill = if light {
        C::from_rgb(220, 228, 240)
    } else {
        C::from_rgb(40, 47, 68)
    };
    style.selection.bg_fill = if light {
        C::from_rgb(173, 224, 250)
    } else {
        C::from_rgb(31, 82, 111)
    };
    for widget in [
        &mut style.widgets.inactive,
        &mut style.widgets.hovered,
        &mut style.widgets.active,
        &mut style.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(10);
    }
    style.widgets.hovered.bg_stroke = Stroke::new(1.5_f32, accent(light));
    style.widgets.active.bg_stroke = Stroke::new(2_f32, accent(light));
    style.override_text_color = Some(if light {
        C::from_rgb(24, 39, 58)
    } else {
        C::from_rgb(235, 241, 252)
    });
    ctx.set_visuals(style);
    ctx.style_mut(|s| {
        s.spacing.interact_size = vec2(40., 30.);
        s.spacing.item_spacing = vec2(12., 10.);
        s.spacing.button_padding = vec2(12., 6.);
        s.animation_time = 0.;
        s.text_styles
            .insert(TextStyle::Body, FontId::proportional(15.));
        s.text_styles
            .insert(TextStyle::Button, FontId::proportional(15.));
    });
}
fn accent(light: bool) -> C {
    if light {
        C::from_rgb(0, 87, 123)
    } else {
        C::from_rgb(134, 238, 255)
    }
}

fn monitor(m: Monitor) -> String {
    let r = m.bounds;
    format!(
        "DISPLAY{}   ·   {} × {}{}",
        m.number,
        r.right - r.left,
        r.bottom - r.top,
        if m.primary() { "   Primary" } else { "" }
    )
}

fn switch(ui: &mut Ui, checked: &mut bool, label: &str) {
    let text = ui.painter().layout_no_wrap(
        label.to_owned(),
        TextStyle::Body.resolve(ui.style()),
        ui.visuals().text_color(),
    );
    let (rect, mut response) =
        ui.allocate_exact_size(vec2(50. + text.size().x, 32.), Sense::click());
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *checked, label)
    });
    let track = Rect::from_center_size(pos2(rect.left() + 20., rect.center().y), vec2(40., 22.));
    let color = if *checked {
        C::from_rgb(16, 136, 182)
    } else {
        C::from_rgb(93, 105, 128)
    };
    let painter = ui.painter();
    painter.rect_filled(track, 11, color);
    painter.rect_stroke(
        track,
        11,
        Stroke::new(1_f32, C::from_white_alpha(110)),
        StrokeKind::Inside,
    );
    painter.circle_filled(
        pos2(
            track.center().x + if *checked { 9. } else { -9. },
            track.center().y,
        ),
        8.,
        C::WHITE,
    );
    painter.galley(
        pos2(rect.left() + 50., rect.center().y - text.size().y / 2.),
        text,
        C::WHITE,
    );
    if response.has_focus() || response.hovered() {
        painter.rect_stroke(
            rect.expand(3.),
            8,
            Stroke::new(2_f32, accent(!ui.visuals().dark_mode)),
            StrokeKind::Outside,
        );
    }
}

fn screens(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(196., 96.), Sense::hover());
    let p = ui.painter_at(r);
    let at = |x, y| r.min + vec2(x, y);
    let stroke = Stroke::new(2_f32, C::from_rgb(166, 181, 210));
    p.line_segment([at(63., 76.), at(63., 89.)], stroke);
    p.line_segment([at(44., 89.), at(82., 89.)], stroke);
    for (x, y, w, h) in [(2., 4., 124., 74.), (110., 36., 82., 54.)] {
        let rect = Rect::from_min_size(at(x, y), vec2(w, h));
        p.rect_filled(rect, 6, C::from_rgb(9, 16, 34));
        p.rect_stroke(rect, 6, stroke, StrokeKind::Inside);
        for i in 0..20 {
            let pts = (0..36)
                .map(|j| {
                    let t = j as f32 / 35.;
                    let wave = 0.58 + 0.21 * (t * 4.3 + 0.7).sin() - i as f32 * 0.012;
                    at(x + 6. + (w - 12.) * t, y + h * wave)
                })
                .collect::<Vec<_>>();
            p.add(Shape::line(
                pts,
                Stroke::new(1.5_f32, C::from_rgb(65 + i * 3, 88 + i * 8, 238)),
            ));
        }
    }
}

fn device(ui: &mut Ui, c: &Control) {
    let light = c.prefs.light;
    let card = if light {
        C::from_rgb(222, 235, 249)
    } else {
        C::from_rgb(31, 42, 67)
    };
    egui::Frame::new()
        .fill(card)
        .stroke(Stroke::new(
            1_f32,
            if light {
                C::from_rgb(157, 178, 202)
            } else {
                C::from_rgb(80, 104, 137)
            },
        ))
        .corner_radius(18)
        .inner_margin(18)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                if ui.available_width() > 535. {
                    screens(ui);
                    ui.add_space(14.);
                }
                ui.vertical(|ui| {
                    let (status, hint) = c.status();
                    ui.label(
                        RichText::new(status.to_uppercase())
                            .size(12.)
                            .strong()
                            .color(accent(light)),
                    );
                    ui.label(RichText::new(&c.found.device).size(21.).strong());
                    if c.view.status == Status::Streaming {
                        let size = c
                            .view
                            .output_size
                            .map(|(w, h)| format!("{w} × {h}"))
                            .unwrap_or_default();
                        ui.label(format!(
                            "{size}   ·   {:.1} fps   ·   {:.2} Mbps measured",
                            c.view.stats.fps,
                            c.view.stats.bps as f64 / 1e6
                        ));
                    } else {
                        ui.label(hint);
                    }
                });
            });
        });
}

fn usb_setup(ui: &mut Ui, c: &mut Control) {
    use tablet_display_desktop::control::Viewer;
    ui.horizontal_wrapped(|ui| {
        if c.found.devices.len() > 1 || c.selected.is_some() {
            let mut choice = c.selected.clone();
            ui.add_enabled_ui(!c.active() && !c.busy(), |ui| {
                ComboBox::from_id_salt("usb")
                    .selected_text(choice.as_deref().unwrap_or("Choose USB tablet"))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut choice, None, "Auto · one tablet");
                        for dev in &c.found.devices {
                            ui.selectable_value(
                                &mut choice,
                                Some(dev.serial.clone()),
                                format!("{} · {}", dev.serial, dev.state),
                            );
                        }
                    });
            });
            if choice != c.selected {
                c.choose(choice)
            }
            if c.active() && c.found.devices.len() > 1 {
                ui.label("Stop to change tablet.");
            }
        }
        if c.busy() {
            ui.spinner();
            ui.label("Waiting for tablet…");
        } else if let (Some(action), Some(id)) = (c.found.viewer, c.found.target.clone()) {
            if ui.button(action.label()).clicked() {
                if action == Viewer::Open {
                    c.viewer_action(id, action, ui.ctx().clone())
                } else {
                    c.consent = Some((id, action))
                }
            }
        }
    });
    if let Some((id, action)) = c.consent.clone() {
        if c.found.target.as_ref() != Some(&id) || c.found.viewer != Some(action) {
            c.consent = None;
        } else {
            ui.group(|ui|{
                ui.strong(format!("{} on {id}?",action.label()));
                ui.label("Install signed viewer 0.1.4 over USB? Playback may pause. Older debug builds need a one-time manual uninstall, which deletes viewer data. This app never uninstalls it.");
                ui.horizontal(|ui|{
                    if ui.button("Cancel").clicked(){c.consent=None;}
                    if ui.button("Confirm installation").clicked(){
                        c.consent=None;
                        c.viewer_action(id,action,ui.ctx().clone());
                    }
                });
            });
        }
    }
    if let Some(msg) = &c.feedback {
        ui.label(msg);
    }
    ui.collapsing("USB setup and driver help",|ui|{
        ui.label("1. Unlock the tablet. Use a USB data cable directly connected to the PC.");
        ui.label("2. In Settings → About tablet → Software information, tap Build number seven times. Enter your PIN if prompted.");
        ui.label("3. In Developer options enable USB debugging. Accept the authorization prompt only for a PC you trust.");
        ui.label("4. If no tablet appears, try another cable or port. Check Device Manager for an unknown Android device and install your manufacturer's USB driver. Refresh after reconnecting.");
        ui.hyperlink_to("Android OEM driver guide","https://developer.android.com/studio/run/oem-usb");
        ui.label("5. Choose the tablet, install or open the viewer, check the selected display and press Start Display.");
    });
}

fn quality(ui: &mut Ui, s: &mut Settings) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Quality");
        egui::ComboBox::from_id_salt("preset")
            .selected_text(s.quality.name())
            .width(148.)
            .show_ui(ui, |ui| {
                for q in [
                    Quality::High,
                    Quality::Balanced,
                    Quality::BatterySaver,
                    Quality::Custom,
                ] {
                    ui.selectable_value(&mut s.quality, q, q.name());
                }
            });
        if let Ok(cfg) = s.config() {
            let size = match (cfg.max_long_edge, cfg.width, cfg.height) {
                (Some(edge), _, _) => format!("{edge}px long edge"),
                (_, Some(w), Some(h)) => format!("{w} × {h}"),
                _ => "Native".into(),
            };
            ui.label(format!(
                "{size}   ·   {} Mbps target   ·   {} fps max",
                cfg.rate.bps / 1_000_000,
                cfg.rate.fps
            ));
        }
    });
    if s.quality == Quality::Custom {
        ui.horizontal_wrapped(|ui| {
            ui.label("Width");
            ui.add(DragValue::new(&mut s.width).range(2..=4096).speed(2.));
            ui.label("Height");
            ui.add(DragValue::new(&mut s.height).range(2..=4096).speed(2.));
            ui.add(DragValue::new(&mut s.mbps).range(1..=100).suffix(" Mbps"));
            ui.add(DragValue::new(&mut s.fps).range(1..=120).suffix(" fps"));
        });
    }
}

pub fn dashboard(ui: &mut Ui, c: &mut Control, identify: &mut bool) {
    let active = c.active();
    device(ui, c);
    usb_setup(ui, c);
    ui.add_space(4.);
    ui.add_enabled_ui(!active && !c.busy(), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Display mode");
            ui.selectable_value(&mut c.prefs.auto_display, false, "Mirror");
            if ui
                .selectable_value(&mut c.prefs.auto_display, true, "Extend")
                .clicked()
            {
                c.driver = None;
            }
            if ui.button("Refresh").clicked() {
                c.refresh();
                c.driver = None;
            }
        });
    });
    if c.prefs.auto_display {
        use old_tablet_display::display::Driver;
        if active {
            ui.label("Extend - virtual display");
        } else {
            let message = match &c.driver {
                None => "Checking Virtual Display Driver...",
                Some(Ok(Driver::Enabled(_))) => {
                    "Virtual Display Driver ready. Extend uses the tablet's landscape size when supported."
                }
                Some(Ok(Driver::Disabled)) => {
                    "Enable Virtual Display Driver in Device Manager, then refresh."
                }
                Some(Ok(Driver::Absent)) => {
                    "Extend needs Virtual Display Driver. Mirror works without installing anything."
                }
                Some(Ok(Driver::Unverified)) => {
                    "Could not verify the installed driver signature. Check the driver package."
                }
                Some(Ok(Driver::Ambiguous)) => {
                    "Multiple Virtual Display Driver adapters found. Keep one enabled and refresh."
                }
                Some(Ok(Driver::Fault)) => {
                    "Check Virtual Display Driver in Device Manager and refresh."
                }
                Some(Err(_)) => "Could not check display drivers. Refresh to retry.",
            };
            ui.label(message);
            if !matches!(c.driver, Some(Ok(Driver::Enabled(_)))) {
                ui.add_enabled_ui(!c.busy(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if matches!(c.driver, Some(Ok(Driver::Absent)))
                            && ui.button("Install Virtual Display Driver").clicked()
                        {
                            c.driver_consent = true
                        }
                        if ui.button("Use Mirror Mode Instead").clicked() {
                            c.prefs.auto_display = false;
                            c.prefs.display = None;
                        }
                    });
                });
            }
        }
    } else {
        ui.horizontal_wrapped(|ui| {
            let selected = match c.prefs.display {
                None => c
                    .view
                    .display
                    .filter(|_| active)
                    .map(monitor)
                    .unwrap_or_else(|| "Primary display".into()),
                Some(n) => c
                    .found
                    .displays
                    .iter()
                    .find(|m| m.number == n)
                    .copied()
                    .map(monitor)
                    .unwrap_or_else(|| format!("DISPLAY{n} · inactive")),
            };
            ui.add_enabled_ui(!active, |ui| {
                ComboBox::from_id_salt("display")
                    .width(260.)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut c.prefs.display, None, "Primary display");
                        for &m in &c.found.displays {
                            ui.selectable_value(&mut c.prefs.display, Some(m.number), monitor(m));
                        }
                    });
            });
            if ui
                .add_enabled(!c.found.displays.is_empty(), Button::new("Identify"))
                .clicked()
            {
                *identify = true;
            }
        });
    }
    if c.driver_consent {
        eframe::egui::Modal::new(eframe::egui::Id::new("driver_install")).show(ui.ctx(),|ui|{
            ui.set_max_width(360.);
            ui.heading("Install Virtual Display Driver?");
            ui.label("Download Virtual Driver Control 2.0.1 (x64) from GitHub, verify its hash and publisher, then open setup. In Dashboard choose Download & install and approve Windows elevation. Your screens may flicker. Refresh after installation.");
            ui.horizontal(|ui|{
                if ui.button("Download and open setup").clicked(){c.driver_consent=false;c.display_action(true)}
                if ui.button("Cancel").clicked(){c.driver_consent=false}
            });
        });
    }
    ui.separator();
    ui.add_enabled_ui(!active, |ui| quality(ui, &mut c.prefs));
    ui.separator();
    switch(ui, &mut c.prefs.touch, "Touch input");
    let touch = if !c.prefs.touch {
        "Off"
    } else if c.view.touch_connected {
        "Connected"
    } else {
        "Waiting"
    };
    let encoder = c.view.encoder.unwrap_or(if c.prefs.hardware {
        "Prefer hardware"
    } else {
        "Software"
    });
    ui.label(format!("Touch: {touch}     ·     Encoder: {encoder}"));
}

pub fn options(ui: &mut Ui, c: &mut Control) {
    ui.heading("Settings");
    ui.add_enabled(
        !c.active(),
        Checkbox::new(
            &mut c.prefs.hardware,
            "Prefer hardware encoding (fall back to software)",
        ),
    );
    ui.checkbox(&mut c.prefs.light, "Light theme");
    ui.separator();
    ui.strong("When you open Old Tablet Display");
    ui.checkbox(&mut c.prefs.start_hidden, "Start in the system tray");
    ui.checkbox(&mut c.prefs.start_stream, "Start streaming on launch");
    ui.checkbox(
        &mut c.prefs.close_to_tray,
        "Keep running in the tray when the window closes",
    );
    ui.label("Use Exit in the tray menu to stop the display and quit.");
    ui.separator();
    ui.label("Settings and recent logs are stored in %LOCALAPPDATA%\\OldTabletDisplay.");
}

pub fn diagnostics(ui: &mut Ui, c: &Control) {
    ui.heading("Diagnostics");
    if let Some(error) = &c.view.error {
        ui.label(error);
    }
    if ui.button("Copy session log").clicked() {
        ui.ctx()
            .copy_text(c.logs.iter().cloned().collect::<Vec<_>>().join("\n"));
    }
    ui.label("Recent activity · newest first · Unix timestamps");
    for line in c.logs.iter().rev() {
        ui.monospace(line);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_and_space_operate_switches_in_order() {
        for light in [false, true] {
            let ctx = Context::default();
            appearance(&ctx, light);
            let mut touch = true;
            let mut extend = false;
            let mut frame = |key: Option<Key>| {
                let mut input = RawInput::default();
                if let Some(key) = key {
                    for pressed in [true, false] {
                        input.events.push(egui::Event::Key {
                            key,
                            physical_key: None,
                            pressed,
                            repeat: false,
                            modifiers: Modifiers::NONE,
                        });
                    }
                }
                let _ = ctx.run(input, |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        switch(ui, &mut touch, "Touch input");
                        switch(ui, &mut extend, "Switch to Extend automatically");
                    });
                });
                (touch, extend)
            };
            frame(None);
            frame(Some(Key::Tab));
            frame(None);
            assert_eq!(frame(Some(Key::Space)), (false, false));
            frame(Some(Key::Tab));
            frame(None);
            assert_eq!(frame(Some(Key::Space)), (false, true));
        }
    }
}
