//! Offline test process. Receives only in-app actions over its private stdin.
use super::*;
use serde::Deserialize;
use serde_json::{json, Value};
use std::io::{BufRead, Write};

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    State,
    Capture,
    Page {
        name: String,
    },
    Tap {
        x: f32,
        y: f32,
    },
    Hold {
        x: f32,
        y: f32,
        to: Option<[f32; 2]>,
        touch: bool,
    },
    Text {
        value: String,
    },
    Back,
}

fn input(
    w: &mut Window,
    cx: &mut App,
    request: &Request,
    view: &Entity<Viewer>,
) -> Result<(), String> {
    let viewport = w.viewport_size();
    let point_at = |x: f32, y: f32| {
        if x < 0. || y < 0. || px(x) >= viewport.width || px(y) >= viewport.height {
            return Err("Outside viewport".to_owned());
        }
        Ok(point(px(x), px(y)))
    };
    if view.read(cx).desktop.prompt.is_some()
        && matches!(request, Request::Back | Request::Page { .. })
    {
        view.update(cx, |v, cx| v.prompt_key(&key("escape"), w, cx));
        if matches!(request, Request::Back) {
            return Ok(());
        }
    }
    match request {
        Request::State | Request::Capture => (),
        Request::Page { name } => {
            let page = match name.as_str() {
                "wall" => Page::Wall,
                "follows" => Page::Follows,
                "mine" => Page::Mine,
                _ => return Err("Unknown page".into()),
            };
            view.update(cx, |v, cx| v.activate(Action::Page(page), cx))
        }
        Request::Back => view.update(cx, |v, cx| v.activate(Action::Back, cx)),
        Request::Tap { x, y } | Request::Hold { x, y, .. } => {
            if let Request::Hold {
                to: Some([tx, ty]), ..
            } = request
            {
                point_at(*tx, *ty)?;
            }
            let position = point_at(*x, *y)?;
            if matches!(request, Request::Hold { touch: true, .. }) {
                touch_phase(w, cx, position, TouchPhase::Started);
                return Ok(());
            }
            w.dispatch_event(
                PlatformInput::MouseDown(MouseDownEvent {
                    button: MouseButton::Left,
                    position,
                    click_count: 1,
                    ..Default::default()
                }),
                cx,
            );
            if matches!(request, Request::Tap { .. }) {
                release(w, cx, position);
            }
        }
        Request::Text { value } => {
            if view.read(cx).desktop.prompt.is_none() {
                return Err("No active input".into());
            }
            view.update(cx, |v, cx| {
                v.replace_text_in_range(None, value, w, cx);
                v.prompt_key(&key("enter"), w, cx)
            });
        }
    }
    Ok(())
}

fn key(name: &str) -> KeyDownEvent {
    KeyDownEvent {
        keystroke: Keystroke {
            key: name.into(),
            ..Default::default()
        },
        is_held: false,
        prefer_character_input: false,
    }
}
fn touch_phase(w: &mut Window, cx: &mut App, position: Point<Pixels>, phase: TouchPhase) {
    w.dispatch_event(
        PlatformInput::Touch(TouchEvent {
            id: TouchId(1),
            phase,
            position,
            ..Default::default()
        }),
        cx,
    );
}
fn release(w: &mut Window, cx: &mut App, position: Point<Pixels>) {
    w.dispatch_event(
        PlatformInput::MouseUp(MouseUpEvent {
            button: MouseButton::Left,
            position,
            click_count: 1,
            ..Default::default()
        }),
        cx,
    );
}

fn report(
    w: &mut Window,
    cx: &mut App,
    view: &Entity<Viewer>,
    capture: bool,
) -> Result<Value, String> {
    w.draw(cx).clear(cx);
    if capture {
        let frame = w.render_to_image().map_err(|e| e.to_string())?;
        frame.save("frame.png").map_err(|e| e.to_string())?;
    }
    let v = view.read(cx);
    let f = &v.follows;
    let c = &f.data;
    Ok(json!({
        "offline":true, "page":format!("{:?}",v.wall.page),
        "viewport":[f32::from(w.viewport_size().width),f32::from(w.viewport_size().height)],"scale":w.scale_factor(),
        "dialog":f.panel.map(|p|format!("{p:?}")), "input":v.desktop.prompt.is_some(),
        "selected":v.wall.selected,"fullscreen":v.wall.fullscreen,
        "overlay":v.wall.overlay.map(|o|format!("{o:?}")),
        "slots":v.wall.slots.iter().take(v.wall.capacity()).map(|p|p.and_then(|p|p.live)).collect::<Vec<_>>(),
        "follows":{"groups":c.groups,"group":c.group,"status":c.status,"platform":c.platform,
        "sorts":(0..c.groups.len()).map(|i|c.folder_sort(i)).collect::<Vec<_>>(),
        "filters_open":f.filters_open,"sort_open":f.sort_open,"query":f.query,
        "columns":c.columns,"platform_icon":!c.hide_platform,
        "visible":f.visible.iter().map(|&i|&c.entries[i].room.name).collect::<Vec<_>>()}
    }))
}

