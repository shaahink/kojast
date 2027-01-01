//! Where the system says that the window is, for the settings.

use egui::ViewportInfo;

use crate::settings::Place;

/// The place of the window, if it is another than `before`. Nothing while it is minimized or
/// hidden, or if the system does not say: it then has no place that one would go back to.
/// While it fills the screen it goes back to where it was before.
pub fn of(window: &ViewportInfo, before: Option<Place>) -> Option<Place> {
    if window.minimized == Some(true) || window.visible() == Some(false) {
        return None;
    }
    let inner = window.inner_rect?;
    let is_maximized = window.maximized == Some(true) || window.fullscreen == Some(true);
    let now = Place {
        at: window.outer_rect.map(|outer| (outer.min.x, outer.min.y)),
        size: (inner.width(), inner.height()),
        scale: window.native_pixels_per_point.unwrap_or(1.0),
        is_maximized,
    };
    let now = match before {
        Some(before) if is_maximized => Place {
            is_maximized,
            ..before
        },
        _ => now,
    };
    (before != Some(now)).then_some(now)
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Rect, pos2};

    #[test]
    fn a_window_that_fills_the_screen_goes_back_to_where_it_was() {
        let inner = Rect::from_min_max(pos2(18.0, 40.0), pos2(918.0, 540.0));
        let mut window = ViewportInfo {
            outer_rect: Some(Rect::from_min_max(pos2(10.0, 10.0), pos2(926.0, 548.0))),
            inner_rect: Some(inner),
            native_pixels_per_point: Some(1.5),
            ..ViewportInfo::default()
        };
        let there = Place {
            at: Some((10.0, 10.0)),
            size: (900.0, 500.0),
            scale: 1.5,
            is_maximized: false,
        };
        assert_eq!(of(&window, None), Some(there));
        assert_eq!(of(&window, Some(there)), None);

        window.maximized = Some(true);
        window.inner_rect = Some(Rect::from_min_max(pos2(0.0, 30.0), pos2(1920.0, 1040.0)));
        let filling = Place {
            is_maximized: true,
            ..there
        };
        assert_eq!(of(&window, Some(there)), Some(filling));
        assert_eq!(of(&window, Some(filling)), None);

        // One that is not on the screen has no place.
        window.minimized = Some(true);
        assert_eq!(of(&window, Some(there)), None);
        assert_eq!(of(&ViewportInfo::default(), None), None);
    }
}
