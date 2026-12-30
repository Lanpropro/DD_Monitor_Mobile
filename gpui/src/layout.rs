// Each digit identifies one slot. Repeated digits span a single rectangular tile.
pub const PRESETS: &[(&str, &[&str])] = &[
    ("单画面", &["1"]),
    ("上下两分", &["1", "2"]),
    ("左右两分", &["12"]),
    ("四分", &["12", "34"]),
    ("六分", &["123", "456"]),
    ("九分", &["123", "456", "789"]),
    ("主画面 + 2 小", &["112", "113"]),
    ("2 小 + 主画面（镜像）", &["13", "23"]),
    ("主画面 + 3 小", &["112", "113", "114"]),
    ("上主画面 + 下 2 小", &["11", "23"]),
    ("主画面 + 5 小环绕", &["112", "113", "456"]),
];

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub fn cells(preset: usize) -> Vec<Rect> {
    let rows = PRESETS[preset].1;
    let columns = rows[0].len();
    let mut bounds = Vec::new();
    for (y, row) in rows.iter().enumerate() {
        for (x, digit) in row.bytes().enumerate() {
            let slot = (digit - b'1') as usize;
            if slot >= bounds.len() {
                bounds.resize(slot + 1, (columns, rows.len(), 0, 0));
            }
            let (left, top, right, bottom) = &mut bounds[slot];
            *left = (*left).min(x);
            *top = (*top).min(y);
            *right = (*right).max(x + 1);
            *bottom = (*bottom).max(y + 1);
        }
    }
    bounds
        .into_iter()
        .map(|(left, top, right, bottom)| Rect {
            x: left as f32 / columns as f32,
            y: top as f32 / rows.len() as f32,
            w: (right - left) as f32 / columns as f32,
            h: (bottom - top) as f32 / rows.len() as f32,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_tablet_presets_cover_the_wall_without_overlap() {
        let counts = [1, 2, 2, 4, 6, 9, 3, 3, 4, 3, 6];
        assert_eq!(PRESETS.len(), counts.len());
        for (preset, count) in counts.into_iter().enumerate() {
            let tiles = cells(preset);
            assert_eq!(tiles.len(), count, "preset {preset}");
            let mut area = 0.0;
            for (i, a) in tiles.iter().enumerate() {
                assert!(a.w > 0.0 && a.h > 0.0 && a.x >= 0.0 && a.y >= 0.0);
                assert!(a.x + a.w <= 1.0 && a.y + a.h <= 1.0);
                area += a.w * a.h;
                for b in &tiles[..i] {
                    assert!(
                        a.x + a.w <= b.x
                            || b.x + b.w <= a.x
                            || a.y + a.h <= b.y
                            || b.y + b.h <= a.y,
                        "preset {preset} overlaps at {a:?} and {b:?}"
                    );
                }
            }
            assert!((area - 1.0_f32).abs() < 1e-6, "preset {preset}");
        }
    }

    #[test]
    fn presets_match_qt_wall_slot_order_and_proportions() {
        let tile = |preset: usize, slot: usize| {
            let r = cells(preset)[slot - 1];
            (r.x, r.y, r.w, r.h)
        };
        let third = 1.0 / 3.0;
        let wide = 2.0 / 3.0;
        assert_eq!(tile(1, 2), (0.0, 0.5, 1.0, 0.5));
        assert_eq!(tile(2, 2), (0.5, 0.0, 0.5, 1.0));
        assert_eq!(tile(6, 1), (0.0, 0.0, wide, 1.0));
        assert_eq!(tile(7, 2), (0.0, 0.5, 0.5, 0.5));
        assert_eq!(tile(7, 3), (0.5, 0.0, 0.5, 1.0));
        assert_eq!(tile(8, 4), (wide, wide, third, third));
        assert_eq!(tile(9, 1), (0.0, 0.0, 1.0, 0.5));
        assert_eq!(tile(10, 1), (0.0, 0.0, wide, wide));
        assert_eq!(tile(10, 3), (wide, third, third, third));
        assert_eq!(tile(10, 4), (0.0, wide, third, third));
        assert_eq!(tile(10, 6), (wide, wide, third, third));
    }
}
