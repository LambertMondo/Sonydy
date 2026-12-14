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
        .h(px(22.0))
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
