use serde::{Deserialize, Serialize};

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Snap {
    Nine,
    Sixteen,
    Aspect,
}

impl Snap {
    pub const ALL: [Self; 3] = [Self::Nine, Self::Sixteen, Self::Aspect];

    pub fn name(self) -> &'static str {
        match self {
            Self::Nine => "自定义九格",
            Self::Sixteen => "自定义十六格",
            Self::Aspect => "等比十六格",
        }
    }

    pub fn size(self) -> usize {
        if self == Self::Nine {
            3
        } else {
            4
        }
    }

    // As on the desktop, centre the grid when no separate chat track can stretch.
    // The renderer insets both sides of each video by 3 logical pixels.
    pub fn board(self, width: f32, height: f32) -> Rect {
        let gaps = 6. * self.size() as f32;
        if self != Self::Aspect || width <= gaps || height <= gaps {
            return Rect {
                x: 0.,
                y: 0.,
                w: 1.,
                h: 1.,
            };
        }
        let w = ((height - gaps) * 16. / 9. + gaps).min(width) / width;
        let h = ((width - gaps) * 9. / 16. + gaps).min(height) / height;
        Rect {
            x: (1. - w) / 2.,
            y: (1. - h) / 2.,
            w,
            h,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
struct Span {
    x: usize,
    y: usize,
    end_x: usize,
    end_y: usize,
}

impl Span {
    fn cell(x: usize, y: usize) -> Self {
        Self {
            x,
            y,
            end_x: x + 1,
            end_y: y + 1,
        }
    }

    fn union(self, b: Self) -> Self {
        Self {
            x: self.x.min(b.x),
            y: self.y.min(b.y),
            end_x: self.end_x.max(b.end_x),
            end_y: self.end_y.max(b.end_y),
        }
    }

    fn intersects(self, b: Self) -> bool {
        self.x < b.end_x && self.end_x > b.x && self.y < b.end_y && self.end_y > b.y
    }
}

// Boundaries are stored in grid units. Spans use exclusive end indices.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Grid {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) snap: Option<Snap>,
    x: Vec<f32>,
    y: Vec<f32>,
    tiles: Vec<Span>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Divider {
    pub vertical: bool,
    pub(crate) index: usize,
    origin: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct Edge {
    pub divider: Divider,
    pub position: f32,
    pub start: f32,
    pub end: f32,
}

impl Edge {
    pub fn distance(self, x: f32, y: f32, w: f32, h: f32) -> Option<f32> {
        let (across, along) = if self.divider.vertical {
            ((x - self.position * w).abs(), y / h)
        } else {
            ((y - self.position * h).abs(), x / w)
        };
        (across <= 12. && (self.start..=self.end).contains(&along)).then_some(across)
    }
}

fn axis(count: usize) -> Vec<f32> {
    (0..=count).map(|i| i as f32).collect()
}

impl Grid {
    pub fn square(size: usize) -> Self {
        Self {
            snap: None,
            x: axis(size),
            y: axis(size),
            tiles: (0..size * size)
                .map(|i| Span::cell(i % size, i / size))
                .collect(),
        }
    }

    pub(crate) fn portrait_stack(rows: usize, top: f32) -> Self {
        let mut y = axis(rows);
        for (i, boundary) in y.iter_mut().enumerate().take(rows).skip(1) {
            *boundary = (top + (1. - top) * (i - 1) as f32 / (rows - 1) as f32) * rows as f32;
        }
        let mut tiles = vec![Span::cell(0, 0).union(Span::cell(1, 0))];
        tiles.extend((2..2 * rows).map(|i| Span::cell(i % 2, i / 2)));
        Self {
            snap: None,
            x: axis(2),
            y,
            tiles,
        }
    }

    pub fn preset(id: usize) -> Self {
        let rows = PRESETS[id].1;
        let mut tiles: Vec<Option<Span>> = Vec::new();
        for (y, row) in rows.iter().enumerate() {
            for (x, digit) in row.bytes().enumerate() {
                let i = (digit - b'1') as usize;
                let cell = Span::cell(x, y);
                if i >= tiles.len() {
                    tiles.resize(i + 1, None)
                }
                tiles[i] = Some(tiles[i].map_or(cell, |tile| tile.union(cell)));
            }
        }
        Self {
            snap: None,
            x: axis(rows[0].len()),
            y: axis(rows.len()),
            tiles: tiles.into_iter().map(Option::unwrap).collect(),
        }
    }

    pub fn valid(&self) -> bool {
        for axis in [&self.x, &self.y] {
            if !(2..=5).contains(&axis.len())
                || axis[0] != 0.
                || axis.last() != Some(&((axis.len() - 1) as f32))
                || !axis.windows(2).all(|p| p[1] - p[0] >= 0.49999)
            {
                return false;
            }
        }
        if let Some(kind) = self.snap {
            if self.x != axis(kind.size()) || self.y != self.x {
                return false;
            }
        }
        let mut area = 0;
        for (i, r) in self.tiles.iter().enumerate() {
            if r.x >= r.end_x
                || r.y >= r.end_y
                || r.end_x >= self.x.len()
                || r.end_y >= self.y.len()
                || self.snap == Some(Snap::Aspect) && r.end_x - r.x != r.end_y - r.y
                || self.tiles[..i].iter().any(|s| s.intersects(*r))
            {
                return false;
            }
            area += (r.end_x - r.x) * (r.end_y - r.y);
        }
        area == (self.x.len() - 1) * (self.y.len() - 1)
    }

    pub fn same_shape(&self, other: &Self) -> bool {
        self.snap == other.snap
            && self.tiles == other.tiles
            && self.dimensions() == other.dimensions()
    }

    pub fn dimensions(&self) -> (usize, usize) {
        (self.x.len() - 1, self.y.len() - 1)
    }

    pub fn cells(&self) -> Vec<Rect> {
        let (cols, rows) = self.dimensions();
        self.tiles
            .iter()
            .map(|r| Rect {
                x: self.x[r.x] / cols as f32,
                y: self.y[r.y] / rows as f32,
                w: (self.x[r.end_x] - self.x[r.x]) / cols as f32,
                h: (self.y[r.end_y] - self.y[r.y]) / rows as f32,
            })
            .collect()
    }

    pub fn cells_in(&self, width: f32, height: f32) -> Vec<Rect> {
        let mut cells = self.cells();
        if self.snap == Some(Snap::Aspect) && width > 24. && height > 24. {
            let board = Snap::Aspect.board(width, height);
            for r in &mut cells {
                r.w *= board.w;
                // A spanning video consumes its inner gutters. Centre the extra space.
                let h = ((r.w * width - 6.) * 9. / 16. + 6.) / height;
                r.x = board.x + r.x * board.w;
                r.y = board.y + r.y * board.h + (r.h * board.h - h) / 2.;
                r.h = h;
            }
        }
        cells
    }

    pub fn footprint(&self, slot: usize) -> Option<[usize; 4]> {
        let r = self.tiles.get(slot)?;
        Some([r.x, r.y, r.end_x - r.x, r.end_y - r.y])
    }

    // Like desktop snap_grid.place, only vacant cells may be covered. A mobile
    // wall has dense slot indices, so return the tail swaps to the player owner.
    pub fn place_snap(
        &mut self,
        slot: usize,
        [x, y, w, h]: [usize; 4],
        occupied: [bool; 16],
    ) -> Option<Vec<(usize, usize)>> {
        let kind = self.snap?;
        let size = kind.size();
        let target = Span {
            x,
            y,
            end_x: x.checked_add(w)?,
            end_y: y.checked_add(h)?,
        };
        if w == 0
            || h == 0
            || target.end_x > size
            || target.end_y > size
            || kind == Snap::Aspect && w != h
            || slot >= self.tiles.len()
            || occupied[self.tiles.len()..].contains(&true)
        {
            return None;
        }
        let mut cells = Vec::with_capacity(size * size);
        for (i, &span) in self.tiles.iter().enumerate() {
            if i == slot {
                cells.push(Some(target));
            } else if !target.intersects(span) {
                cells.push(Some(span));
            } else if occupied[i] {
                return None;
            } else {
                cells.push(None);
            }
        }
        // Previously covered units reappear as independent empty positions.
        for i in 0..size * size {
            let cell = Span::cell(i % size, i / size);
            if !cells.iter().flatten().any(|r| r.intersects(cell)) {
                if let Some(hole) = cells.iter_mut().find(|r| r.is_none()) {
                    *hole = Some(cell);
                } else {
                    cells.push(Some(cell));
                }
            }
        }
        let count = cells.iter().flatten().count();
        let mut swaps = Vec::new();
        for tail in count..cells.len() {
            if let Some(span) = cells[tail] {
                let hole = cells[..count].iter().position(Option::is_none)?;
                cells[hole] = Some(span);
                if occupied[tail] {
                    swaps.push((tail, hole));
                }
            }
        }
        self.tiles = cells.into_iter().take(count).flatten().collect();
        debug_assert!(self.valid());
        Some(swaps)
    }

    pub fn reset(&mut self) {
        let (cols, rows) = self.dimensions();
        self.x = axis(cols);
        self.y = axis(rows);
    }

    // Internal left/top edges always have a neighbour in a complete tiling.
    pub fn edges(&self) -> Vec<Edge> {
        let mut edges = Vec::new();
        if self.snap.is_some() {
            return edges;
        }
        for r in &self.tiles {
            for (vertical, axis, along, index, start, end) in [
                (true, &self.x, &self.y, r.x, r.y, r.end_y),
                (false, &self.y, &self.x, r.y, r.x, r.end_x),
            ] {
                if index > 0 {
                    edges.push(Edge {
                        divider: Divider {
                            vertical,
                            index,
                            origin: axis[index],
                        },
                        position: axis[index] / (axis.len() - 1) as f32,
                        start: along[start] / (along.len() - 1) as f32,
                        end: along[end] / (along.len() - 1) as f32,
                    });
                }
            }
        }
        edges
    }

    pub fn move_divider(&mut self, d: Divider, xy: Option<(f32, f32)>) {
        let axis = if d.vertical { &mut self.x } else { &mut self.y };
        if d.index + 1 >= axis.len() {
            return;
        }
        let value = xy.map_or(d.origin, |(x, y)| {
            (if d.vertical { x } else { y }) * (axis.len() - 1) as f32
        });
        if value.is_finite() {
            let min = axis[d.index - 1] + 0.5;
            let max = axis[d.index + 1] - 0.5;
            if min <= max {
                axis[d.index] = value.clamp(min, max);
            }
        }
    }
}

#[cfg(test)]
impl Grid {
    pub fn region(&self, first: usize, second: usize) -> Option<Vec<usize>> {
        let area = self.tiles.get(first)?.union(*self.tiles.get(second)?);
        let mut indices = Vec::new();
        for (i, tile) in self.tiles.iter().enumerate() {
            if area.intersects(*tile) {
                if area.union(*tile) != area {
                    return None;
                }
                indices.push(i);
            }
        }
        Some(indices)
    }

    pub fn merge(&mut self, first: usize, second: usize) -> bool {
        if first == second || self.region(first, second).is_none() {
            return false;
        }
        let area = self.tiles[first].union(self.tiles[second]);
        self.tiles.retain(|tile| !area.intersects(*tile));
        self.tiles.push(area);
        self.tiles.sort_by_key(|r| (r.y, r.x));
        true
    }

    pub fn splittable(&self, index: usize) -> bool {
        self.tiles
            .get(index)
            .is_some_and(|r| r.end_x > r.x + 1 || r.end_y > r.y + 1)
    }

    pub fn split(&mut self, index: usize) -> bool {
        if !self.splittable(index) {
            return false;
        }
        let tile = self.tiles.remove(index);
        for y in tile.y..tile.end_y {
            for x in tile.x..tile.end_x {
                self.tiles.push(Span::cell(x, y));
            }
        }
        self.tiles.sort_by_key(|r| (r.y, r.x));
        true
    }
}

pub fn cells(preset: usize) -> Vec<Rect> {
    Grid::preset(preset).cells()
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

    #[test]
    fn rectangular_edits_reject_partial_intersections() {
        for n in 2..=4 {
            let mut g = Grid::square(n);
            assert!(g.merge(0, n));
            assert!(g.valid());
            if n > 2 {
                // A second merged tile cuts through the selection's edge.
                assert!(g.merge(1, 2));
                let before = g.clone();
                assert!(!g.merge(0, n - 1));
                assert_eq!(g, before);
                assert!(g.split(1));
            }
            assert!(g.split(0));
            assert_eq!(g, Grid::square(n));
        }
    }

    #[test]
    fn malformed_grids_are_not_loadable() {
        let mut g = Grid::square(4);
        g.tiles[0].end_y = 2;
        assert!(!g.valid());
        g.tiles.pop();
        g.tiles[0].end_y = 1;
        assert!(!g.valid());
        g.tiles[0].end_x = usize::MAX;
        assert!(!g.valid());
        let mut g = Grid::square(4);
        g.x[1] = f32::NAN;
        assert!(!g.valid());
        g.x.clear();
        assert!(!g.valid());
    }
}
