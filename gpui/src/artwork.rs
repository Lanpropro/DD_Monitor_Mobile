use gpui::{img, px, IntoElement, RenderImage, Styled, SvgRenderer};
use std::sync::Arc;

pub fn picture(data: &[u8]) -> Arc<RenderImage> {
    SvgRenderer::new(Arc::new(()))
        .render_single_frame(data, 1.)
        .expect("valid embedded artwork")
}

// Snapshot of Qt's PATHS / ICONS constants, refreshed by tools/sync_desktop_icons.py.
fn desktop_paths() -> &'static std::collections::HashMap<&'static str, String> {
    static PATHS: std::sync::LazyLock<std::collections::HashMap<&str, String>> =
        std::sync::LazyLock::new(|| {
            serde_json::from_str(include_str!("../assets/desktop/navigation.json"))
                .expect("desktop navigation icons")
        });
    &PATHS
}

fn svg(name: &str, color: u32) -> String {
    let tint = format!("#{color:06x}");
    let file = match name {
        "refresh" => include_str!("../assets/desktop/tabler-reload.svg"),
        "history" => include_str!("../assets/desktop/history.svg"),
        "settings" => include_str!("../assets/desktop/settings.svg"),
        "sound" => include_str!("../assets/desktop/volume-2.svg"),
        "mute" => include_str!("../assets/desktop/volume-x.svg"),
        "expand" => include_str!("../assets/desktop/maximize.svg"),
        "shrink" => include_str!("../assets/desktop/minimize.svg"),
        "comments" => include_str!("../assets/desktop/lucide-message-square-text.svg"),
        "comments-off" => include_str!("../assets/desktop/message-square-off.svg"),
        _ => "",
    };
    if !file.is_empty() {
        return file
            .replace(" width=\"24\"", "")
            .replace(" height=\"24\"", "")
            .replacen("<svg", "<svg width=\"60\" height=\"60\"", 1)
            .replace("currentColor", &tint);
    }

    let key = match name {
        "heart" | "heart-on" => "follow",
        "person" => "streamer_defaults",
        "plugins" => "functions",
        "filter" => "settings",
        "folder" => "open_folder",
        "sun" => "appearance",
        "add" => "plus",
        "swap" => "replace",
        _ => name,
    };
    let body = match key {
        // Qt PauseButton's rounded bars and centred triangle, in a 24-unit viewBox.
        "play" => r#"<path d="M8.667 6 18.667 12 8.667 18Z"/>"#,
        "pause" => {
            r#"<rect x="6.8" y="6" width="3.6" height="12" rx="1.3"/><rect x="13.6" y="6" width="3.6" height="12" rx="1.3"/>"#
        }
        // Qt info_rail and the two composer buttons use QPainter coordinates.
        "audience" => {
            r#"<g transform="translate(12 12) scale(1.714286)" stroke-width="1.3"><circle cy="-3" r="2.6"/><path d="M-5 5a5 4 0 0 1 10 0"/></g>"#
        }
        "emoji" => {
            r#"<g transform="translate(12 12) scale(.875)" stroke-width="2"><circle r="8"/><path d="M-3.6 1.8Q0 6 3.6 1.8"/><path d="M-3 -2.3h.01M3 -2.3h.01" stroke-width="1.8"/></g>"#
        }
        "gift" => {
            r#"<g transform="translate(12 12) scale(.875)" stroke-width="1.6" stroke-linecap="square" stroke-linejoin="bevel"><rect x="-7" y="-2" width="14" height="9"/><rect x="-8" y="-5" width="16" height="4"/><path d="M0 -5V7"/><ellipse cx="-2.5" cy="-7" rx="2.5" ry="2"/><ellipse cx="2.5" cy="-7" rx="2.5" ry="2"/></g>"#
        }
        "monitor" => {
            r#"<rect x="3" y="5" width="18" height="14" rx="2"/><path d="M5 12h4l2-4 3 8 2-4h3"/>"#
        }
        // Qt sidebar_navigation._wall_settings_path at rest.
        "mixer" => {
            r#"<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M6 10h12M6 15h12M9 8v4M15 13v4"/>"#
        }
        "headphones" => {
            r#"<path d="M3 16v-4a9 9 0 0 1 18 0v4"/><rect x="3" y="12" width="5" height="9" rx="2"/><rect x="16" y="12" width="5" height="9" rx="2"/>"#
        }
        "layers" => r#"<path d="M2 8l10-5 10 5-10 5zM2 12l10 5 10-5M2 16l10 5 10-5"/>"#,
        "lock" => {
            r#"<rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0v3M12 15v2"/>"#
        }
        "unlock" => {
            r#"<rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V7a4 4 0 0 1 8 0M12 15v2"/>"#
        }
        "trash" => r#"<path d="M3 6h18M9 6V3h6v3M6 6l1 15h10l1-15M10 10v7m4-7v7"/>"#,
        "resize" => r#"<path d="M4 20 20 4M12 20l8-8M19 21l2-2"/>"#,
        "minus" => r#"<path d="M5 12h14"/>"#,
        "list" => r#"<path d="M8 5h13M8 12h13M8 19h13M3 5h1M3 12h1M3 19h1"/>"#,
        "cards" => r#"<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M6 16h7"/>"#,

        "arrow-up" => r#"<path d="M12 20V4m-7 7 7-7 7 7"/>"#,
        "arrow-down" => r#"<path d="M12 4v16m-7-7 7 7 7-7"/>"#,
        "bag" => r#"<path d="M4 7h16l2 14H2zM9 9V5a3 3 0 1 1 6 0v4"/>"#,
        // The tile speaker uses the VolumeButton outline. Its L/R indicators are drawn at runtime.
        "speaker" => r#"<path d="M1 10h3.5L9 6v12l-4.5-4H1Z"/>"#,
        "right" | "chevron" => r#"<path d="M9 5l7 7-7 7"/>"#,
        "back" => r#"<path d="M15 5l-7 7 7 7"/>"#,
        "down" => r#"<path d="M5 9l7 7 7-7"/>"#,
        "moon" => r#"<path d="M20.5 14.4A9 9 0 0 1 9.6 3.5a9 9 0 1 0 10.9 10.9Z"/>"#,
        "check" => r#"<path d="M4 12l5 5L20 6"/>"#,
        _ => desktop_paths()[key].as_str(),
    };
    let fill = if matches!(name, "play" | "pause" | "heart-on" | "more") {
        tint.as_str()
    } else {
        "none"
    };
    let stroke = if matches!(name, "play" | "pause") {
        "none"
    } else {
        tint.as_str()
    };
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="60" viewBox="0 0 24 24" stroke="{stroke}" fill="{fill}" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">{body}</svg>"#
    )
}

