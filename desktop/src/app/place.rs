//! Where the system says that the window is, for the settings, and back to there.

use egui::{ViewportCommand, ViewportInfo, pos2};

use crate::platform::screens;
use crate::settings::Place;

/// The place of the window, if it is another than `before`. Nothing while it is minimized or
/// hidden, or if the system does not say: it then has no place that one would go back to.
/// While it fills the screen it goes back to where it was before.
///
/// `zoom` is the toolkit's own (Ctrl and plus), which makes every point larger and is gone at
/// the next start: the place is kept in points as they are without it.
pub fn of(window: &ViewportInfo, zoom: f32, before: Option<Place>) -> Option<Place> {
    if window.minimized == Some(true) || window.visible() == Some(false) {
        return None;
    }
    let inner = window.inner_rect?;
    let is_maximized = window.maximized == Some(true) || window.fullscreen == Some(true);
    let whole = |points: f32| points * zoom;
    let now = Place {
        at: window
            .outer_rect
            .map(|outer| (whole(outer.min.x), whole(outer.min.y))),
        size: (whole(inner.width()), whole(inner.height())),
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
        assert_eq!(of(&window, 1.0, None), Some(there));
        assert_eq!(of(&window, 1.0, Some(there)), None);

        window.maximized = Some(true);
        window.inner_rect = Some(Rect::from_min_max(pos2(0.0, 30.0), pos2(1920.0, 1040.0)));
        let filling = Place {
            is_maximized: true,
            ..there
        };
        assert_eq!(of(&window, 1.0, Some(there)), Some(filling));
        assert_eq!(of(&window, 1.0, Some(filling)), None);

        // One that is not on the screen has no place.
        window.minimized = Some(true);
        assert_eq!(of(&window, 1.0, Some(there)), None);
        assert_eq!(of(&ViewportInfo::default(), 1.0, None), None);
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

    /// With Ctrl and plus the toolkit makes every point larger, and says in such points
    /// where the window is.
    #[test]
    fn a_place_is_the_same_pixels_whatever_the_zoom() {
        // At 150 %, where a point without it is a pixel: the window is at 300, 150.
        let zoomed = Rect::from_min_size(pos2(200.0, 100.0), egui::vec2(600.0, 400.0));
        let window = ViewportInfo {
            outer_rect: Some(zoomed),
            inner_rect: Some(zoomed),
            native_pixels_per_point: Some(1.0),
            ..ViewportInfo::default()
        };
        let place = Place {
            at: Some((300.0, 150.0)),
            size: (900.0, 600.0),
            scale: 1.0,
            is_maximized: false,
        };
        assert_eq!(of(&window, 1.5, None), Some(place));
        // Back to there while the zoom lasts, and at a start without it.
        let moved = |x, y| [ViewportCommand::OuterPosition(pos2(x, y))];
        assert_eq!(back_to(place, 1.5), moved(200.0, 100.0));
        assert_eq!(back_to(place, 1.0), moved(300.0, 150.0));
    }

    /// The screen that a window stood on may be unplugged: it then stays where the system
    /// put it. Windows is asked for its screens, which changes nothing.
    #[test]
    #[cfg(windows)]
    fn a_window_does_not_go_back_to_a_screen_that_is_gone() {
        let place = Place {
            at: Some((-30_000.0, -30_000.0)),
            size: (900.0, 500.0),
            scale: 1.0,
            is_maximized: true,
        };
        assert_eq!(back_to(place, 1.0), []);
    }
}