pub fn run() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [preset] = args.as_slice() else {
        panic!("Expected one offline viewport")
    };
    let (width, height) = match preset.as_str() {
        "tablet" => (1280., 800.),
        "portrait" => (720., 1024.),
        "phone" => (412., 892.),
        _ => panic!("Invalid offline viewport"),
    };
    assert!(!video_bridge::is_live());
    let root = PathBuf::from("fixture");
    std::fs::create_dir(&root).expect("requires new private directory");
    video_bridge::seed(&root, false).expect("offline fixture");
    let (send, recv) = async_channel::bounded(1);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if send.send_blocking(line).is_err() {
                break;
            }
        }
    });
    let platform = WindowsPlatform::new(false).expect("Windows graphics");
    Application::with_platform(Rc::new(platform)).run(move |cx| {
        let window = cx.open_window(
            WindowOptions {
                show: false,
                focus: false,
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(width), px(height)),
                    cx,
                ))),
                ..Default::default()
            },
            move |_, cx| cx.new(|cx| Viewer::new(Some(root), cx)),
        );
        cx.spawn(async move |cx| {
            let handle = window.await.expect("offscreen window");
            let view = handle.entity(cx).unwrap();
            let window: AnyWindowHandle = handle.into();
            // Windows defers the initial placement of a hidden window until it is shown.
            window
                .update(cx, |_, w, _| w.resize(size(px(width), px(height))))
                .unwrap();
            for _ in 0..100 {
                cx.background_executor()
                    .timer(Duration::from_millis(10))
                    .await;
                if window
                    .update(cx, |_, w, _| {
                        w.viewport_size().width > px(0.) && w.viewport_size().height > px(0.)
                    })
                    .unwrap()
                {
                    break;
                }
            }
            while let Ok(line) = recv.recv().await {
                let result = async {
                    let request: Request =
                        serde_json::from_str(&line).map_err(|e| e.to_string())?;
                    window
                        .update(cx, |_, w, cx| {
                            if w.viewport_size().width <= px(0.)
                                || w.viewport_size().height <= px(0.)
                            {
                                return Err("Offscreen surface did not initialize".into());
                            }
                            w.draw(cx).clear(cx);
                            input(w, cx, &request, &view)
                        })
                        .map_err(|e| e.to_string())??;
                    if let Request::Hold { x, y, to, touch } = &request {
                        cx.background_executor()
                            .timer(
                                GestureTuning::default().long_press_duration
                                    + Duration::from_millis(100),
                            )
                            .await;
                        window
                            .update(cx, |_, w, cx| {
                                w.draw(cx).clear(cx);
                                let [tx, ty] = to.unwrap_or([*x, *y]);
                                let position = point(px(tx), px(ty));
                                if *touch {
                                    if to.is_some() {
                                        touch_phase(w, cx, position, TouchPhase::Moved);
                                    }
                                    touch_phase(w, cx, position, TouchPhase::Ended);
                                    return;
                                }
                                if to.is_some() {
                                    w.dispatch_event(
                                        PlatformInput::MouseMove(MouseMoveEvent {
                                            position,
                                            pressed_button: Some(MouseButton::Left),
                                            modifiers: Modifiers::default(),
                                        }),
                                        cx,
                                    );
                                }
                                release(w, cx, position);
                            })
                            .map_err(|e| e.to_string())?;
                    }
                    // Deliver queued local prompt replies before reading the new scene.
                    cx.background_executor()
                        .timer(Duration::from_millis(50))
                        .await;
                    window
                        .update(cx, |_, w, cx| {
                            report(w, cx, &view, matches!(request, Request::Capture))
                        })
                        .map_err(|e| e.to_string())?
                }
                .await;
                let value = result.unwrap_or_else(|e: String| json!({"error":e}));
                let mut out = std::io::stdout().lock();
                if writeln!(out, "{value}").and_then(|_| out.flush()).is_err() {
                    break;
                }
            }
            cx.update(|cx| cx.quit());
        })
        .detach();
    });
}
