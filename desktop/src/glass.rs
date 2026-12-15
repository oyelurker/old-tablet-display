use eframe::egui::{Color32 as C, *};

pub const ORANGE: C = C::from_rgb(255, 125, 12);

fn texture(ctx: &Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let key = Id::new(name);
    if let Some(handle) = ctx.data(|d| d.get_temp::<TextureHandle>(key)) {
        return handle;
    }
    let pixels = image::load_from_memory(bytes)
        .expect("embedded design asset")
        .into_rgba8();
    let image = ColorImage::from_rgba_unmultiplied(
        [pixels.width() as usize, pixels.height() as usize],
        &pixels,
    );
    let handle = ctx.load_texture(name, image, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(key, handle.clone()));
    handle
}

pub fn artwork(ui: &mut Ui) {
    let t = texture(
        ui.ctx(),
        "screens",
        include_bytes!("../../assets/windows/screens.png"),
    );
    let width = ui.available_width().min(660.);
    ui.image((t.id(), vec2(width, width / t.aspect_ratio())));
}

pub fn backdrop(ui: &Ui) {
    let r = ui.max_rect();
    let t = texture(
        ui.ctx(),
        "glass",
        include_bytes!("../../assets/windows/glass.png"),
    );
    ui.painter().image(
        t.id(),
        r,
        // Sample only the panel interior. The real HWND supplies its outline.
        Rect::from_min_max(pos2(0.023, 0.052), pos2(0.977, 0.932)),
        C::WHITE,
    );
    if !ui.visuals().dark_mode {
        ui.painter().rect_filled(r, 0, C::from_white_alpha(237));
    }
    if !ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false)) {
        ui.painter().rect_stroke(
            r,
            crate::platform::CORNER_RADIUS,
            Stroke::new(1_f32, C::from_white_alpha(150)),
            StrokeKind::Inside,
        );
    }
}

pub fn header(ui: &mut Ui, page: &mut usize) {
    let narrow = ui.available_width() < 740.;
    let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    ui.horizontal(|ui| {
        let t = texture(ui.ctx(), "icon", include_bytes!("../../assets/icon.png"));
        ui.image((t.id(), vec2(32., 32.)));
        let title = ui.add(
            Label::new(
                RichText::new("Old Tablet Display")
                    .heading()
                    .size(if narrow { 16. } else { 20. }),
            )
            .sense(Sense::click_and_drag()),
        );
        let drag = |r: Response| {
            if r.double_clicked() {
                r.ctx.send_viewport_cmd(ViewportCommand::Maximized(!max))
            } else if r.drag_started() {
                r.ctx.send_viewport_cmd(ViewportCommand::StartDrag)
            }
        };
        drag(title);
        if !narrow {
            ui.add_space(18.);
            ui.separator();
            ui.add_space(16.);
            tabs(ui, page);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            for (label, cmd) in [
                ("Close", ViewportCommand::Close),
                ("Maximize", ViewportCommand::Maximized(!max)),
                ("Minimize", ViewportCommand::Minimized(true)),
            ] {
                let (r, resp) = ui.allocate_exact_size(vec2(28., 30.), Sense::click());
                resp.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, label));
                let p = ui.painter();
                let center = r.center();
                let pen = Stroke::new(
                    1.5_f32,
                    if resp.hovered() || resp.has_focus() {
                        ORANGE
                    } else {
                        ui.visuals().text_color()
                    },
                );
                match label {
                    "Close" => {
                        for y in [-7., 7.] {
                            let v = vec2(7., y);
                            p.line_segment([center - v, center + v], pen);
                        }
                    }
                    "Minimize" => {
                        p.hline(r.x_range().shrink(6.), center.y, pen);
                    }
                    _ => {
                        p.rect_stroke(
                            Rect::from_center_size(center, Vec2::splat(14.)),
                            1,
                            pen,
                            StrokeKind::Inside,
                        );
                    }
                }
                if resp.on_hover_text(label).clicked() {
                    ui.ctx().send_viewport_cmd(cmd)
                }
            }
            let (_, r) =
                ui.allocate_exact_size(vec2(ui.available_width(), 30.), Sense::click_and_drag());
            drag(r);
        });
    });
    if narrow {
        ui.horizontal(|ui| tabs(ui, page));
    }
}

fn tabs(ui: &mut Ui, page: &mut usize) {
    for (i, name) in ["Display", "Settings", "Diagnostics"].iter().enumerate() {
        if i > 0 && ui.max_rect().width() > 740. {
            ui.add_space(28.);
        }
        let selected = *page == i;
        let mut text = RichText::new(*name).size(if ui.max_rect().width() < 550. {
            15.
        } else {
            18.
        });
        if selected {
            text = text.strong()
        } else {
            text = text.color(if ui.visuals().dark_mode {
                C::from_gray(189)
            } else {
                C::from_gray(80)
            })
        }
        let r = ui.add(Button::new(text).frame(false));
        if r.clicked() {
            *page = i
        }
        if selected {
            let line = Rect::from_center_size(r.rect.center_bottom() + vec2(0., 5.), vec2(46., 3.));
            for d in 1..6 {
                ui.painter().rect_filled(
                    line.expand(d as f32),
                    8,
                    C::from_rgba_unmultiplied(255, 97, 0, 9),
                );
            }
            ui.painter().rect_filled(line, 2, ORANGE);
        }
    }
}

#[derive(Clone, Copy)]
pub enum Finish {
    Smoke,
    Silver,
    Fire,
}

