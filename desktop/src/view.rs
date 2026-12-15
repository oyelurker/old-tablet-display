use crate::glass;
use eframe::egui::{Color32 as C, *};
use old_tablet_display::{Monitor, Status};
use tablet_display_desktop::control::Control;
use tablet_display_desktop::settings::{Quality, Settings};

pub fn system_font(ctx: &Context) {
    let Some(windows) = std::env::var_os("WINDIR") else {
        return;
    };
    let Ok(data) = std::fs::read(std::path::PathBuf::from(&windows).join("Fonts/segoeui.ttf"))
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
    let mut heading = fonts.families[&FontFamily::Proportional].clone();
    if let Ok(data) = std::fs::read(std::path::PathBuf::from(windows).join("Fonts/seguisb.ttf")) {
        fonts.font_data.insert(
            "Segoe UI Semibold".into(),
            FontData::from_owned(data).into(),
        );
        heading.insert(0, "Segoe UI Semibold".into());
    }
    let family = FontFamily::Name("Heading".into());
    fonts.families.insert(family.clone(), heading);
    ctx.set_fonts(fonts);
    ctx.style_mut(|s| {
        s.text_styles
            .insert(TextStyle::Heading, FontId::new(22., family));
    });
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
        C::from_rgb(17, 17, 18)
    };
    style.window_fill = style.panel_fill;
    style.menu_corner_radius = CornerRadius::same(20);
    style.window_corner_radius = CornerRadius::same(22);
    style.widgets.noninteractive.corner_radius = CornerRadius::same(18);
    style.widgets.inactive.weak_bg_fill = if light {
        C::from_rgb(220, 228, 240)
    } else {
        C::from_rgb(45, 45, 46)
    };
    style.selection.bg_fill = if light {
        C::from_rgb(173, 224, 250)
    } else {
        C::from_rgb(135, 58, 6)
    };
    for widget in [
        &mut style.widgets.inactive,
        &mut style.widgets.hovered,
        &mut style.widgets.active,
        &mut style.widgets.open,
    ] {
        widget.corner_radius = CornerRadius::same(24);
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
        s.spacing.menu_margin = Margin::same(9);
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
        C::from_rgb(155, 62, 0)
    } else {
        C::from_rgb(255, 125, 12)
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
        ui.allocate_exact_size(vec2(ui.available_width(), 32.), Sense::click());
    if response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    response.widget_info(|| {
        WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *checked, label)
    });
    let track = Rect::from_center_size(pos2(rect.right() - 20., rect.center().y), vec2(40., 22.));
    let color = if *checked {
        glass::ORANGE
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
        pos2(rect.left(), rect.center().y - text.size().y / 2.),
        text,
        C::WHITE,
    );
    if response.has_focus() {
        painter.rect_stroke(
            rect.expand(3.),
            8,
            Stroke::new(2_f32, accent(!ui.visuals().dark_mode)),
            StrokeKind::Outside,
        );
    }
}

