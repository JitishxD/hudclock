use std::{fs, process::Command};

mod pickers;

use gpui::{prelude::*, *};

use super::controls::*;
use crate::{
    clock::Format,
    desktop,
    model::Model,
    settings::{self, Settings, Shape, Style},
};

const TABS: [&str; 7] = [
    "Time",
    "Analog",
    "Digital",
    "Behavior",
    "Transparency",
    "Settings",
    "About",
];

pub fn open(model: &Entity<Model>, window: &Window, cx: &mut App) {
    if let Some(open) = cx
        .windows()
        .into_iter()
        .find(|w| w.downcast::<Preferences>().is_some())
    {
        let _ = open.update(cx, |_, window, _| window.activate_window());
        return;
    }
    let rect = window.bounds();
    let mut bounds = Bounds::centered(None, size(px(570.), px(646.)), cx);
    if let Some(display) = window.display(cx) {
        let work = display.visible_bounds();
        bounds.size.height = bounds.size.height.min(work.size.height);
        let right = rect.right() + px(16.);
        let left = rect.left() - px(16.) - bounds.size.width;
        bounds.origin.x = if right + bounds.size.width <= work.right() {
            right
        } else if left >= work.left() {
            left
        } else if rect.center().x <= work.center().x {
            work.right() - bounds.size.width
        } else {
            work.left()
        };
        bounds.origin.y = (rect.center().y - bounds.size.height * 0.5)
            .clamp(work.top(), work.bottom() - bounds.size.height);
    }
    let model = model.clone();
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        is_resizable: false,
        is_minimizable: false,
        ..Default::default()
    };
    cx.open_window(options, move |window, cx| {
        window.set_window_title("HudClock Settings");
        if let Some(desktop) = &model.read(cx).desktop
            && let Err(e) = desktop.attach_settings(window)
        {
            eprintln!("Could not keep settings above clock: {e}");
        }
        cx.new(|cx| {
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            cx.observe(&model, |_, _, cx| cx.notify()).detach();
            Preferences {
                model,
                focus,
                tab: 0,
                fonts: cx.text_system().all_font_names(),
                picker: None,
                scroll: ScrollHandle::new(),
            }
        })
    })
    .detach_and_log_err(cx);
}

enum Picker {
    Font,
    Color(usize, usize),
}

struct Preferences {
    model: Entity<Model>,
    focus: FocusHandle,
    tab: usize,
    fonts: Vec<String>,
    picker: Option<Picker>,
    scroll: ScrollHandle,
}

impl Render for Preferences {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let model = self.model.read(cx);
        let mut tabs = row()
            .px(px(15.))
            .justify_between()
            .border_b_1()
            .border_color(rgb(LINE));
        for (i, name) in TABS.into_iter().enumerate() {
            tabs = tabs.child(
                button(name)
                    .px(px(10.))
                    .h(px(40.))
                    .rounded_none()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgb(MUTED))
                    .when(self.tab == i, |el| {
                        el.text_color(rgb(MINT))
                            .border_b_2()
                            .border_color(rgb(MINT))
                    })
                    .child(name)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.tab = i;
                        this.picker = None;
                        this.scroll.set_offset(Point::default());
                        cx.notify();
                    })),
            );
        }
        let reset = button("Reset defaults")
            .h(px(32.))
            .px_3()
            .text_size(px(13.))
            .text_color(rgb(MUTED))
            .child("Reset defaults")
            .on_click(change(&self.model, |s| {
                *s = Settings {
                    bounds: s.bounds,
                    maximized: s.maximized,
                    ..Settings::default()
                };
            }));
        let close = button("Close settings")
            .h(px(32.))
            .px_5()
            .bg(rgb(MINT))
            .text_color(rgb(BG))
            .font_weight(FontWeight::SEMIBOLD)
            .child("Close")
            .on_click(|_, w, _| w.remove_window());
        let scroll = self.scroll.clone();
        root(&self.focus)
            .bg(rgb(BG))
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if matches!(e.keystroke.key.as_str(), "pageup" | "pagedown") {
                    let delta = if e.keystroke.key == "pageup" {
                        0.9
                    } else {
                        -0.9
                    };
                    this.scroll.set_offset(
                        this.scroll.offset()
                            + point(px(0.), this.scroll.bounds().size.height * delta),
                    );
                    cx.notify();
                } else if e.keystroke.key == "escape" {
                    if this.picker.take().is_none() {
                        window.remove_window();
                    } else {
                        cx.notify()
                    }
                }
            }))
            .child(
                row()
                    .h(px(54.))
                    .pl(px(23.))
                    .pr(px(14.))
                    .child(
                        row()
                            .h_full()
                            .flex_grow(1.)
                            .gap(px(10.))
                            .window_control_area(WindowControlArea::Drag)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(17.))
                            .child(AppIcon(26.))
                            .child("HudClock settings"),
                    )
                    .child(close_button().on_click(|_, w, _| w.remove_window())),
            )
            .child(tabs)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .child(
                        div()
                            .id("settings-scroll")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.scroll)
                            .child(self.page(model, cx)),
                    )
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |b, _, window, _| {
                                let max = scroll.max_offset().y;
                                if max > px(0.) {
                                    let h = b.size.height;
                                    let thumb = (h * (h / (h + max))).max(px(24.));
                                    let y = b.top() - (h - thumb) * (scroll.offset().y / max);
                                    let bar = Bounds::new(point(b.left(), y), size(px(4.), thumb));
                                    window
                                        .paint_quad(fill(bar, rgb(0x515e70)).corner_radii(px(2.)));
                                }
                            },
                        )
                        .absolute()
                        .right(px(5.))
                        .top(px(4.))
                        .bottom(px(4.))
                        .w(px(4.)),
                    ),
            )
            .child(
                row()
                    .h(px(62.))
                    .px(px(15.))
                    .justify_between()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .child(reset)
                    .children(
                        model
                            .error
                            .clone()
                            .map(|e| div().text_size(px(12.)).text_color(rgb(0xffb48a)).child(e)),
                    )
                    .child(close),
            )
    }
}

