mod analog;
mod border;
mod controls;
mod digital;
mod preferences;

use std::{
    io,
    time::{Duration, Instant},
};

use chrono::{DateTime, Local};
use gpui::{prelude::*, *};

use crate::{
    clock::Format,
    desktop::{Desktop, Event},
    model::Model,
    settings::{Settings, Shape, Style},
};
use controls::*;

const NOTICE_LINE: f32 = 15.;
const PROGRESS_HEIGHT: f32 = 2.;

pub struct Hud {
    model: Entity<Model>,
    focus: FocusHandle,
    tick: Option<Task<()>>,
    rotation: border::Rotation,
    // Scale from the user's window, never from our own fitted dimensions.
    normal_size: Option<Size<Pixels>>,
    grab_offset: Point<Pixels>,
}

impl Hud {
    pub fn new(loaded: io::Result<Settings>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        cx.set_reduce_motion(crate::desktop::reduce_motion());
        let desktop = match Desktop::new(window) {
            Ok((desktop, events)) => {
                cx.spawn_in(window, async move |this, cx| {
                    while let Ok(event) = events.recv().await {
                        if cx
                            .update(|window, cx| {
                                let _ = this.update(cx, |hud, cx| hud.event(event, window, cx));
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                Some(desktop)
            }
            Err(err) => {
                eprintln!("Could not attach to Windows: {err}");
                None
            }
        };
        let model = cx.new(|cx| Model::new(loaded, desktop, cx));
        cx.observe(&model, |_, _, cx| cx.notify()).detach();
        cx.observe_window_bounds(window, |hud, window, cx| {
            hud.model
                .update(cx, |m, cx| m.remember_bounds(window.window_bounds(), cx));
        })
        .detach();
        cx.observe_window_visibility(window, |hud, visible, _, cx| {
            if visible.is_visible() {
                cx.notify()
            } else {
                hud.tick = None;
            }
        })
        .detach();
        Self {
            model,
            focus,
            tick: None,
            rotation: border::Rotation::default(),
            normal_size: None,
            grab_offset: Point::default(),
        }
    }

    fn event(&self, event: Event, window: &mut Window, cx: &mut App) {
        match event {
            Event::ToggleClickThrough => self.model.update(cx, |m, cx| m.edit(cx, toggle_pass)),
            Event::Restore => {
                self.model.update(cx, |m, cx| {
                    m.edit(cx, |s| {
                        s.click_through = false;
                        s.hide_toolbar = false;
                    })
                });
                window.activate_window();
            }
            Event::Settings => preferences::open(&self.model, window, cx),
            Event::MotionChanged => cx.set_reduce_motion(crate::desktop::reduce_motion()),
            Event::Quit => cx.quit(),
        }
    }

    fn drag_clock(&self, window: &Window, cx: &mut App) {
        let Some(size) = self.normal_size else { return };
        let mut clock = window.bounds();
        clock.origin += window.mouse_position() - self.grab_offset;
        let center = clock.to_device_pixels(window.scale_factor()).center();
        self.model.update(cx, |m, cx| {
            if let Some(desktop) = &m.desktop
                && desktop.move_clock(center)
            {
                // Persist the new position without replacing the user's full window size.
                m.edit(cx, |s| {
                    s.bounds = Some(Bounds::centered_at(clock.center(), size))
                });
            }
        });
    }

    fn header(
        &self,
        s: &Settings,
        width: f32,
        height: f32,
        window: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let compact = width < 360.;
        let narrow = width < 192.;
        let (button_size, logo_size, inset) = if width < 132. {
            (21., 16., 3.)
        } else if width < 222. {
            (24., 16., 5.)
        } else if compact {
            (28., 20., 8.)
        } else {
            (30., 24., 13.)
        };
        let target = px(button_size);
        let title = row()
            .h_full()
            .gap(px(8.))
            .flex_grow(1.)
            .window_control_area(WindowControlArea::Drag)
            .when(width >= 116., |el| el.child(AppIcon(logo_size)))
            .when(width >= 380., |el| el.child("HudClock"));
        let mut bar = row()
            .w_full()
            .h(px(height))
            .pl(px(inset))
            .pr(px(if narrow { 3. } else { 6. }))
            .bg(rgb(PANEL))
            .border_b_1()
            .border_color(rgb(LINE))
            .font_weight(FontWeight::SEMIBOLD)
            .child(title);
        if width >= 298. {
            let (format, next, hint) = match s.format {
                Format::Twelve => ("12h", Format::TwentyFour, "Switch to 24-hour time"),
                Format::TwentyFour => ("24h", Format::Metric, "Switch to metric time"),
                Format::Metric => ("10h", Format::Twelve, "Switch to 12-hour time"),
            };
            let (face_hint, face): (_, &[u8]) = if s.digital {
                (
                    "Switch to analog",
                    include_bytes!("../../assets/icons/analog.svg"),
                )
            } else {
                (
                    "Switch to digital",
                    include_bytes!("../../assets/icons/digital.svg"),
                )
            };
            bar = bar.child(
                row()
                    .bg(rgb(0x11161e))
                    .border_1()
                    .border_color(rgb(0x333c49))
                    .rounded(px(10.))
                    .p(px(2.))
                    .gap(px(2.))
                    .mr(px(5.))
                    .child(
                        tool(hint)
                            .w(px(if compact { 35. } else { 38. }))
                            .h(px(26.))
                            .text_size(px(12.))
                            .bg(rgb(0x20413e))
                            .text_color(rgb(MINT))
                            .child(format)
                            .on_click(change(&self.model, move |s| s.format = next)),
                    )
                    .child(
                        tool(face_hint)
                            .w(target)
                            .h(px(26.))
                            .child(tool_icon(face, 18.))
                            .on_click(change(&self.model, |s| s.digital = !s.digital)),
                    ),
            );
        }
        if width >= 490. {
            bar = bar
                .child(
                    tool("Show minutes")
                        .child("m")
                        .when(s.minutes, |el| el.text_color(rgb(MINT)))
                        .on_click(change(&self.model, |s| s.minutes = !s.minutes)),
                )
                .child(
                    tool("Show seconds")
                        .child("s")
                        .when(s.seconds, |el| el.text_color(rgb(MINT)))
                        .on_click(change(&self.model, |s| s.seconds = !s.seconds)),
                )
                .child(
                    tool("Show date")
                        .child(icon("\u{e787}", 14.))
                        .when(s.date, |el| el.text_color(rgb(MINT)))
                        .on_click(change(&self.model, |s| s.date = !s.date)),
                );
        }
        if width >= 582. && !s.digital {
            bar = bar
                .child(
                    tool("Hands")
                        .child("╱")
                        .when(s.style != Style::Circles, |el| el.text_color(rgb(MINT)))
                        .on_click(change(&self.model, |s| {
                            s.style = match s.style {
                                Style::Both => Style::Circles,
                                Style::Circles => Style::Both,
                                Style::Hands => Style::Circles,
                            }
                        })),
                )
                .child(
                    tool("Circles")
                        .child("●")
                        .when(s.style != Style::Hands, |el| el.text_color(rgb(MINT)))
                        .on_click(change(&self.model, |s| {
                            s.style = if s.style == Style::Hands {
                                Style::Both
                            } else {
                                Style::Hands
                            }
                        })),
                )
                .child(
                    tool("Numbers in circles")
                        .child("#")
                        .when(s.numbers, |el| el.text_color(rgb(MINT)))
                        .on_click(change(&self.model, |s| s.numbers = !s.numbers)),
                );
        }
        if width >= 950. {
            for (label, glyph, value, range, set) in [
                (
                    "Opacity",
                    "◐",
                    s.opacity,
                    (0.05, 1., 0.05),
                    (|s: &mut Settings, v| s.opacity = v) as fn(&mut Settings, f32),
                ),
                ("Backdrop", "◼", s.backdrop, (0., 1., 0.05), |s, v| {
                    s.backdrop = v
                }),
                ("Elements", "◉", s.elements, (0., 1., 0.05), |s, v| {
                    s.elements = v
                }),
                ("Scale", "↗", s.scale, (0.5, 10., 0.1), |s, v| s.scale = v),
            ] {
                bar = bar.child(tool(label).child(glyph)).child(
                    slider(&self.model, label, value, range, set)
                        .w(px(52.))
                        .mr(px(8.)),
                );
            }
        }
        let (zoom_hint, zoom): (_, &[u8]) = if window.is_maximized() {
            ("Restore", include_bytes!("../../assets/icons/restore.svg"))
        } else {
            (
                "Maximize",
                include_bytes!("../../assets/icons/maximize.svg"),
            )
        };
        let actions = row()
            .gap(px(3.))
            .child(
                tool("Settings")
                    .size(target)
                    .bg(rgb(0x262e3a))
                    .child(tool_icon(
                        include_bytes!("../../assets/icons/settings.svg"),
                        18.,
                    ))
                    .on_click(cx.listener(|hud, _, w, cx| hud.event(Event::Settings, w, cx))),
            )
            .child(
                tool("Enable click-through")
                    .size(target)
                    .bg(rgb(0x262e3a))
                    .child(tool_icon(
                        include_bytes!("../../assets/icons/click-through.svg"),
                        18.,
                    ))
                    .on_click(change(&self.model, toggle_pass)),
            )
            .child(
                tool("Hide toolbar · Drag to move, double-click to restore")
                    .size(target)
                    .bg(rgb(0x262e3a))
                    .child(tool_icon(
                        include_bytes!("../../assets/icons/hide-toolbar.svg"),
                        18.,
                    ))
                    .on_click(change(&self.model, |s| s.hide_toolbar = true)),
            );
        let close = close_button().size(target).on_click(|_, _, cx| cx.quit());
        if narrow {
            return bar.child(actions.mr(px(3.))).child(close);
        }
        let caption = row()
            .gap(px(1.))
            .child(
                tool("Minimize")
                    .w(target)
                    .child(tool_icon(
                        include_bytes!("../../assets/icons/minimize.svg"),
                        16.,
                    ))
                    .on_click(|_, w, _| w.minimize_window()),
            )
            .child(
                tool(zoom_hint)
                    .w(target)
                    .child(tool_icon(zoom, 16.))
                    .window_control_area(WindowControlArea::Max),
            )
            .child(close);
        bar.child(actions)
            .child(
                div()
                    .w(px(1.))
                    .h(px(18.))
                    .mx(px(if compact { 5. } else { 6. }))
                    .bg(rgb(0x39424e)),
            )
            .child(caption)
    }
}

fn toggle_pass(s: &mut Settings) {
    s.click_through = !s.click_through;
}

fn delay(s: &Settings, now: &DateTime<Local>) -> Duration {
    if !s.digital && s.smooth {
        return Duration::from_secs_f64(1. / f64::from(s.fps));
    }
    let seconds = s.seconds && (!s.digital || s.minutes);
    let tick = s.format.until_next_tick(now.time(), seconds);
    if s.format == Format::Metric && s.reference_time {
        tick.min(Format::TwentyFour.until_next_tick(now.time(), seconds))
    } else {
        tick
    }
}

fn face(s: &Settings, now: &DateTime<Local>, width: f32, height: f32) -> Div {
    let t = s.format.read(now.time());
    let small = width < 170.;
    let reference = s.format == Format::Metric && s.reference_time;
    let rows = (u8::from(s.date) + u8::from(reference)) as f32;
    let em = digital::digit_size(s, width, height / (1. + 0.32 * rows));
    let font = if s.digital {
        em * 0.24
    } else {
        width.min(height) * 0.055 * s.scale
    };
    let font = font
        .max(8.)
        .min(width / if small { 10.5 } else { 13.5 })
        .min(height / (1.3 * (rows + 1.)));
    let line = font * 1.3;
    let h = (height - rows * line).max(1.);
    let dial = if s.digital {
        digital::digital(s, &t, em.min(h))
    } else if s.fitted() && s.shape == Shape::Circle {
        let side = width.min(h);
        analog::analog(s, &t, side, side)
    } else {
        let pad = if s.fitted() {
            0.
        } else {
            (height * 0.04).min(16.)
        };
        analog::analog(s, &t, width - 2. * pad, (h - 2. * pad).max(1.))
    };
    let mut content = div()
        .flex()
        .flex_col()
        .flex_none()
        .items_center()
        .whitespace_nowrap()
        .opacity(s.elements)
        .text_color(rgb(0xc3cdda))
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(font))
        .line_height(px(line))
        .child(dial);
    if reference {
        let pattern = if s.seconds && s.minutes {
            "%H:%M:%S"
        } else {
            "%H:%M"
        };
        content = content.child(
            row()
                .h(px(line))
                .gap(px(font * 0.5))
                .child(icon("\u{e823}", font))
                .child(now.format(pattern).to_string()),
        );
    }
    if s.date {
        content = content.child(
            row()
                .h(px(line))
                .gap(px(font * 0.45))
                .child(
                    div()
                        .text_color(rgb(MINT))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(now.format("%a").to_string()),
                )
                .child(div().size(px(font * 0.25)).rounded_full().bg(rgb(0x8995a7)))
                .child(
                    now.format(if small { "%-d %b %Y" } else { "%-d %B %Y" })
                        .to_string(),
                ),
        );
    }
    div()
        .relative()
        .when(!s.fitted(), |el| el.w_full().h(px(height)))
        .when(s.fitted(), |el| {
            let (x, y) = s.fitted_padding();
            el.rounded(px(border::RADIUS)).px(px(x)).py(px(y))
        })
        .flex_none()
        .flex()
        .flex_col()
        .justify_center()
        .items_center()
        .overflow_hidden()
        .bg(rgb(BG).alpha(s.backdrop))
        .opacity(s.opacity)
        .child(content)
}

impl Render for Hud {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = Local::now();
        let model = self.model.read(cx);
        let s = &model.settings;
        let viewport = window.viewport_size();
        let layout = if s.fitted() {
            *self.normal_size.get_or_insert(viewport)
        } else {
            self.normal_size = None;
            if let Some(desktop) = &model.desktop {
                desktop.fit(None);
            }
            viewport
        };
        let width = f32::from(layout.width);
        let height = f32::from(layout.height);
        let instant = Instant::now();
        let progress = model.reminder_progress(instant);
        let show_border = s.fitted() && s.rainbow_border && window.is_visible();
        let speed = if show_border && !cx.reduce_motion() {
            s.rotation_speed
        } else {
            0.
        };
        let phase = self.rotation.advance(instant, speed);
        self.tick = if !window.is_visible() {
            None
        } else if progress.is_some() {
            window.request_animation_frame();
            None
        } else {
            let mut wait = delay(s, &now);
            if speed > 0. {
                wait = wait.min(Duration::from_secs_f32(1. / 30.));
            }
            Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                let _ = this.update(cx, |_, cx| cx.notify());
            }))
        };
        let compact = width < 192. || height < 132.;
        let header = if s.fitted() {
            0.
        } else if compact {
            32.
        } else {
            44.
        };
        let inset = if compact { 2. } else { 8. };
        let mut hud = root(&self.focus)
            .relative()
            .when(!s.fitted() && !window.is_maximized(), |el| {
                el.rounded(px(if compact { 6. } else { 11. }))
            })
            .on_key_down(cx.listener(|hud, event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.control && event.keystroke.key == "," {
                    hud.event(Event::Settings, window, cx);
                }
            }));
        if s.fitted() {
            let model = self.model.clone();
            hud = hud.items_center().justify_center().on_children_prepainted(
                move |children, window, cx| {
                    let Some(clock) = children.first() else {
                        return;
                    };
                    let Some(desktop) = &model.read(cx).desktop else {
                        return;
                    };
                    let bounds = children
                        .iter()
                        .fold(*clock, |bounds, child| bounds.union(child));
                    let scale = window.scale_factor();
                    desktop.fit(Some((
                        bounds.size.to_device_pixels(scale),
                        clock.size.to_device_pixels(scale).height,
                    )));
                },
            );
        } else {
            hud = hud.child(self.header(s, width, header, window, cx));
        }
        hud = hud.child(
            face(s, &now, width, (height - header).max(1.))
                .when(show_border, |el| {
                    el.child(border::rainbow(s.border_thickness, phase))
                })
                .id("clock-face")
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|hud, _, w, cx| hud.event(Event::Settings, w, cx)),
                )
                .when(s.hide_toolbar && !s.click_through, |el| {
                    let restore = change(&self.model, |s| s.hide_toolbar = false);
                    el.cursor_grab()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|hud, event: &MouseDownEvent, _, _| {
                                hud.grab_offset = event.position;
                            }),
                        )
                        .on_drag(cx.entity(), |hud, _, window, cx| {
                            hud.update(cx, |hud, cx| hud.drag_clock(window, cx));
                            cx.new(|_| Empty)
                        })
                        .on_drag_move::<Entity<Hud>>(cx.listener(|hud, _, window, cx| {
                            hud.drag_clock(window, cx);
                        }))
                        .on_click(move |event, window, cx| {
                            if event.click_count() == 2 || event.is_keyboard() {
                                restore(event, window, cx);
                            }
                        })
                }),
        );
        if !s.fitted() && !window.is_maximized() {
            let edge = if compact { 3. } else { 6. };
            for (x, y) in [(0., 0.), (4., 0.), (0., 4.), (8., 0.), (4., 4.), (0., 8.)] {
                if compact && x + y > 4. {
                    break;
                }
                hud = hud.child(
                    div()
                        .absolute()
                        .right(px(edge + x))
                        .bottom(px(edge + y))
                        .size(px(2.))
                        .rounded_full()
                        .bg(rgb(0x8794a4)),
                );
            }
        }
        let message = if progress.is_some() {
            let hotkey = model
                .desktop
                .as_ref()
                .is_some_and(Desktop::hotkey_available);
            Some(match (hotkey, width < 180.) {
                (true, false) => "Ctrl + Shift + C to unlock",
                (false, false) => "Click the tray icon to unlock",
                (true, true) => "Ctrl+Shift+C to unlock",
                (false, true) => "Tray icon to unlock",
            })
        } else if model.read_only {
            Some("Settings unreadable · Saving paused")
        } else {
            model.error.as_deref()
        };
        if let Some(message) = message {
            let inset = px(inset);
            hud = hud.child(
                div()
                    .when(s.fitted(), |el| {
                        el.flex_none().w(px(width.min(200.))).mt(px(4.))
                    })
                    .when(!s.fitted(), |el| {
                        el.absolute().bottom(inset).left(inset).right(inset)
                    })
                    .overflow_hidden()
                    .bg(rgb(0x293441))
                    .rounded(px(if compact { 4. } else { 6. }))
                    .text_center()
                    .line_height(px(NOTICE_LINE))
                    .text_size(px(if width < 130. {
                        9.5
                    } else if compact {
                        11.
                    } else {
                        12.
                    }))
                    .child(div().py(inset).child(message.to_string()))
                    .when_some(progress, |el, remaining| {
                        el.child(
                            div()
                                .w_full()
                                .h(px(PROGRESS_HEIGHT))
                                .bg(rgb(0x435363))
                                .child(div().h_full().w(relative(remaining)).bg(rgb(MINT))),
                        )
                    }),
            );
        }
        hud
    }
}