fn device(ui: &mut Ui, c: &mut Control) {
    ui.vertical_centered(|ui| {
        if ui.available_width() >= 380. {
            glass::artwork(ui);
        }
        let (status, hint) = c.status();
        let connected = c.found.viewer.is_some();
        ui.label(RichText::new(&c.found.device).heading().size(25.));
        if connected {
            ui.label(
                RichText::new("●  Connected via USB").color(if c.prefs.light {
                    C::from_rgb(0, 100, 35)
                } else {
                    C::from_rgb(98, 234, 119)
                }),
            );
        }
        if c.active() || !connected || c.error.is_some() {
            ui.strong(status);
            ui.label(hint);
        }
        if c.view.status == Status::Streaming {
            ui.label(format!(
                "{:.1} fps  ·  {:.2} Mbps",
                c.view.stats.fps,
                c.view.stats.bps as f64 / 1e6
            ));
        }
    });
}
fn usb_setup(ui: &mut Ui, c: &mut Control) {
    use tablet_display_desktop::control::Viewer;
    ui.horizontal_wrapped(|ui| {
        if c.found.devices.len()<=1 && c.selected.is_none() {
            ui.add_space(((ui.available_width()-294.)/2.).max(0.));
        }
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
    if ui
        .add_enabled(!c.active() && !c.busy(), Button::new("Refresh"))
        .clicked()
    {
        c.refresh();
        c.driver = None;
    }
    ui.menu_button("USB help",|ui|{ui.set_max_width(320.);
        ui.label("1. Unlock the tablet. Use a USB data cable directly connected to the PC.");
        ui.label("2. In Settings → About tablet → Software information, tap Build number seven times. Enter your PIN if prompted.");
        ui.label("3. In Developer options enable USB debugging. Accept the authorization prompt only for a PC you trust.");
        ui.label("4. If no tablet appears, try another cable or port. Check Device Manager for an unknown Android device and install your manufacturer's USB driver. Refresh after reconnecting.");
        ui.hyperlink_to("Android OEM driver guide","https://developer.android.com/studio/run/oem-usb");
        ui.label("5. Choose the tablet, install or open the viewer, check the selected display and press Start Display.");
    });
    });
    if let Some((id, action)) = c.consent.clone() {
        if c.found.target.as_ref() != Some(&id) || c.found.viewer != Some(action) {
            c.consent = None;
        } else {
            glass::panel(ui).show(ui,|ui|{
                ui.strong(format!("{} on {id}?",action.label()));
                ui.label("Install signed viewer 0.2.1 over USB? Playback may pause. Older debug builds need a one-time manual uninstall, which deletes viewer data. This app never uninstalls it.");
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
}

fn quality(ui: &mut Ui, s: &mut Settings, size: Option<(u32, u32)>) {
    ui.label(RichText::new("Quality").size(17.));
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::click());
    response.widget_info(|| {
        WidgetInfo::labeled(WidgetType::ComboBox, ui.is_enabled(), s.quality.name())
    });
    glass::pill(ui, rect, glass::Finish::Smoke, response.has_focus());
    let p = ui.painter();
    let color = ui.visuals().text_color();
    p.text(
        rect.left_center() + vec2(20., 0.),
        Align2::LEFT_CENTER,
        s.quality.name(),
        FontId::proportional(17.),
        color,
    );
    let arrow = rect.right_center() - vec2(22., 0.);
    p.add(Shape::line(
        vec![
            arrow - vec2(6., 3.),
            arrow + vec2(0., 3.),
            arrow + vec2(6., -3.),
        ],
        Stroke::new(1.5_f32, color),
    ));
    if let Ok(cfg) = s.config() {
        let size = match (cfg.max_long_edge, cfg.width, cfg.height) {
            (Some(edge), _, _) => format!("{edge}px"),
            (_, Some(w), Some(h)) => format!("{w} × {h}"),
            _ => size.map_or_else(|| "Native".into(), |(w, h)| format!("{w} × {h}")),
        };
        p.text(
            arrow - vec2(20., 0.),
            Align2::RIGHT_CENTER,
            format!("{size} · {} fps", cfg.rate.fps),
            FontId::proportional(14.),
            color,
        );
    }
    let frame = Frame::popup(ui.style()).corner_radius(23).inner_margin(8);
    Popup::menu(&response)
        .frame(frame)
        .gap(6.)
        .width(rect.width())
        .layout(Layout::top_down_justified(Align::Center))
        .show(|ui| {
            ui.set_width(rect.width() - frame.total_margin().sum().x);
            ui.spacing_mut().item_spacing.y = 4.;
            for q in [
                Quality::High,
                Quality::Balanced,
                Quality::BatterySaver,
                Quality::Custom,
            ] {
                let option = ui.add_sized(
                    [ui.available_width(), 36.],
                    Button::selectable(s.quality == q, RichText::new(q.name()).size(16.))
                        .corner_radius(18),
                );
                if option.clicked() {
                    s.quality = q;
                    ui.close();
                }
            }
        });
    if let Ok(cfg) = s.config() {
        response.on_hover_text(format!(
            "{} Mbps target · {} fps maximum",
            cfg.rate.bps / 1_000_000,
            cfg.rate.fps
        ));
    }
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

pub fn dashboard(ui: &mut Ui, c: &mut Control, identify: &mut bool, stopping: bool) {
    let width = ui.available_width();
    if width >= 730. {
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(
                vec2(width * 0.53, 0.),
                Layout::top_down(Align::Min),
                |ui| {
                    device(ui, c);
                    usb_setup(ui, c);
                },
            );
            ui.add_space(width * 0.035);
            ui.vertical(|ui| setup(ui, c, identify, stopping));
        });
    } else {
        ui.vertical_centered(|ui| {
            ui.strong(&c.found.device);
            ui.label(c.status().1);
        });
        usb_setup(ui, c);
        setup(ui, c, identify, stopping);
    }
}
fn setup(ui: &mut Ui, c: &mut Control, identify: &mut bool, stopping: bool) {
    let active = c.active();
    ui.label(RichText::new("Display setup").heading().size(30.));
    ui.add_space(7.);
    ui.label(RichText::new("Display mode").size(17.));
    ui.add_enabled_ui(!active && !c.busy(), |ui| {
        let before = c.prefs.auto_display;
        glass::modes(ui, &mut c.prefs.auto_display);
        if !before && c.prefs.auto_display {
            c.driver = None;
        }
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
            if !matches!(c.driver, Some(Ok(Driver::Enabled(_)))) {
                ui.label(message);
            }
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
    ui.add_space(12.);
    let extend = c.prefs.auto_display;
    ui.add_enabled_ui(!active, |ui| {
        quality(
            ui,
            &mut c.prefs,
            if active {
                c.view.output_size.map(|(w, h)| (w as u32, h as u32))
            } else if extend {
                c.found.native_size
            } else {
                None
            },
        )
    });
    ui.add_space(14.);
    switch(ui, &mut c.prefs.touch, "Touch input");
    ui.add_space(24.);
    glass::action(ui, c, stopping);
    if !active {
        return;
    }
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
                        input.events.push(Event::Key {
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