// Build a rounded gradient from horizontal vertex pairs. The rounded ends
// follow the same profile as the rim at every control width.
pub fn pill(ui: &Ui, r: Rect, finish: Finish, focus: bool) {
    let p = ui.painter();
    let radius = r.height() / 2.;
    let (top, mid, bottom) = match finish {
        Finish::Fire => {
            for d in 1..12 {
                p.rect_filled(
                    r.expand(d as f32),
                    radius + d as f32,
                    C::from_rgba_unmultiplied(255, 92, 0, 5),
                );
            }
            (
                C::from_rgb(255, 132, 14),
                C::from_rgb(149, 53, 0),
                C::from_rgb(234, 91, 0),
            )
        }
        Finish::Silver => (C::from_gray(119), C::from_gray(59), C::from_gray(80)),
        Finish::Smoke if !ui.visuals().dark_mode => {
            (C::WHITE, C::from_gray(223), C::from_gray(248))
        }
        Finish::Smoke => (C::from_gray(52), C::from_gray(24), C::from_gray(38)),
    };
    let mut mesh = Mesh::default();
    for i in 0..=48 {
        let t = i as f32 / 48.;
        let y = r.top() + t * r.height();
        let dx = radius - (radius.powi(2) - (y - r.center().y).powi(2)).max(0.).sqrt();
        let color = if t < 0.55 {
            top.lerp_to_gamma(mid, t / 0.55)
        } else {
            mid.lerp_to_gamma(bottom, (t - 0.55) / 0.45)
        };
        mesh.colored_vertex(pos2(r.left() + dx, y), color);
        mesh.colored_vertex(pos2(r.right() - dx, y), color);
        if i > 0 {
            let a = i * 2;
            mesh.add_triangle(a - 2, a - 1, a);
            mesh.add_triangle(a, a - 1, a + 1);
        }
    }
    p.add(mesh);
    let rim = if focus {
        ORANGE
    } else if matches!(finish, Finish::Fire) {
        C::from_rgb(255, 173, 77)
    } else {
        C::from_white_alpha(109)
    };
    p.rect_stroke(
        r,
        radius,
        Stroke::new(if focus { 2_f32 } else { 1_f32 }, rim),
        StrokeKind::Inside,
    );
    p.hline(
        r.x_range().shrink(radius),
        r.top() + 0.7,
        Stroke::new(1_f32, C::from_white_alpha(150)),
    );
}

pub fn modes(ui: &mut Ui, extend: &mut bool) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.), Sense::hover());
    pill(ui, r, Finish::Smoke, false);
    for (i, label) in ["Mirror", "Extend"].iter().enumerate() {
        let selected = *extend == (i == 1);
        let part = Rect::from_min_size(
            r.min + vec2(i as f32 * r.width() / 2., 0.),
            vec2(r.width() / 2., r.height()),
        );
        let resp = ui.interact(part, ui.id().with(label), Sense::click());
        resp.widget_info(|| {
            WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled(), selected, *label)
        });
        if resp.clicked() {
            *extend = i == 1
        }
        if selected || resp.has_focus() {
            pill(ui, part, Finish::Silver, resp.has_focus());
        }
        let color = if selected || resp.has_focus() {
            C::WHITE
        } else {
            ui.visuals().text_color()
        };
        let p = ui.painter();
        for offset in [vec2(-4., 3.), vec2(4., -3.)] {
            p.rect_stroke(
                Rect::from_center_size(part.center() + vec2(-34., 0.) + offset, vec2(18., 12.)),
                2,
                Stroke::new(1.4_f32, if selected { ORANGE } else { color }),
                StrokeKind::Inside,
            );
        }
        p.text(
            part.center() + vec2(16., 0.),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(17.),
            color,
        );
    }
}

pub fn action(ui: &mut Ui, c: &mut tablet_display_desktop::control::Control, stopping: bool) {
    let active = c.active();
    let label = if stopping {
        "Stopping…"
    } else if active {
        "Stop Display"
    } else {
        "Start Display"
    };
    ui.add_enabled_ui(!stopping && (active || !c.busy()), |ui| {
        let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 54.), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), label));
        pill(
            ui,
            r,
            Finish::Fire,
            response.hovered() || response.has_focus(),
        );
        let p = ui.painter();
        let at = r.center() - vec2(69., 0.);
        if active {
            p.rect_filled(Rect::from_center_size(at, Vec2::splat(15.)), 3, C::WHITE);
        } else {
            p.add(Shape::closed_line(
                vec![at + vec2(-6., -9.), at + vec2(9., 0.), at + vec2(-6., 9.)],
                Stroke::new(2_f32, C::WHITE),
            ));
        }
        p.text(
            r.center() + vec2(14., 0.),
            Align2::CENTER_CENTER,
            label,
            TextStyle::Heading.resolve(ui.style()),
            C::WHITE,
        );
        if response.clicked() {
            if active { c.stop() } else { c.start() }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_pills_respect_the_session_lock() {
        let ctx = Context::default();
        let mut extend = false;
        let mut frame = |enabled: bool, click: Option<f32>| {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400., 100.))),
                ..Default::default()
            };
            if let Some(x) = click {
                let pos = pos2(x, 24.);
                input.events.push(Event::PointerMoved(pos));
                for pressed in [true, false] {
                    input.events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    });
                }
            }
            let _ = ctx.run(input, |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ui.add_enabled_ui(enabled, |ui| modes(ui, &mut extend));
                });
            });
            extend
        };
        frame(true, None);
        assert!(frame(true, Some(300.)));
        frame(false, None);
        assert!(frame(false, Some(90.)));
        frame(true, None);
        assert!(!frame(true, Some(90.)));
    }
}