fn section(label: &'static str) -> Div {
    div().flex().flex_col().gap(px(8.)).child(
        div()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(MUTED))
            .child(label),
    )
}

fn panel() -> Div {
    div()
        .flex()
        .flex_col()
        .bg(rgb(PANEL))
        .border_1()
        .border_color(rgb(LINE))
        .rounded(px(10.))
        .px(px(14.))
        .py(px(3.))
}

fn hint(message: impl Into<SharedString>) -> Div {
    div()
        .text_color(rgb(MUTED))
        .text_size(px(13.))
        .line_height(px(19.))
        .child(message.into())
}

fn toggle(label: &'static str, value: bool) -> Stateful<Div> {
    button(label)
        .h(px(41.))
        .w_full()
        .px_1()
        .justify_between()
        .role(Role::Switch)
        .aria_toggled(if value { Toggled::True } else { Toggled::False })
        .child(label)
        .child(
            row()
                .w(px(34.))
                .h(px(19.))
                .px(px(3.))
                .rounded_full()
                .bg(rgb(if value { MINT } else { 0x495364 }))
                .when(value, |el| el.justify_end())
                .child(
                    div()
                        .size(px(13.))
                        .rounded_full()
                        .bg(rgb(if value { BG } else { TEXT })),
                ),
        )
}

impl Preferences {
    fn switch(
        &self,
        name: &'static str,
        value: bool,
        set: impl Fn(&mut Settings, bool) + 'static,
    ) -> Stateful<Div> {
        toggle(name, value).on_click(change(&self.model, move |s| set(s, !value)))
    }

    fn options<T: Copy + PartialEq + 'static, const N: usize>(
        &self,
        name: &'static str,
        current: T,
        choices: [(&'static str, T); N],
        set: fn(&mut Settings, T),
    ) -> Div {
        section(name).child(
            row()
                .p(px(4.))
                .gap(px(3.))
                .rounded(px(10.))
                .bg(rgb(PANEL))
                .border_1()
                .border_color(rgb(LINE))
                .children(choices.into_iter().map(|(label, value)| {
                    button(label)
                        .flex_1()
                        .h(px(34.))
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(MUTED))
                        .when(current == value, |el| {
                            el.bg(rgb(0x23413e)).text_color(rgb(MINT))
                        })
                        .child(label)
                        .on_click(change(&self.model, move |s| set(s, value)))
                })),
        )
    }

    fn range(
        &self,
        label: &'static str,
        value: f32,
        range: (f32, f32, f32),
        unit: &str,
        set: impl Fn(&mut Settings, f32) + 'static,
    ) -> Div {
        let text = match unit {
            "%" => format!("{:.0}%", value * 100.),
            "×" => format!("{value:.1}×"),
            _ => format!("{value:.0}{unit}"),
        };
        row()
            .h(px(43.))
            .px_1()
            .justify_between()
            .child(label)
            .child(
                row()
                    .gap_3()
                    .child(slider(&self.model, label, value, range, set).w(px(205.)))
                    .child(
                        div()
                            .w(px(54.))
                            .text_right()
                            .text_color(rgb(MINT))
                            .text_size(px(13.))
                            .child(text),
                    ),
            )
    }

