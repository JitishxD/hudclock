use std::{env, fs, io, path::PathBuf};

use gpui::{App, Bounds, DisplayId, Font, FontWeight, Pixels, Size, WindowBounds, font, px, size};
use serde::{Deserialize, Serialize};
use windows_registry::CURRENT_USER;

use crate::clock::Format;

pub const MIN_HUD_SIZE: Size<Pixels> = size(px(104.), px(64.));
pub const MAX_PADDING: f32 = 24.;
pub const MAX_BORDER_THICKNESS: f32 = 6.;
pub const MAX_ROTATION_SPEED: f32 = 4.;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Style {
    Hands,
    Circles,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Circle,
    Projected,
    Perimeter,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct HandColors {
    pub stroke: u32,
    pub fill: u32,
    pub text: u32,
}

impl HandColors {
    fn new(color: u32) -> Self {
        Self {
            stroke: color,
            fill: color,
            text: 0x10161b,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FontSettings {
    pub family: String,
    pub size: f32,
    pub weight: u16,
}

impl FontSettings {
    pub fn font(&self) -> Font {
        Font {
            weight: FontWeight(self.weight as f32),
            ..font(self.family.clone())
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub digital: bool,
    pub format: Format,
    pub reference_time: bool,
    pub minutes: bool,
    pub seconds: bool,
    pub date: bool,
    pub style: Style,
    pub shape: Shape,
    pub smooth: bool,
    pub fps: u32,
    pub numbers: bool,
    pub center_dot: bool,
    pub scale: f32,
    pub analog_font: FontSettings,
    pub colors: [HandColors; 3],
    pub segments: bool,
    pub digital_font: FontSettings,
    pub pinned: bool,
    pub click_through: bool,
    pub hide_toolbar: bool,
    pub padding_x: f32,
    pub padding_y: f32,
    pub rainbow_border: bool,
    pub border_thickness: f32,
    pub rotation_speed: f32,
    pub notice: bool,
    pub hide_taskbar: [bool; 2],
    pub show_tray: [bool; 2],
    pub opacity: f32,
    pub backdrop: f32,
    pub elements: f32,
    pub bounds: Option<Bounds<Pixels>>,
    pub maximized: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            digital: false,
            format: Format::Twelve,
            reference_time: true,
            minutes: true,
            seconds: true,
            date: true,
            style: Style::Hands,
            shape: Shape::Circle,
            smooth: false,
            fps: 60,
            numbers: false,
            center_dot: true,
            scale: 1.,
            analog_font: FontSettings {
                family: "Segoe UI".into(),
                size: 14.,
                weight: 600,
            },
            colors: [0xf5f7fa, 0xc4cedb, 0x59e3bc].map(HandColors::new),
            segments: false,
            digital_font: FontSettings {
                family: "Segoe UI".into(),
                size: 48.,
                weight: 600,
            },
            pinned: true,
            click_through: false,
            hide_toolbar: false,
            padding_x: 6.,
            padding_y: 4.,
            rainbow_border: false,
            border_thickness: 2.,
            rotation_speed: 1.,
            notice: true,
            hide_taskbar: [false, true],
            show_tray: [true, true],
            opacity: 1.,
            backdrop: 0.98,
            elements: 1.,
            bounds: None,
            maximized: false,
        }
    }
}

pub fn directory() -> io::Result<PathBuf> {
    let root = env::var_os("APPDATA").ok_or_else(|| io::Error::other("APPDATA is unavailable"))?;
    Ok(PathBuf::from(root).join("HudClock"))
}

const FILE: &str = "hudclock-rs.json";

impl Settings {
    pub fn fitted(&self) -> bool {
        self.click_through || self.hide_toolbar
    }

    pub fn fitted_padding(&self) -> (f32, f32) {
        let edge = if self.rainbow_border {
            self.border_thickness
        } else {
            0.
        };
        (self.padding_x + edge, self.padding_y + edge)
    }

    pub fn load() -> io::Result<Self> {
        match fs::read(directory()?.join(FILE)) {
            Ok(data) => {
                let mut s: Self = serde_json::from_slice(&data)?;
                s.validate();
                Ok(s)
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    fn validate(&mut self) {
        self.fps = self.fps.clamp(1, 120);
        self.scale = self.scale.clamp(0.5, 10.);
        self.opacity = self.opacity.clamp(0.05, 1.);
        self.backdrop = self.backdrop.clamp(0., 1.);
        self.elements = self.elements.clamp(0., 1.);
        self.padding_x = self.padding_x.clamp(0., MAX_PADDING);
        self.padding_y = self.padding_y.clamp(0., MAX_PADDING);
        self.border_thickness = self.border_thickness.clamp(1., MAX_BORDER_THICKNESS);
        self.rotation_speed = self.rotation_speed.clamp(0., MAX_ROTATION_SPEED);
        self.analog_font.size = self.analog_font.size.clamp(8., 72.);
        self.digital_font.size = self.digital_font.size.clamp(10., 200.);
        for font in [&mut self.analog_font, &mut self.digital_font] {
            font.weight = font.weight.clamp(100, 900);
            if font.family.trim().is_empty() || font.family.contains('\0') {
                font.family = "Segoe UI".into();
            }
        }
        // A minimized HUD always needs a way to restore it.
        if self.hide_taskbar[0] {
            self.show_tray[0] = true;
        }
    }

    pub fn save(&self) -> io::Result<()> {
        let dir = directory()?;
        fs::create_dir_all(&dir)?;
        let temp = dir.join(format!("hudclock-{}.tmp", std::process::id()));
        fs::write(&temp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(temp, dir.join(FILE))
    }

    pub fn initial_bounds(&self, cx: &App) -> (WindowBounds, Option<DisplayId>) {
        let mut bounds = Bounds::centered(None, size(px(368.), px(404.)), cx);
        let mut display_id = None;
        if let Some(display) = cx.primary_display() {
            let work = display.visible_bounds();
            bounds.origin.x =
                work.left() + (work.size.width - bounds.size.width).clamp(px(0.), px(100.));
            bounds.origin.y =
                work.top() + (work.size.height - bounds.size.height).clamp(px(0.), px(100.));
        }
        if let Some(saved) = self.bounds
            && let Some(display) = cx.displays().into_iter().find(|d| {
                d.visible_bounds().contains(&if self.fitted() {
                    saved.center()
                } else {
                    saved.origin
                })
            })
        {
            display_id = Some(display.id());
            let screen = display.visible_bounds();
            let size = saved.size.max(&MIN_HUD_SIZE).min(&screen.size);
            // Only the clock needs to fit on screen until the toolbar is restored.
            bounds = if self.fitted() {
                Bounds::centered_at(saved.center(), size)
            } else {
                let mut origin = saved.origin;
                origin.x = origin.x.min(screen.right() - size.width);
                origin.y = origin.y.min(screen.bottom() - size.height);
                Bounds::new(origin, size)
            };
        }
        let bounds = if self.maximized {
            WindowBounds::Maximized(bounds)
        } else {
            WindowBounds::Windowed(bounds)
        };
        (bounds, display_id)
    }
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const ENTRY: &str = "HudClock.Rust";

pub fn at_login() -> bool {
    CURRENT_USER
        .open(RUN)
        .and_then(|key| key.get_string(ENTRY))
        .is_ok()
}

pub fn set_at_login(enabled: bool) -> io::Result<()> {
    let key = CURRENT_USER.create(RUN).map_err(io::Error::other)?;
    if enabled {
        let exe = env::current_exe()?;
        key.set_string(ENTRY, format!("\"{}\"", exe.display()))
    } else {
        key.remove_value(ENTRY)
    }
    .map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_round_trip_with_missing_and_out_of_range_fields() {
        let mut s: Settings = serde_json::from_str(
            r#"{"format":"Metric","fps":0,"opacity":1.3,"hide_taskbar":[true,true],"show_tray":[false,true]}"#
        ).unwrap();
        s.validate();
        assert_eq!(s.format, Format::Metric);
        assert!(s.minutes && s.show_tray[0]);
        assert!(!s.hide_toolbar && !s.rainbow_border);
        assert_eq!(s.fitted_padding(), (6., 4.));
        assert_eq!((s.border_thickness, s.rotation_speed), (2., 1.));
        s.hide_toolbar = true;
        s.rainbow_border = true;
        assert!(s.fitted() && !s.click_through);
        assert_eq!(s.fitted_padding(), (8., 6.));
        assert_eq!((s.fps, s.opacity), (1, 1.0));
        assert_eq!(
            s,
            serde_json::from_slice::<Settings>(&serde_json::to_vec(&s).unwrap()).unwrap()
        );
    }

    #[test]
    fn compact_clock_limits_spacing_and_reserves_the_border_separately() {
        let mut s: Settings = serde_json::from_str(
            r#"{"click_through":true,"padding_x":-1,"padding_y":100,"border_thickness":12,"rotation_speed":-2}"#,
        ).unwrap();
        s.validate();
        assert!(s.fitted());
        assert_eq!(s.fitted_padding(), (0., 24.));
        assert_eq!(s.rotation_speed, 0.);
        s.rainbow_border = true;
        assert_eq!(s.fitted_padding(), (6., 30.));
    }
}
