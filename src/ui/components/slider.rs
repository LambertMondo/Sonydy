use crate::theme::ThemePalette;
use gpui::{
    canvas, div, prelude::*, px, relative, Bounds, ElementId, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, Window,
};
use std::cell::Cell;
use std::rc::Rc;

/// Slider interactif (clic + glisser) qui mesure automatiquement sa largeur réelle via `canvas`.
pub fn interactive_slider<F>(
    id: impl Into<ElementId>,
    ratio: f32,
    palette: &ThemePalette,
    on_change: F,
) -> impl IntoElement
where
    F: Fn(f32, &mut Window, &mut gpui::App) + 'static,
{
    waveform_slider(id, ratio, palette, None, on_change)
}

pub fn waveform_slider<F>(
    id: impl Into<ElementId>,
    ratio: f32,
    palette: &ThemePalette,
    wave: Option<Rc<crate::audio::waveform::Envelope>>,
    on_change: F,
) -> impl IntoElement
where
    F: Fn(f32, &mut Window, &mut gpui::App) + 'static,
{
    let colors = (palette.accent, palette.text_secondary);
    let clamped = ratio.clamp(0.0, 1.0);
    let bounds_cell: Rc<Cell<Bounds<Pixels>>> = Rc::new(Cell::new(Bounds::default()));
    let bounds_measure = Rc::clone(&bounds_cell);
    let bounds_down = Rc::clone(&bounds_cell);
    let bounds_move = Rc::clone(&bounds_cell);

    let on_change = Rc::new(on_change);
    let on_down = Rc::clone(&on_change);
    let on_move = Rc::clone(&on_change);

    let compute_ratio = |x: Pixels, bounds: Bounds<Pixels>| -> Option<f32> {
        let w = f32::from(bounds.size.width);
        if w <= 1.0 {
            return None;
        }
        let rel = (f32::from(x) - f32::from(bounds.origin.x)) / w;
        Some(rel.clamp(0.0, 1.0))
    };

    div()
        .id(id)
        .relative()
        .w_full()
        .h(px(if wave.is_some() { 38. } else { 22. }))
        .flex()
        .items_center()
        .cursor_pointer()
        // Calque invisible qui capture les bornes exactes après layout
        .child(
            canvas(
                move |bounds, _, _| {
                    bounds_measure.set(bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .when(wave.is_none(), |d| {
            d
                // Piste de fond + remplissage actif
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(4.5))
                        .rounded(px(999.0))
                        .bg(palette.slider_track)
                        .when(clamped > 0.002, |d| {
                            d.child(
                                div()
                                    .h_full()
                                    .w(relative(clamped))
                                    .rounded(px(999.0))
                                    .bg(palette.accent),
                            )
                        }),
                )
                // Curseur circulaire positionné proportionnellement
                .child(
                    div()
                        .absolute()
                        .left(relative(clamped))
                        .ml(px(-6.0))
                        .size(px(12.0))
                        .rounded(px(999.0))
                        .bg(palette.text_primary)
                        .border_1()
                        .border_color(palette.border_strong),
                )
        })
        .when_some(wave, |d, bars| {
            d.child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let width = f32::from(bounds.size.width);
                        let count = (width / 4.).floor().max(1.) as usize;
                        let step = width / count as f32;
                        let h = f32::from(bounds.size.height);
                        for i in 0..count {
                            let height = 3. + (h - 4.) * bars.bar(i, count);
                            let x = i as f32 * step;
                            let rect = Bounds::new(
                                bounds.origin + gpui::point(px(x), px((h - height) * 0.5)),
                                gpui::size(px(2.4), px(height)),
                            );
                            let color = if (i as f32) <= clamped * count as f32 {
                                colors.0
                            } else {
                                colors.1
                            };
                            window.paint_quad(gpui::fill(rect, color).corner_radii(px(1.2)));
                        }
                    },
                )
                .size_full(),
            )
        })
        .on_mouse_down(MouseButton::Left, move |ev: &MouseDownEvent, window, cx| {
            if let Some(r) = compute_ratio(ev.position.x, bounds_down.get()) {
                on_down(r, window, cx);
            }
        })
        .on_mouse_move(move |ev: &MouseMoveEvent, window, cx| {
            if ev.pressed_button == Some(MouseButton::Left)
                && let Some(r) = compute_ratio(ev.position.x, bounds_move.get())
            {
                on_move(r, window, cx);
            }
        })
}

fn volume_at(y: f32, top: f32, height: f32) -> f32 {
    (1. - (y - top) / height.max(1.)).clamp(0., 1.)
}

pub fn vertical_volume(
    ratio: f32,
    palette: &ThemePalette,
    change: impl Fn(f32, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let bounds = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let zone = bounds.clone();
    let update = Rc::new(move |y: Pixels, cx: &mut gpui::App| {
        let b = bounds.get();
        change(volume_at(y.into(), b.origin.y.into(), b.size.height.into()), cx);
    });
    let drag = update.clone();
    let ratio = ratio.clamp(0., 1.);
    div().id("vertical-volume").relative().w_full().h(px(120.)).flex()
        .justify_center().cursor_pointer()
        .child(canvas(move |b, _, _| zone.set(b), |_,_,_,_|{}).absolute().inset_0())
        .child(div().relative().w(px(5.)).h_full().bg(palette.slider_track).rounded_full()
            .child(div().absolute().bottom_0().w_full().h(relative(ratio)).rounded_full().bg(palette.accent))
            .child(div().absolute().left(px(-4.5)).bottom(relative(ratio)).mb(px(-7.))
                .size(px(14.)).rounded_full().bg(palette.text_primary)))
        .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
            cx.stop_propagation();
            update(ev.position.y, cx);
        })
        .on_mouse_move(move |ev, _, cx| {
            if ev.pressed_button == Some(MouseButton::Left) {
                drag(ev.position.y, cx);
            }
        })
}

#[test]
fn vertical_volume_has_silent_bottom_and_full_top() {
    assert_eq!(volume_at(0., 10., 120.), 1.);
    assert_eq!(volume_at(70., 10., 120.), 0.5);
    assert_eq!(volume_at(155., 10., 120.), 0.);
}