    fn page(&self, m: &Model, cx: &Context<Self>) -> Div {
        let s = &m.settings;
        let page = div().p(px(22.)).flex().flex_col().gap(px(18.));
        match self.picker {
            Some(Picker::Font) => return page.child(self.font_picker(s, cx)),
            Some(Picker::Color(i, j)) => return page.child(self.color_picker(s, i, j, cx)),
            None => {}
        }
        match self.tab {
            0 => page
                .child(self.options(
                    "Clock display",
                    s.digital,
                    [("Analog", false), ("Digital", true)],
                    |s, v| s.digital = v,
                ))
                .child(self.options(
                    "Time format",
                    s.format,
                    [
                        ("12-hour", Format::Twelve),
                        ("24-hour", Format::TwentyFour),
                        ("Metric", Format::Metric),
                    ],
                    |s, v| s.format = v,
                ))
                .child(
                    section("Display options").child(
                        panel()
                            .child(self.switch("Show minutes", s.minutes, |s, v| s.minutes = v))
                            .child(self.switch("Show seconds", s.seconds, |s, v| s.seconds = v))
                            .child(self.switch("Show date", s.date, |s, v| s.date = v))
                            .when(s.format == Format::Metric, |el| {
                                el.child(self.switch(
                                    "Show standard time below metric time",
                                    s.reference_time,
                                    |s, v| s.reference_time = v,
                                ))
                            }),
                    ),
                )
                .when(s.format == Format::Metric, |el| {
                    el.child(hint(
                        "A metric day has 10 hours of 100 minutes. Each minute has 100 seconds.",
                    ))
                }),
            1 => page
                .child(self.options(
                    "Clock style",
                    s.style,
                    [
                        ("Hands", Style::Hands),
                        ("Circles", Style::Circles),
                        ("Hands + circles", Style::Both),
                    ],
                    |s, v| s.style = v,
                ))
                .child(self.options(
                    "Clock shape",
                    s.shape,
                    [
                        ("Circle", Shape::Circle),
                        ("Projected rectangle", Shape::Projected),
                        ("Rectangle path", Shape::Perimeter),
                    ],
                    |s, v| s.shape = v,
                ))
                .child(
                    section("Display options").child(
                        panel()
                            .child(self.switch("Show minute hand", s.minutes, |s, v| s.minutes = v))
                            .child(self.switch("Show second hand", s.seconds, |s, v| s.seconds = v))
                            .child(self.switch("Smooth movement", s.smooth, |s, v| s.smooth = v))
                            .when(s.smooth, |el| {
                                el.child(self.range(
                                    "Updates per second",
                                    s.fps as f32,
                                    (1., 120., 1.),
                                    "",
                                    |s, v| s.fps = v as u32,
                                ))
                            })
                            .when(s.style != Style::Hands, |el| {
                                el.child(
                                    self.switch("Numbers in circles", s.numbers, |s, v| {
                                        s.numbers = v
                                    }),
                                )
                            })
                            .when(s.style != Style::Circles, |el| {
                                el.child(
                                    self.switch("Center dot", s.center_dot, |s, v| {
                                        s.center_dot = v
                                    }),
                                )
                            })
                            .child(self.range(
                                "Element scale",
                                s.scale,
                                (0.5, 10., 0.1),
                                "×",
                                |s, v| s.scale = v,
                            )),
                    ),
                )
                .child(self.font_controls(s, cx))
                .child(self.hand_colors(s, cx)),
            2 => page
                .child(self.options(
                    "Digital clock style",
                    s.segments,
                    [("Modern", false), ("Seven-segment", true)],
                    |s, v| s.segments = v,
                ))
                .child(self.font_controls(s, cx))
                .child(
                    section("Display options").child(
                        panel()
                            .child(self.switch("Show minutes", s.minutes, |s, v| s.minutes = v))
                            .when(s.minutes, |el| {
                                el.child(
                                    self.switch("Show seconds", s.seconds, |s, v| s.seconds = v),
                                )
                            })
                            .child(self.switch("Show date", s.date, |s, v| s.date = v)),
                    ),
                ),
            3 => {
                let hotkey = m
                    .desktop
                    .as_ref()
                    .is_some_and(desktop::Desktop::hotkey_available);
                page.child(
                    section("Window").child(
                        panel()
                            .child(self.switch("Always on top", s.pinned, |s, v| s.pinned = v))
                            .child(self.switch("Click-through", s.click_through, |s, v| {
                                s.click_through = v
                            }))
                            .child(
                                self.switch("Show click-through reminder", s.notice, |s, v| {
                                    s.notice = v
                                }),
                            )
                            .child(
                                hint(if hotkey {
                                    "Press Ctrl + Shift + C to toggle click-through."
                                } else {
                                    "Ctrl + Shift + C is unavailable. Use the tray icon to unlock."
                                })
                                .px_1()
                                .pb_2(),
                            ),
                    ),
                )
                .child(
                    section("Taskbar and system tray").child(
                        panel()
                            .child(self.switch("Hide from taskbar", s.hide_taskbar[0], |s, v| {
                                s.hide_taskbar[0] = v;
                                if v {
                                    s.show_tray[0] = true;
                                }
                            }))
                            .child(self.switch(
                                "Hide from taskbar in click-through",
                                s.hide_taskbar[1],
                                |s, v| s.hide_taskbar[1] = v,
                            ))
                            .child(self.switch("Show tray icon", s.show_tray[0], |s, v| {
                                s.show_tray[0] = v;
                                if !v {
                                    s.hide_taskbar[0] = false;
                                }
                            }))
                            .child(self.switch(
                                "Show tray icon in click-through",
                                s.show_tray[1],
                                |s, v| s.show_tray[1] = v,
                            )),
                    ),
                )
                .child(section("Startup").child(panel().child(
                    toggle("Start HudClock when I sign in", m.at_login).on_click(cx.listener(
                        |this, _, _, cx| {
                            this.model.update(cx, |m, cx| {
                                match settings::set_at_login(!m.at_login) {
                                    Ok(()) => {
                                        m.at_login = !m.at_login;
                                        m.error = None;
                                    }
                                    Err(e) => m.error = Some(e.to_string()),
                                }
                                cx.notify();
                            })
                        },
                    )),
                )))
            }
            4 => page
                .child(
                    section("Transparency").child(
                        panel()
                            .child(self.range(
                                "Window opacity",
                                s.opacity,
                                (0.05, 1., 0.05),
                                "%",
                                |s, v| s.opacity = v,
                            ))
                            .child(self.range(
                                "Dark backdrop",
                                s.backdrop,
                                (0., 1., 0.01),
                                "%",
                                |s, v| s.backdrop = v,
                            ))
                            .child(self.range(
                                "Clock elements",
                                s.elements,
                                (0., 1., 0.01),
                                "%",
                                |s, v| s.elements = v,
                            )),
                    ),
                )
                .child(
                    section("Hidden toolbar and click-through").child(
                        panel()
                            .child(self.range(
                                "Horizontal padding",
                                s.padding_x,
                                (0., settings::MAX_PADDING, 1.),
                                " px",
                                |s, v| s.padding_x = v,
                            ))
                            .child(self.range(
                                "Vertical padding",
                                s.padding_y,
                                (0., settings::MAX_PADDING, 1.),
                                " px",
                                |s, v| s.padding_y = v,
                            ))
                            .child(self.switch("Rainbow border", s.rainbow_border, |s, v| {
                                s.rainbow_border = v
                            }))
                            .when(s.rainbow_border, |el| {
                                el.child(self.range(
                                    "Border thickness",
                                    s.border_thickness,
                                    (1., settings::MAX_BORDER_THICKNESS, 1.),
                                    " px",
                                    |s, v| s.border_thickness = v,
                                ))
                                .child(self.range(
                                    "Rotation speed",
                                    s.rotation_speed,
                                    (0., settings::MAX_ROTATION_SPEED, 0.1),
                                    "×",
                                    |s, v| s.rotation_speed = v,
                                ))
                            }),
                    ),
                ),
            5 => page.child(
                section("Application settings").child(
                    panel()
                        .gap_3()
                        .py_4()
                        .child(if m.read_only {
                            "Saving paused. Check hudclock-rs.json and restart."
                        } else {
                            "Changes save automatically to hudclock-rs.json."
                        })
                        .child(hint(
                            settings::directory()
                                .map(|dir| dir.display().to_string())
                                .unwrap_or_default(),
                        ))
                        .child(
                            button("Open settings folder")
                                .bg(rgb(LINE))
                                .px_4()
                                .h(px(34.))
                                .child("Open settings folder")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let result = settings::directory().and_then(|dir| {
                                        fs::create_dir_all(&dir)?;
                                        Command::new("explorer.exe").arg(dir).spawn()
                                    });
                                    if let Err(e) = result {
                                        this.model.update(cx, |m, cx| {
                                            m.error = Some(e.to_string());
                                            cx.notify();
                                        });
                                    }
                                })),
                        ),
                ),
            ),
            _ => page
                .items_center()
                .pt(px(68.))
                .child(AppIcon(88.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(26.))
                        .child("HudClock"),
                )
                .child(hint(concat!(
                    "Version ",
                    env!("CARGO_PKG_VERSION"),
                    "   ·   Rust + GPUI   ·   ",
                    env!("CARGO_PKG_LICENSE")
                )))
                .child(hint("A floating clock for your Windows desktop.")),
        }
    }
}