pub fn icon(name: &str, size: f32, color: u32) -> impl IntoElement {
    thread_local! {
        static ICONS: std::cell::RefCell<std::collections::HashMap<(String,u32),Arc<RenderImage>>> = Default::default();
    }
    let glyph = ICONS.with(|icons| {
        icons
            .borrow_mut()
            .entry((name.to_owned(), color))
            .or_insert_with(|| picture(svg(name, color).as_bytes()))
            .clone()
    });
    img(glyph).size(px(size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_tools_are_tinted_and_renderable() {
        for name in desktop_paths().keys().copied().chain([
            "refresh",
            "sound",
            "mute",
            "expand",
            "shrink",
            "play",
            "pause",
            "audience",
            "emoji",
            "gift",
            "comments",
            "comments-off",
            "filter",
            "settings",
            "wall",
            "heart-on",
            "person",
            "history",
            "cards",
            "list",
            "mixer",
            "headphones",
            "minus",
            "trash",
            "monitor",
            "unlock",
            "lock",
            "layers",
            "speaker",
            "resize",
            "arrow-up",
            "arrow-down",
            "chevron",
            "add",
            "plugins",
            "bag",
            "moon",
            "sun",
            "back",
            "check",
            "down",
            "folder",
        ]) {
            let data = svg(name, 0x00a1d6);
            assert!(
                data.contains("#00a1d6") && !data.contains("currentColor"),
                "{name}"
            );
            let pixels = picture(data.as_bytes());
            let bytes = pixels.as_bytes(0).unwrap();
            let side = (60. * gpui::SMOOTH_SVG_SCALE_FACTOR) as i32;
            assert_eq!(
                pixels.size(0),
                gpui::size(gpui::DevicePixels(side), gpui::DevicePixels(side)),
                "{name}"
            );
            assert!(bytes.chunks_exact(4).any(|pixel| pixel[3] > 0), "{name}");
        }
        assert!(svg("heart", 0).contains(&desktop_paths()["follow"]));
        assert!(svg("swap", 0).contains(&desktop_paths()["replace"]));
        assert_ne!(svg("comments", 0), svg("comments-off", 0));
        assert_ne!(svg("heart", 0), svg("heart-on", 0));
    }
}
