//! Where the system says that the window is, for the settings, and back to there.

use egui::{ViewportCommand, ViewportInfo, pos2};

use crate::platform::screens;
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

/// What brings a window that was just made back to where one was the last time. Nothing if
/// no screen is there any more: then it stays where the system put it. The size is given to
/// the window when it is made.
///
/// Not before the window is there: a place is in points, and what a point is on that
/// screen was kept with it, while the system takes the points of a window to be made for
/// those of its first screen.
pub fn back_to(place: Place, pixels_per_point: f32) -> Vec<ViewportCommand> {
    let Some((x, y)) = place.at else {
        return Vec::new();
    };
    let in_pixels = |points: f32| points * place.scale;
    let (at, size) = ((in_pixels(x), in_pixels(y)), place.size);
    if !screens::shows(at, (in_pixels(size.0), in_pixels(size.1))) {
        return Vec::new();
    }
    let at = pos2(at.0 / pixels_per_point, at.1 / pixels_per_point);
    let mut commands = vec![ViewportCommand::OuterPosition(at)];
    if place.is_maximized {
        // The move has ended that, and it fills the screen that it is on now.
        commands.push(ViewportCommand::Maximized(true));
    }
    commands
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

    #[test]
    fn a_window_goes_back_to_its_pixels_whatever_a_point_is_now() {
        let mut place = Place {
            at: Some((100.0, 40.0)),
            size: (900.0, 500.0),
            scale: 1.5,
            is_maximized: false,
        };
        let moved = ViewportCommand::OuterPosition(pos2(150.0, 60.0));
        assert_eq!(back_to(place, 1.0), [moved]);
        let moved = || ViewportCommand::OuterPosition(pos2(100.0, 40.0));
        assert_eq!(back_to(place, 1.5), [moved()]);
        place.is_maximized = true;
        let fills = ViewportCommand::Maximized(true);
        assert_eq!(back_to(place, 1.5), [moved(), fills]);
        place.at = None;
        assert_eq!(back_to(place, 1.5), []);
    }
}
