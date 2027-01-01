use super::*;
use crate::{artwork::picture, video_bridge};
use gpui_platform_windows::WindowsPlatform;
use std::rc::Rc;
mod input;

pub(super) fn motion_enabled() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION,
    };
    let mut enabled = 0i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to this live stack variable.
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
    };
    ok != 0 && enabled != 0
}

pub fn run_preview() {
    let live = video_bridge::is_live();
    let root = std::env::current_exe()
        .expect("preview executable")
        .parent()
        .unwrap()
        .join(if live {
            "dd-live-data"
        } else {
            "dd-preview-data"
        });
    video_bridge::seed(&root, live).expect("create isolated DD preview data");
    let platform = WindowsPlatform::new(false).expect("Windows graphics");
    Application::with_platform(Rc::new(platform)).run(move |cx| {
        let viewport = presets(cx, "f6");
        let bounds = Bounds::centered(None, viewport, cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                video_bridge::stop();
                cx.quit();
            }
        })
        .detach();
        let window = cx.open_window(
            WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(
                        format!("DD Monitor  ·  Windows {}     F6 平板横屏    F7 平板竖屏    F8 手机    Esc 返回",if live {"B 站实播"}else{"离线预览"}).into(),
                    ),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(360.), px(360.))),
                ..Default::default()
            },
            move |window, cx| {
                cx.new(|cx| {
                    let view = Viewer::new(Some(root), cx);
                    window.focus(&view.desktop.focus, cx);
                    cx.observe_window_activation(window, |v: &mut Viewer, w, cx| {
                        if !w.is_window_active() {
                            if v.volume_open() {
                                v.stop_volume();
                                v.wake(cx);
                                cx.notify();
                            }
                            v.cancel_button(cx);
                        }
                        if !w.is_window_active() && v.desktop.down.take().is_some() {
                            v.cancel_gesture();
                            v.wake(cx);
                            cx.notify();
                        }
                    })
                    .detach();
                    view
                })
            },
        );
        cx.spawn(async move |_| {
            window.await.expect("open DD preview");
        })
        .detach();
        cx.activate(true);
    });
}

fn presets(cx: &App, key: &str) -> Size<Pixels> {
    let available = cx
        .primary_display()
        .map(|s| s.visible_bounds().size)
        .unwrap_or(size(px(1280.), px(800.)));
    let (w, h) = match key {
        "f7" => (720.0_f32, 1024.0_f32),
        "f8" => (412., 892.),
        _ => (1280., 800.),
    };
    let scale = ((f32::from(available.width) - 60.) / w)
        .min((f32::from(available.height) - 90.) / h)
        .min(1.);
    size(
        px((w * scale).round().max(360.)),
        px((h * scale).round().max(360.)),
    )
}

pub(super) struct PreviewWindow {
    focus: FocusHandle,
    pictures: [Arc<RenderImage>; 4],
    frames: std::collections::HashMap<usize, (usize, Arc<RenderImage>)>,
    down: Option<Point<Pixels>>,
    message: Option<String>,
    pub(super) prompt: Option<input::Prompt>,
}

impl PreviewWindow {
    pub(super) fn new(cx: &App) -> Self {
        Self {
            focus: cx.focus_handle(),
            frames: Default::default(),
            pictures: [
                picture(include_bytes!("../../assets/coast.svg")),
                picture(include_bytes!("../../assets/city.svg")),
                picture(include_bytes!("../../assets/peaks.svg")),
                picture(include_bytes!("../../assets/orbit.svg")),
            ],
            down: None,
            message: None,
            prompt: None,
        }
    }
    pub(super) fn art(&self, id: usize) -> Arc<RenderImage> {
        self.pictures[id.wrapping_sub(video_bridge::FIRST) % self.pictures.len()].clone()
    }
}

impl Viewer {
    pub(super) fn prune_frames(&mut self, outputs: &[serde_json::Value], cx: &mut Context<Self>) {
        // Keep the frozen frame while a paused room changes quality.
        self.desktop.frames.retain(|id, (generation, image)| {
            if outputs.iter().any(|o| {
                o["id"] == *id
                    && (o["generation"] == *generation
                        || o["paused"] == true
                        || o["pagePause"] == true)
            }) {
                return true;
            }
            cx.drop_image(image.clone(), None);
            false
        });
    }
    pub(super) fn desktop_event(
        &mut self,
        id: usize,
        generation: usize,
        data: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if data == "pixels" {
            if let Some(image) = video_bridge::frame(id, generation) {
                if let Some((_, old)) = self.desktop.frames.insert(id, (generation, image)) {
                    cx.drop_image(old, None);
                }
                cx.notify();
            }
            return true;
        }
        if let Some(message) = data.strip_prefix("desktop:") {
            self.desktop.message = Some(message.into());
        } else if let Some(input) = data.strip_prefix("input:") {
            self.desktop.prompt = input::Prompt::open(input);
        } else {
            return false;
        }
        cx.notify();
        true
    }

