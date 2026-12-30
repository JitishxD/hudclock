use std::{cell::Cell, rc::Rc};

use gpui::{prelude::*, *};

use crate::{model::Model, settings::Settings};

pub const BG: u32 = 0x12161c;
pub const PANEL: u32 = 0x1b2029;
pub const LINE: u32 = 0x303741;
pub const TEXT: u32 = 0xf2f6fc;
pub const MUTED: u32 = 0xaab6c6;
pub const MINT: u32 = 0x59e3bc;

pub fn root(focus: &FocusHandle) -> Div {
    div()
        .track_focus(focus)
        .size_full()
        .flex()
        .flex_col()
        .overflow_hidden()
        .font_family("Segoe UI")
        .text_size(px(14.))
        .text_color(rgb(TEXT))
        .on_key_down(|e, window, cx| {
            if e.keystroke.key == "tab" {
                if e.keystroke.modifiers.shift {
                    window.focus_prev(cx)
                } else {
                    window.focus_next(cx)
                }
            }
        })
}

pub fn row() -> Div {
    div().flex().items_center().flex_none()
}

#[derive(IntoElement)]
pub struct AppIcon(pub f32);

impl RenderOnce for AppIcon {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let pixels = (self.0 * window.scale_factor()).round() as u32;
        let icon = window.use_keyed_state(("app-icon", pixels), cx, |_, cx| {
            cx.svg_renderer()
                .render_single_frame(
                    include_bytes!("../../assets/hudclock.svg"),
                    pixels as f32 / 256.,
                )
                .expect("invalid embedded HudClock SVG")
        });
        img(icon.read(cx).clone()).size(px(self.0)).flex_none()
    }
}

pub fn icon(glyph: &'static str, size: f32) -> Div {
    div()
        .font_family("Segoe MDL2 Assets")
        .text_size(px(size))
        .line_height(px(size))
        .child(glyph)
}

fn clickable(label: impl Into<SharedString>) -> Stateful<Div> {
    let label = label.into();
    row()
        .id(label.clone())
        .aria_label(label)
        .role(Role::Button)
        .focusable()
        .tab_stop(true)
        .focus_visible(|el| el.bg(rgb(0x405163)))
        .cursor_pointer()
        .justify_center()
        .rounded(px(6.))
        .active(|el| el.opacity(0.7))
}

pub fn button(label: impl Into<SharedString>) -> Stateful<Div> {
    clickable(label).hover(|el| el.bg(rgb(0x313b49)).text_color(rgb(TEXT)))
}

struct Tooltip(&'static str);
impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(rgb(0x303846))
            .text_color(rgb(TEXT))
            .font_family("Segoe UI")
            .text_size(px(12.))
            .rounded(px(5.))
            .px_2()
            .py_1()
            .child(self.0)
    }
}

fn toolbar_button(label: &'static str) -> Stateful<Div> {
    clickable(label)
        .group("toolbar-button")
        .size(px(30.))
        .rounded(px(7.))
        .text_color(rgb(0xc1cbd8))
        .tooltip(move |_, cx| cx.new(|_| Tooltip(label)).into())
}

pub fn tool(label: &'static str) -> Stateful<Div> {
    toolbar_button(label).hover(|el| el.bg(rgb(0x374252)).text_color(rgb(TEXT)))
}

pub fn tool_icon(data: &[u8], size: f32) -> Svg {
    svg()
        .data(data)
        .size(px(size))
        .text_color(rgb(0xc1cbd8))
        .group_hover("toolbar-button", |el| el.text_color(white()))
}

pub fn close_button() -> Stateful<Div> {
    toolbar_button("Close")
        .hover(|el| el.bg(rgb(0xc83c50)))
        .child(tool_icon(
            include_bytes!("../../assets/icons/close.svg"),
            16.,
        ))
}

pub fn change(
    model: &Entity<Model>,
    set: impl Fn(&mut Settings) + 'static,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
    let model = model.clone();
    move |_, _, cx| model.update(cx, |m, cx| m.edit(cx, &set))
}

struct Drag(&'static str);
impl Render for Drag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub fn slider(
    model: &Entity<Model>,
    label: &'static str,
    value: f32,
    range: (f32, f32, f32),
    update: impl Fn(&mut Settings, f32) + 'static,
) -> Stateful<Div> {
    let (min, max, step) = range;
    let fraction = (value - min) / (max - min);
    let model = model.clone();
    let set = Rc::new(move |v: f32, cx: &mut App| {
        let v = (min + ((v - min) / step).round() * step).clamp(min, max);
        model.update(cx, |m, cx| m.edit(cx, |s| update(s, v)));
    });
    let bounds = Rc::new(Cell::new(Bounds::default()));
    let set_x = {
        let set = set.clone();
        move |x: Pixels, b: Bounds<Pixels>, cx: &mut App| {
            set(min + (max - min) * ((x - b.left()) / b.size.width), cx);
        }
    };
    let click = set_x.clone();
    let hit = bounds.clone();
    row()
        .id(format!("slider-{label}"))
        .focusable()
        .tab_stop(true)
        .role(Role::Slider)
        .aria_label(label)
        .aria_numeric_value(value as f64)
        .aria_min_numeric_value(min as f64)
        .aria_max_numeric_value(max as f64)
        .h(px(26.))
        .relative()
        .cursor_pointer()
        .rounded_md()
        .focus_visible(|el| el.bg(rgb(LINE)))
        .on_mouse_down(MouseButton::Left, move |e, _, cx| {
            click(e.position.x, hit.get(), cx)
        })
        .on_drag(Drag(label), move |_, _, _, cx| cx.new(|_| Drag(label)))
        .on_drag_move::<Drag>(move |e, _, cx| {
            if e.drag(cx).0 == label {
                set_x(e.event.position.x, e.bounds, cx);
            }
        })
        .on_key_down(move |e, _, cx| match e.keystroke.key.as_str() {
            "left" | "down" => set(value - step, cx),
            "right" | "up" => set(value + step, cx),
            "home" => set(min, cx),
            "end" => set(max, cx),
            _ => {}
        })
        .child(
            canvas(move |b, _, _| bounds.set(b), |_, _, _, _| {})
                .absolute()
                .size_full(),
        )
        .child(
            div()
                .w_full()
                .h(px(4.))
                .rounded_full()
                .bg(rgb(0x384352))
                .child(
                    div()
                        .w(relative(fraction))
                        .h_full()
                        .rounded_full()
                        .bg(rgb(MINT)),
                ),
        )
        .child(
            div()
                .absolute()
                .left(relative(fraction))
                .ml(px(-6.))
                .size(px(12.))
                .rounded_full()
                .bg(rgb(TEXT)),
        )
}
