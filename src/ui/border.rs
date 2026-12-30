use std::time::Instant;

use gpui::{
    Bounds, Hsla, PathBuilder, Pixels, Window, canvas, hsla, linear_color_stop, linear_gradient,
    point, prelude::*, px,
};

pub const RADIUS: f32 = 7.;

#[derive(Default)]
pub struct Rotation {
    phase: f32,
    previous: Option<(Instant, f32)>,
}

impl Rotation {
    pub fn advance(&mut self, now: Instant, speed: f32) -> f32 {
        // Apply the old speed up to this frame so dragging the slider never jumps the colors.
        if let Some((last, rate)) = self.previous {
            self.phase = (self.phase + (now - last).as_secs_f32() * rate / 8.).fract();
        }
        self.previous = (speed > 0.).then_some((now, speed));
        self.phase
    }
}

pub fn rainbow(thickness: f32, phase: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| paint(bounds, thickness, phase, window),
    )
    .absolute()
    .inset_0()
}

fn color(position: f32, phase: f32) -> Hsla {
    hsla((position - phase + 0.45).rem_euclid(1.), 0.92, 0.66, 1.)
}

fn paint(bounds: Bounds<Pixels>, thickness: f32, phase: f32, window: &mut Window) {
    let b = bounds.inset(px(thickness * 0.5));
    let r = px(RADIUS - thickness * 0.5).min(b.size.width.min(b.size.height) * 0.5);
    let x = point(r, px(0.));
    let y = point(px(0.), r);
    let corners = [
        b.origin,
        b.top_right(),
        b.bottom_right(),
        b.bottom_left(),
        b.origin,
    ];
    let perimeter = (b.size.width + b.size.height) * 2.;
    let mut position = 0.;
    let mut from = b.origin + y;
    // Advance hue by edge length so the colors travel at a constant speed around wide clocks.
    for (i, inset) in [x, y, -x, -y].into_iter().enumerate() {
        let start = corners[i];
        let end = corners[i + 1];
        let middle = start + (end - start) * 0.5;
        let length = if i % 2 == 0 {
            b.size.width
        } else {
            b.size.height
        };
        for (half, to) in [middle, end - inset].into_iter().enumerate() {
            let next = position + 0.5 * (length / perimeter);
            let mut line = PathBuilder::stroke(px(thickness));
            line.move_to(from);
            if half == 0 {
                line.curve_to(start + inset, start);
            }
            line.line_to(to);
            if let Ok(path) = line.build() {
                window.paint_path(
                    path,
                    linear_gradient(
                        [90., 180., 270., 0.][i],
                        linear_color_stop(color(position, phase), 0.),
                        linear_color_stop(color(next, phase), 1.),
                    ),
                );
            }
            position = next;
            from = to;
        }
    }
}

#[test]
fn speed_changes_and_pauses_keep_the_current_color_position() {
    use std::time::Duration;

    let mut rotation = Rotation::default();
    let start = Instant::now();
    let at = |seconds| start + Duration::from_secs(seconds);
    assert_eq!(rotation.advance(at(0), 1.), 0.);
    assert_eq!(rotation.advance(at(2), 2.), 0.25);
    assert_eq!(rotation.advance(at(4), 0.), 0.75);
    assert_eq!(rotation.advance(at(25), 1.), 0.75);
    assert_eq!(rotation.advance(at(27), 1.), 0.);
}

#[test]
fn rainbow_moves_clockwise_and_wraps() {
    let mint = color(0., 0.);
    assert_eq!(color(0.25, 0.25), mint);
    assert_ne!(color(0., 0.25), mint);
    assert!((color(0., 1.).h - mint.h).abs() < 1e-6);
    assert!((color(1., 0.5).h - color(0., 0.5).h).abs() < 1e-6);
}
