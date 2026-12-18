use gpui::{Animation, AnyElement, Window, div, prelude::*};
use std::time::{Duration, Instant};

pub fn enter(ms: u64) -> Animation {
    Animation::new(Duration::from_millis(ms)).with_easing(|t| 1. - (1. - t).powi(3))
}

// Store the linear phase so a quick reversal continues from the current position.
struct Transition<T> {
    last: Instant,
    phase: f32,
    open: bool,
    visible: Option<T>,
}

impl<T> Transition<T> {
    fn advance(&mut self, now: Instant, open: bool) -> f32 {
        let elapsed = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        // Elapsed time belongs to the previous direction, including idle time.
        let duration = if self.open { 0.24 } else { -0.16 };
        self.open = open;
        self.phase = (self.phase + elapsed / duration).clamp(0., 1.);
        self.phase * self.phase * (3. - 2. * self.phase)
    }
}

/// Retain the last content only for the exit, with its controls blocked.
pub fn overlay<T: Clone + 'static>(
    window: &mut Window,
    id: &'static str,
    content: Option<&T>,
    render: impl FnOnce(&T, f32) -> AnyElement,
) -> Option<AnyElement> {
    window.with_global_id(id.into(), |key, window| {
        window.with_element_state(key, |previous: Option<Transition<T>>, window| {
            let now = Instant::now();
            let mut state = previous.unwrap_or(Transition {
                last: now,
                phase: 0.,
                open: false,
                visible: None,
            });
            let t = state.advance(now, content.is_some());
            if let Some(value) = content {
                state.visible = Some(value.clone());
            } else if state.phase == 0. {
                state.visible = None;
            }
            let layer = state.visible.as_ref().map(|value| {
                if state.phase < 1. || content.is_none() {
                    window.request_animation_frame();
                }
                div()
                    .absolute()
                    .inset_0()
                    .overflow_hidden()
                    .child(render(value, t))
                    .when(content.is_none(), |d| {
                        d.child(div().absolute().inset_0().occlude())
                    })
                    .into_any_element()
            });
            (layer, state)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_reverses_from_current_position_and_settles_after_idle() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut state = Transition::<()> {
            last: start,
            phase: 0.,
            open: false,
            visible: None,
        };
        assert_eq!(state.advance(at(1000), true), 0.);
        assert_eq!(state.advance(at(1120), false), 0.5);
        assert_eq!(state.advance(at(1160), true), 0.15625);
        assert_eq!(state.advance(at(1400), true), 1.);
        assert_eq!(state.advance(at(5000), false), 1.);
        assert_eq!(state.advance(at(5080), false), 0.5);
        assert_eq!(state.advance(at(5160), false), 0.);
    }
}