    pub(super) fn desktop_tile(
        &self,
        tile: Div,
        p: Preview,
        w: f32,
        h: f32,
        controls: bool,
    ) -> Div {
        let zoom = self.wall.video_zoom(p);
        let id = p.live.unwrap();
        let live = video_bridge::is_live();
        let (image, fit) = if live {
            let Some((_, img)) = self
                .desktop
                .frames
                .get(&id)
                .filter(|(generation, _)| p.paused || *generation == p.refreshes)
            else {
                return tile.bg(rgb(0x101114));
            };
            use crate::monitor::Fit;
            (
                img.clone(),
                match p.fit {
                    Fit::Contain => ObjectFit::Contain,
                    Fit::Cover => ObjectFit::Cover,
                    Fit::Stretch => ObjectFit::Fill,
                },
            )
        } else {
            (self.desktop.art(id), ObjectFit::Cover)
        };
        tile.bg(rgb(0x101114))
            .child(
                img(image)
                    .absolute()
                    .left(px((1. - zoom) * w / 2.))
                    .top(px((1. - zoom) * h / 2.))
                    .w(px(w * zoom))
                    .h(px(h * zoom))
                    .object_fit(fit),
            )
            .when(!controls && !live, |tile| {
                tile.child(
                    label("离线示例", 11., WHITE)
                        .absolute()
                        .bottom(px(9.))
                        .right(px(10.))
                        .rounded(px(5.))
                        .bg(rgba(0x14172095))
                        .px(px(8.))
                        .h(px(21.)),
                )
            })
    }

    // Keep the text prompt and modal sheets isolated from the page behind them.
    pub(super) fn tools_available(&self) -> bool {
        self.desktop.prompt.is_none()
            && self.desktop.message.is_none()
            && self.wall.overlay.is_none()
            && !self.wall.drawer_open()
    }

    pub(super) fn focus_preview(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.desktop.focus, cx);
    }

    pub(super) fn desktop_root(
        &self,
        root: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        if !self.tools_available() || window.focused(cx).is_none() {
            self.focus_preview(window, cx);
        }
        let start = cx.listener(|v: &mut Viewer, e: &MouseDownEvent, w, cx| {
            if v.desktop.prompt.is_some() || e.button != MouseButton::Left {
                return;
            }
            if v.desktop.message.take().is_some() {
                cx.stop_propagation();
                cx.notify();
                return;
            }
            if v.accepts_mouse(e.position, w) {
                v.desktop.down = Some(e.position);
                v.mouse_finger(e.position, TouchPhase::Started, w, cx);
            }
        });
        let moved = cx.listener(|v: &mut Viewer, e: &MouseMoveEvent, w, cx| {
            if v.desktop.down.is_some() {
                let phase = if e.pressed_button == Some(MouseButton::Left) {
                    TouchPhase::Moved
                } else {
                    TouchPhase::Cancelled
                };
                v.mouse_finger(e.position, phase, w, cx);
            }
        });
        let finish = cx.listener(|v: &mut Viewer, e: &MouseUpEvent, w, cx| {
            if e.button == MouseButton::Left && v.desktop.down.is_some() {
                v.mouse_finger(e.position, TouchPhase::Ended, w, cx);
            }
        });
        root.track_focus(&self.desktop.focus)
            .bg(rgb(0x24262a))
            .on_key_down(cx.listener(|v, e: &KeyDownEvent, w, cx| {
                if v.desktop.prompt.is_some() {
                    return;
                }
                let key = e.keystroke.key.as_str();
                if key == "tab" && v.tools_available() {
                    cx.stop_propagation();
                    if e.keystroke.modifiers.shift {
                        w.focus_prev(cx)
                    } else {
                        w.focus_next(cx)
                    }
                    v.wake(cx);
                    cx.notify();
                } else if matches!(key, "f6" | "f7" | "f8") {
                    v.cancel_gesture();
                    v.cancel_button(cx);
                    v.desktop.down = None;
                    w.resize(presets(cx, key));
                    v.wake(cx);
                    cx.notify()
                }
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, _, window, _| {
                        window.on_mouse_event(move |e: &MouseDownEvent, phase, w, cx| {
                            if phase.capture() {
                                start(e, w, cx)
                            }
                        });
                        window.on_mouse_event(move |e: &MouseMoveEvent, phase, w, cx| {
                            if phase.capture() {
                                moved(e, w, cx)
                            }
                        });
                        window.on_mouse_event(move |e: &MouseUpEvent, phase, w, cx| {
                            if phase.capture() {
                                finish(e, w, cx)
                            }
                        });
                    },
                )
                .absolute()
                .size_full(),
            )
    }
    fn mouse_finger(
        &mut self,
        position: Point<Pixels>,
        phase: TouchPhase,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(start_position) = self.desktop.down else {
            return;
        };
        if matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled) {
            self.desktop.down = None
        }
        cx.stop_propagation();
        self.finger(
            &TouchDragEvent {
                phase,
                start_position,
                position,
            },
            w,
            cx,
        )
    }

    pub(super) fn desktop_overlay(&self, root: Div, cx: &Context<Self>) -> Div {
        if let Some(p) = self.desktop.prompt.as_ref().filter(|p| !p.inline) {
            return root.child(self.prompt_overlay(p, cx));
        }
        root.when_some(self.desktop.message.clone(), |root, message| {
            root.child(
                div()
                    .absolute()
                    .left_0()
                    .top_0()
                    .size_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgba(0x00000050))
                    .child(
                        surface()
                            .px(px(18.))
                            .py(px(14.))
                            .child(label(message, 14., WHITE)),
                    ),
            )
        })
    }
}
