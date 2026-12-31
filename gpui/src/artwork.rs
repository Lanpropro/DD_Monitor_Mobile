use gpui::{img, px, IntoElement, RenderImage, Styled, SvgRenderer};
use std::sync::Arc;

pub fn picture(data: &[u8]) -> Arc<RenderImage> {
    SvgRenderer::new(Arc::new(()))
        .render_single_frame(data, 1.)
        .expect("valid embedded artwork")
}

pub fn icon(name: &str, size: f32, color: u32) -> impl IntoElement {
    let path = match name {
        "search" => "M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0M15 15l6 6",
        "person" => "M8 7a4 4 0 1 0 8 0 4 4 0 1 0-8 0M4 21a8 7 0 0 1 16 0",
        "history"=>"M3 12a9 9 0 1 0 3-7L3 8m0-5v5h5m4-1v6l4 2",
        "bag"=>"M4 7h16l2 14H2zM9 9V5a3 3 0 1 1 6 0v4",
        "folder"=>"M2 6v14h20V6H11L9 4H2Zm0 4h20",
        "pulse"=>"M2 12h5l3-8 4 16 3-8h5",
        "right"=>"M9 5l7 7-7 7",
        "back"=>"M15 5l-7 7 7 7",
        "wall" => "M3 4h18v14H3z M8 22h8 M12 18v4 M9 4v14 M9 11h12",
        "heart" => "M12 21C9 18 2 14 2 8a5.5 5.5 0 0 1 10-3 5.5 5.5 0 0 1 10 3c0 6-7 10-10 13Z",
        "plugins" => "M3 4h6v6H3z M14 4h6v6h-6z M3 15h6v6H3z M14 18h7 M17.5 14.5v7",
        "settings" => "M10 2h4l.8 3 2 .9 2.8-1.2 2 3.6L19.4 11v2l2.2 2.7-2 3.6-2.8-1.2-2 .9-.8 3h-4l-.8-3-2-.9-2.8 1.2-2-3.6L4.6 13v-2L2.4 8.3l2-3.6 2.8 1.2 2-.9z M15.4 12a3.4 3.4 0 1 1-6.8 0 3.4 3.4 0 1 1 6.8 0",
        "layout" => "M3 3h18v18H3z M14 3v18 M14 12h7",
        "play" => "M6 3v18l14-9Z",
        "pause" => "M7 4h2v16H7z M15 4h2v16h-2z",
        "mute" => "M3 9h4l5-5v16l-5-5H3z M16 9l6 6m0-6-6 6",
        "sound" => "M2 9h4l5-5v16l-5-5H2z M15 8q4 4 0 8 M18 5q7 7 0 14",
        "expand" => "M3 9V3h6 M15 3h6v6 M21 15v6h-6 M9 21H3v-6",
        "shrink" => "M9 3v6H3 M21 9h-6V3 M15 21v-6h6 M3 15h6v6",
        "refresh" => "M20 10a8.5 8.5 0 1 0-1 7 M20 4v6h-6",
        "close" => "M5 5l14 14M19 5 5 19",
        "down" => "M5 9l7 7 7-7",
        "edit" => "M5 15L17 3l4 4-12 12-5 1zM14 6l4 4",
        "moon" => "M20.5 14.4A9 9 0 0 1 9.6 3.5a9 9 0 1 0 10.9 10.9Z",
        "sun" => "M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5",
        "filter" => "M3 6h7m4 0h7M3 12h2m4 0h12M3 18h11m4 0h3M14 6a2 2 0 1 0-4 0 2 2 0 0 0 4 0M9 12a2 2 0 1 0-4 0 2 2 0 0 0 4 0M18 18a2 2 0 1 0-4 0 2 2 0 0 0 4 0",
        "add" => "M4 12h16M12 4v16",
        "check" => "M4 12l5 5L20 6",
        _ => unreachable!(),
    };
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="60" viewBox="0 0 24 24"><path d="{path}" fill="none" stroke="#{color:06x}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"/></svg>"##
    );
    thread_local! {
        static ICONS: std::cell::RefCell<std::collections::HashMap<(String,u32),Arc<RenderImage>>> = Default::default();
    }
    let glyph = ICONS.with(|icons| {
        icons
            .borrow_mut()
            .entry((name.to_owned(), color))
            .or_insert_with(|| picture(svg.as_bytes()))
            .clone()
    });
    img(glyph).size(px(size))
}
