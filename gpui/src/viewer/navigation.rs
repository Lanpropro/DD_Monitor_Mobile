use super::*;

impl Viewer {
    fn pages(&self) -> [(Page, &'static str, &'static str); 3] {
        let mut pages = PAGES;
        if self.wall.profile.prefs.reverse {
            pages.swap(0, 1);
        }
        pages
    }

    pub(super) fn top_tabs(&self, width: f32, cx: &Context<Self>) -> Div {
        let on_wall = self.wall.page == Page::Wall;
        let theme = Theme::new(self.wall.profile.prefs.light);
        let mut tabs = at(0., 0., width, TAB_HEIGHT)
            .occlude()
            .flex()
            .items_center()
            .justify_center()
            .when(!on_wall, |e| e.bg(rgb(theme.rail)));
        for (page, title, glyph) in self.pages() {
            let active = page == self.wall.page;
            let color = if on_wall {
                WHITE
            } else if active {
                theme.text
            } else {
                theme.muted
            };
            let item = div()
                .flex()
                .items_center()
                .justify_center()
                .gap(px(8.))
                .child(icon(
                    if active && page == Page::Follows {
                        "heart-on"
                    } else {
                        glyph
                    },
                    21.,
                    color,
                ))
                .when(self.wall.profile.prefs.labels, |item| {
                    item.child(label(title, 15., color))
                })
                .relative()
                .w(px(104.))
                .h(px(TAB_HEIGHT))
                .when(active, |item| {
                    item.font_weight(FontWeight::SEMIBOLD).child(
                        at(36., TAB_HEIGHT - 6., 32., 3.)
                            .rounded_full()
                            .bg(rgb(BLUE)),
                    )
                });
            tabs = tabs.child(tool(item, title, Action::Page(page), cx).aria_selected(active));
        }
        at(0., 0., width, TAB_HEIGHT)
            .when(on_wall, |e| {
                e.child(at(0., 0., width, TAB_HEIGHT + 28.).bg(linear_gradient(
                    180.,
                    linear_color_stop(rgba(0x0d1117ee), 0.20),
                    linear_color_stop(rgba(0x0d111700), 1.),
                )))
            })
            .child(tap(tabs, Action::Stay, cx))
            .when(on_wall && width >= 700. && self.diagnostics.active(), |e| {
                e.child(self.mark_problem(width - 132., 4., cx))
            })
    }

    pub(super) fn dock(&self, width: f32, height: f32, cx: &Context<Self>) -> Div {
        let bar = self.wall.dock == Dock::Bar;
        let narrow = bar && width < 520.;
        let t = Theme::new(self.wall.profile.prefs.light);
        let w = if bar { width } else { 330. };
        let mut dock = at(
            (width - w) / 2.,
            height - if bar { BAR_HEIGHT } else { 91. },
            w,
            if bar { BAR_HEIGHT } else { 56. },
        )
        .flex()
        .justify_center()
        .items_center()
        .gap(px(if narrow {
            4.
        } else if bar {
            18.
        } else {
            5.
        }))
        .bg(if bar { rgb(t.rail) } else { rgba(0x181c23ed) })
        .when(bar, |e| e.border_t_1())
        .when(!bar, |e| e.rounded(px(17.)).border_1())
        .border_color(if bar { rgb(t.line) } else { rgba(0xffffff38) });
        let labels = self.wall.profile.prefs.labels;
        let item = |glyph: &str, caption: &'static str, active: bool, width: f32| {
            let color = match (bar, active) {
                (true, true) => t.accent,
                (true, false) => t.muted,
                (false, true) => 0x4dd1ff,
                (false, false) => WHITE,
            };
            div()
                .w(px(width))
                .h(px(48.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .when(bar, |e| e.flex_col())
                .gap(px(if bar { 2. } else { 8. }))
                .when(active, |e| {
                    e.bg(if bar {
                        rgb(t.selected)
                    } else {
                        rgba(0x00a1d632)
                    })
                })
                .when(!active, |e| e.hover(|s| s.bg(rgba(0x00a1d61a))))
                .child(icon(glyph, if bar { 21. } else { 22. }, color))
                .when(labels, |e| {
                    e.child(if bar {
                        label(caption, 12., color).line_height(px(16.))
                    } else {
                        label(caption, 15., color)
                    })
                })
        };
        let page_width = if narrow {
            48.
        } else if bar {
            76.
        } else {
            96.
        };
        for (page, title, glyph) in self.pages() {
            let active = self.wall.page == page;
            let glyph = if active && page == Page::Follows {
                "heart-on"
            } else {
                glyph
            };
            let button = item(glyph, title, active, page_width);
            dock = dock.child(tool(button, title, Action::Page(page), cx).aria_selected(active));
        }
        if bar && self.wall.page == Page::Wall {
            let name = self.wall.layouts.name(self.wall.preset);
            let y = (BAR_HEIGHT - 48.) / 2.;
            dock = dock.child(at(12., y, 48., 48.).child(tool(
                item("layout", "布局", false, 48.),
                format!("切换布局 · {name}"),
                Action::Layouts,
                cx,
            )));
            if width >= 600. && (!self.diagnostics.active() || width >= 960.) {
                let silent = self.wall.audio.silent;
                let (glyph, caption, hint) = if silent {
                    ("mute", "恢复", "解除全部静音")
                } else {
                    ("sound", "静音", "全部静音")
                };
                dock = dock.child(
                    at(width - 112., y, 100., 48.)
                        .flex()
                        .gap(px(4.))
                        .child(tool(
                            item("mixer", "混音", false, 48.),
                            "混音",
                            Action::Audio(AudioAction::Open),
                            cx,
                        ))
                        .child(
                            tool(
                                item(glyph, caption, silent, 48.),
                                hint,
                                Action::Audio(AudioAction::Silence),
                                cx,
                            )
                            .aria_selected(silent),
                        ),
                );
            }
        }
        if self.diagnostics.active() && self.wall.page == Page::Wall && width >= 700. {
            dock = dock.child(self.mark_problem(
                if bar && width >= 960. {
                    width - 236.
                } else if bar {
                    width - 130.
                } else {
                    w + 12.
                },
                6.,
                cx,
            ));
        }
        tap(dock, Action::Stay, cx)
    }
}
