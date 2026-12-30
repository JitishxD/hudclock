use gpui::{Div, FontWeight, PathBuilder, Role, canvas, div, point, prelude::*, px, rgb};

use crate::{
    clock::{Format, Reading},
    settings::Settings,
};

fn readout(s: &Settings, t: &Reading) -> (String, Option<String>) {
    let mut main = match s.format {
        Format::TwentyFour => format!("{:02}", t.hour),
        _ => t.hour.to_string(),
    };
    if s.minutes {
        main.push_str(&format!(":{:02}", t.minute));
    }
    let seconds = (s.minutes && s.seconds).then(|| format!("{:02}", t.second));
    (main, seconds)
}

pub fn digit_size(s: &Settings, width: f32, height: f32) -> f32 {
    let mut span = if s.format == Format::Metric { 0.6 } else { 1.2 };
    if s.minutes {
        span += 1.5;
    }
    if (s.minutes && s.seconds) || s.format == Format::Twelve {
        span += 0.9;
    }
    // At the default size (48), four em fit across the HUD.
    (s.digital_font.size * s.scale * width / 192.0)
        .min(width / span)
        .min(height)
}

pub fn digital(s: &Settings, t: &Reading, em: f32) -> Div {
    let (main, seconds) = readout(s, t);
    let mut label = main.clone();
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(em * 0.1))
        .font(s.digital_font.font())
        .child(digits(&main, em, 0xf1f4f6, s.segments));

    if seconds.is_some() || t.period.is_some() {
        let mut side = div().flex().flex_col().items_center();
        if let Some(seconds) = seconds {
            label.push_str(&format!(":{seconds}"));
            let size = if t.period.is_some() { 0.52 } else { 0.65 };
            side = side.child(digits(&seconds, em * size, 0x59e3bc, s.segments));
        }
        if let Some(period) = t.period {
            label.push_str(&format!(" {period}"));
            side = side.child(
                div()
                    .font_family("Segoe UI")
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(px(em * 0.31))
                    .line_height(px(em * 0.31))
                    .text_color(rgb(0xb3bfce))
                    .child(period),
            );
        }
        row = row.child(side);
    }
    div()
        .flex_none()
        .flex()
        .child(row.id("digital").role(Role::Time).aria_label(label))
}

fn digits(text: &str, em: f32, color: u32, segments: bool) -> Div {
    let mut row = div()
        .flex()
        .items_center()
        .text_size(px(em))
        .line_height(px(em))
        .text_color(rgb(color));
    for c in text.chars() {
        let cell = div()
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .h(px(em));
        if c == ':' {
            let dot = || div().rounded_full().size(px(em * 0.095)).bg(rgb(color));
            row = row.child(
                cell.w(px(em * 0.3))
                    .flex_col()
                    .gap(px(em * 0.21))
                    .child(dot())
                    .child(dot()),
            );
        } else {
            // Fixed cells keep proportional numerals from moving with every tick.
            let cell = cell.w(px(em * 0.6));
            row = row.child(if segments {
                cell.child(led(c as u8 - b'0', color))
            } else {
                cell.child(c.to_string())
            });
        }
    }
    row
}

fn led(digit: u8, color: u32) -> impl IntoElement {
    // From the top clockwise, then the middle bar.
    const MASKS: [u8; 10] = [0x3f, 0x06, 0x5b, 0x4f, 0x66, 0x6d, 0x7d, 0x07, 0x7f, 0x6f];
    const BARS: [(f32, f32, bool); 7] = [
        (30., 16., false),
        (48., 33., true),
        (48., 67., true),
        (30., 84., false),
        (12., 67., true),
        (12., 33., true),
        (30., 50., false),
    ];
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let unit = bounds.size.height * 0.01;
            let mut paths = [PathBuilder::fill(), PathBuilder::fill()];
            for (i, (x, y, vertical)) in BARS.into_iter().enumerate() {
                let at = |a: f32, b: f32| {
                    let (dx, dy) = if vertical { (b, a) } else { (a, b) };
                    bounds.origin + point(unit * (x + dx), unit * (y + dy))
                };
                let lit = (MASKS[digit as usize] >> i) & 1;
                paths[lit as usize].add_polygon(
                    &[
                        at(-15., 0.),
                        at(-11.5, -3.5),
                        at(11.5, -3.5),
                        at(15., 0.),
                        at(11.5, 3.5),
                        at(-11.5, 3.5),
                    ],
                    true,
                );
            }
            for (path, alpha) in paths.into_iter().zip([0.07, 1.0]) {
                if let Ok(path) = path.build() {
                    window.paint_path(path, rgb(color).alpha(alpha));
                }
            }
        },
    )
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiding_minutes_also_hides_seconds() {
        let mut s = Settings {
            format: Format::TwentyFour,
            minutes: true,
            seconds: true,
            ..Default::default()
        };
        let t = s.format.read(chrono::NaiveTime::MIN);
        assert_eq!(readout(&s, &t), ("00:00".into(), Some("00".into())));
        s.minutes = false;
        assert_eq!(readout(&s, &t), ("00".into(), None));
    }
}
