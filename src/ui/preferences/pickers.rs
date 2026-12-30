use super::*;

impl Preferences {
    pub(super) fn font_controls(&self, s: &Settings, cx: &Context<Self>) -> Div {
        let digital = self.tab == 2;
        let font = if digital {
            &s.digital_font
        } else {
            &s.analog_font
        };
        let range = if digital {
            (10., 200., 1.)
        } else {
            (8., 72., 1.)
        };
        let segments = digital && s.segments;
        let mut controls = panel();
        if !segments {
            controls = controls.child(
                button("Font family")
                    .justify_between()
                    .h(px(42.))
                    .px_1()
                    .child("Font family")
                    .child(
                        row()
                            .gap_2()
                            .text_color(rgb(MUTED))
                            .child(font.family.clone())
                            .child(icon("\u{e76c}", 12.)),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.picker = Some(Picker::Font);
                        this.scroll.set_offset(Point::default());
                        cx.notify();
                    })),
            );
        }
        controls = controls.child(
            self.range("Font size", font.size, range, " px", move |s, v| {
                if digital {
                    s.digital_font.size = v;
                } else {
                    s.analog_font.size = v;
                }
            }),
        );
        if !segments {
            controls = controls.child(self.range(
                "Font weight",
                font.weight as f32,
                (100., 900., 100.),
                "",
                move |s, v| {
                    if digital {
                        s.digital_font.weight = v as u16;
                    } else {
                        s.analog_font.weight = v as u16;
                    }
                },
            ));
        }
        section("Typography").child(controls)
    }

    fn back(&self, label: &'static str, cx: &Context<Self>) -> Stateful<Div> {
        button(label)
            .h(px(32.))
            .gap_2()
            .px_2()
            .text_color(rgb(MINT))
            .child(icon("\u{e72b}", 14.))
            .child(label)
            .on_click(cx.listener(|this, _, _, cx| {
                this.picker = None;
                cx.notify();
            }))
    }

    pub(super) fn font_picker(&self, s: &Settings, cx: &Context<Self>) -> Div {
        let digital = self.tab == 2;
        let current = if digital {
            &s.digital_font.family
        } else {
            &s.analog_font.family
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(row().child(self.back("Font family", cx)))
            .child(panel().children(self.fonts.iter().map(|family| {
                let name = family.clone();
                button(format!("font-{name}"))
                    .justify_between()
                    .h(px(35.))
                    .px_2()
                    .child(name.clone())
                    .when(name == *current, |el| {
                        el.child(icon("\u{e73e}", 13.).text_color(rgb(MINT)))
                    })
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.model.update(cx, |m, cx| {
                            m.edit(cx, |s| {
                                let font = if digital {
                                    &mut s.digital_font
                                } else {
                                    &mut s.analog_font
                                };
                                font.family = name.clone();
                            })
                        });
                        this.picker = None;
                        cx.notify();
                    }))
            })))
    }

    pub(super) fn hand_colors(&self, s: &Settings, cx: &Context<Self>) -> Div {
        section("Hand colors").child(
            panel().children(["Hour", "Minute", "Second"].into_iter().enumerate().map(
                |(i, name)| {
                    row().h(px(44.)).justify_between().child(name).child(
                        row().gap_1().children(
                            ["Stroke", "Fill", "Text"]
                                .into_iter()
                                .enumerate()
                                .map(|(j, label)| {
                                    let color = s.colors[i];
                                    let value = [color.stroke, color.fill, color.text][j];
                                    button(format!("{name} {label}"))
                                        .w(px(96.))
                                        .gap_2()
                                        .h(px(32.))
                                        .text_size(px(13.))
                                        .child(
                                            div()
                                                .size(px(18.))
                                                .rounded_full()
                                                .bg(rgb(value))
                                                .border_1()
                                                .border_color(rgba(0xffffff50)),
                                        )
                                        .child(label)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.picker = Some(Picker::Color(i, j));
                                            this.scroll.set_offset(Point::default());
                                            cx.notify();
                                        }))
                                }),
                        ),
                    )
                },
            )),
        )
    }

    pub(super) fn color_picker(&self, s: &Settings, i: usize, j: usize, cx: &Context<Self>) -> Div {
        let color = s.colors[i];
        let value = [color.stroke, color.fill, color.text][j];
        let set = move |s: &mut Settings, v: u32| {
            let color = &mut s.colors[i];
            match j {
                0 => color.stroke = v,
                1 => color.fill = v,
                _ => color.text = v,
            }
        };
        let mut sliders = panel();
        for (label, shift) in [("Red", 16), ("Green", 8), ("Blue", 0)] {
            sliders = sliders.child(self.range(
                label,
                ((value >> shift) & 255u32) as f32,
                (0., 255., 1.),
                "",
                move |s, v| set(s, (value & !(255u32 << shift)) | ((v as u32) << shift)),
            ));
        }
        let swatches = [
            0xf5f7fa, 0xc4cedb, 0x10161b, 0x59e3bc, 0x6daeff, 0xb8a1ff, 0xf090c4, 0xff6268,
            0xff9962, 0xfdd765,
        ];
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                row()
                    .justify_between()
                    .child(self.back("Hand colors", cx))
                    .child(format!(
                        "{} · {}",
                        ["Hour", "Minute", "Second"][i],
                        ["Stroke", "Fill", "Text"][j]
                    )),
            )
            .child(row().h(px(80.)).rounded(px(10.)).bg(rgb(value)))
            .child(
                row()
                    .justify_between()
                    .child(format!("#{value:06X}"))
                    .child(row().gap_2().children(swatches.into_iter().map(|v| {
                        button(format!("Use #{v:06X}"))
                            .size(px(31.))
                            .rounded_full()
                            .border_1()
                            .border_color(rgb(if v == value { MINT } else { LINE }))
                            .child(div().size(px(24.)).rounded_full().bg(rgb(v)))
                            .on_click(change(&self.model, move |s| set(s, v)))
                    }))),
            )
            .child(sliders)
    }
}
