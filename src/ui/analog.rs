use std::f32::consts::TAU;

use gpui::{
    Div, LineCap, PathBuilder, PathStyle, Point, StrokeOptions, canvas, div, point, prelude::*, px,
    rgb, rgba,
};

use crate::{
    clock::{Format, Reading},
    settings::{Settings, Shape, Style},
};

// Coordinates are relative to the pivot, in clockwise turns from the top.
fn edge(shape: Shape, half: Point<f32>, turn: f32) -> Point<f32> {
    let (w, h) = (half.x, half.y);
    if shape == Shape::Perimeter {
        let perimeter = 4.0 * (w + h);
        let d = (turn * perimeter + w) % perimeter;
        return if d < 2.0 * w {
            point(d - w, -h)
        } else if d < 2.0 * (w + h) {
            point(w, d - 2.0 * w - h)
        } else if d < 4.0 * w + 2.0 * h {
            point(3.0 * w + 2.0 * h - d, h)
        } else {
            point(-w, perimeter - d - h)
        };
    }
    let (x, y) = (turn * TAU).sin_cos();
    let radius = if shape == Shape::Projected {
        (w / x.abs()).min(h / y.abs())
    } else {
        w.min(h)
    };
    point(x, -y) * radius
}

fn centered(at: Point<f32>, diameter: f32) -> Div {
    div()
        .absolute()
        .left(px(at.x - diameter / 2.0))
        .top(px(at.y - diameter / 2.0))
        .size(px(diameter))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
}

fn ticks(format: Format, shape: Shape, half: Point<f32>, unit: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let (divisions, hour_step, minute_step) = match format {
                Format::Twelve => (60, 5, 1),
                Format::TwentyFour => (120, 5, 2),
                Format::Metric => (100, 10, 1),
            };
            let center = bounds.center();
            let mut hours = PathBuilder::stroke(px(3.0 * unit));
            let mut minutes = PathBuilder::stroke(px((1.3 * unit).max(0.8)));
            for i in 0..divisions {
                let (path, length) = if i % hour_step == 0 {
                    (&mut hours, 12.0)
                } else if i % minute_step == 0 {
                    (&mut minutes, 5.0)
                } else {
                    continue;
                };
                let turn = i as f32 / divisions as f32;
                let at = |inset| edge(shape, half.map(|v| v - unit * inset), turn).map(px);
                path.move_to(center + at(9.0));
                path.line_to(center + at(9.0 + length));
            }
            for (path, color) in [(minutes, 0x75818e), (hours, 0xe7edf2)] {
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color));
                }
            }
        },
    )
    .absolute()
    .size_full()
}

fn hand(tip: Point<f32>, tail: f32, width: f32, color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let mut path = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
                line_cap: LineCap::Round,
                line_width: width,
                ..Default::default()
            }));
            path.move_to(bounds.center() - tip.map(px) * tail);
            path.line_to(bounds.center() + tip.map(px));
            if let Ok(path) = path.build() {
                window.paint_path(path, rgb(color));
            }
        },
    )
    .absolute()
    .size_full()
}

pub fn analog(s: &Settings, time: &Reading, width: f32, height: f32) -> Div {
    if width <= 0.0 || height <= 0.0 {
        return div();
    }
    let center = point(width, height) * 0.5;
    let unit = width.min(height) / 300.0;
    let half = center.map(|v| v - 3.0 * unit);
    let scale = unit * s.scale;
    // Keep two-digit labels inside the face, even with both size and scale at maximum.
    let font = (s.analog_font.size * scale).min(60.0 * unit);
    let mut face = div()
        .relative()
        .flex_none()
        .overflow_hidden()
        .w(px(width))
        .h(px(height))
        .font(s.analog_font.font())
        .whitespace_nowrap()
        .text_color(rgb(0xf1f4f6));
    if s.shape == Shape::Circle {
        face = face.child(
            centered(center, 294.0 * unit)
                .bg(rgba(0xffffff06))
                .border_1()
                .border_color(rgba(0xd8edff38)),
        );
    }
    face = face.child(ticks(s.format, s.shape, half, unit));
    let labels: &[&str] = match s.format {
        Format::Twelve => &["12", "3", "6", "9"],
        Format::TwentyFour => &[
            "12", "14", "16", "18", "20", "22", "00", "2", "4", "6", "8", "10",
        ],
        Format::Metric => &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"],
    };
    let size = if s.format == Format::Twelve {
        (font * 1.6).min(44.0 * unit)
    } else {
        (font * 1.15).min(28.0 * unit)
    };
    for (i, &label) in labels.iter().enumerate() {
        let turn = i as f32 / labels.len() as f32;
        let at = center + edge(s.shape, half.map(|v| v - 40.0 * unit), turn);
        face = face.child(centered(at, 2.0 * size).text_size(px(size)).child(label));
    }

    let mut turns = time.hands;
    if !s.smooth {
        let base = if s.format == Format::Metric {
            100.0
        } else {
            60.0
        };
        turns[2] = time.second as f32 / base;
    }
    let values = [time.hour, time.minute, time.second];
    let mut circles = Vec::new();
    for (i, visible) in [true, s.minutes, s.seconds].into_iter().enumerate() {
        if !visible {
            continue;
        }
        let colors = &s.colors[i];
        let thickness = [8.0, 5.5, 2.0][i] * scale;
        let mut diameter = [23.0, 18.0, 13.0][i] * scale;
        if s.numbers {
            diameter = diameter.max(font * 1.95);
        }
        let inset = if s.style == Style::Hands {
            thickness
        } else {
            diameter
        } * 0.5;
        let mut tip = edge(s.shape, half.map(|v| (v - inset).max(1.0)), turns[i]);
        if s.shape == Shape::Circle {
            tip *= [0.49, 0.77, 0.94][i];
        }
        if s.style != Style::Circles {
            let tail = if i == 2 { 0.2 } else { 0.0 };
            face = face.child(hand(tip, tail, thickness, colors.stroke));
        }
        if s.style != Style::Hands {
            let mut dot = centered(center + tip, diameter).bg(rgb(colors.fill));
            if s.numbers {
                dot = dot
                    .text_size(px(font))
                    .text_color(rgb(colors.text))
                    .child(values[i].to_string());
            }
            circles.push(dot);
        }
    }
    if s.center_dot && s.style != Style::Circles {
        let color = s.colors[if s.seconds { 2 } else { 0 }].stroke;
        face = face.child(
            centered(center, 14.0 * scale)
                .bg(rgb(color))
                .child(div().size(px(5.0 * scale)).rounded_full().bg(rgb(0x12161c))),
        );
    }
    face.children(circles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangular_dials_track_angle_or_distance() {
        let half = point(100.0, 50.0);
        assert_eq!(edge(Shape::Perimeter, half, 0.125), point(75.0, -50.0));
        let projected = edge(Shape::Projected, half, 0.125);
        assert!((projected.x - 50.0).abs() < 0.001 && (projected.y + 50.0).abs() < 0.001);
        for (turn, expected) in [
            (0.0, point(0.0, -50.0)),
            (0.25, point(100.0, 0.0)),
            (0.5, point(0.0, 50.0)),
            (0.75, point(-100.0, 0.0)),
            (1.0, point(0.0, -50.0)),
        ] {
            assert_eq!(edge(Shape::Perimeter, half, turn), expected);
        }
    }
}
