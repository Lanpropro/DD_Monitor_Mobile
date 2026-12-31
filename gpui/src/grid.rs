pub use crate::layout::Divider;
use crate::layout::{Edge, Grid, Rect, PRESETS};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GridAction {
    Open,
    New(usize),
    Select(usize),
    Merge,
    Split,
    Reset,
    Lock,
    Copy,
    Rename,
    NextLine,
    Nudge(i8),
    Direction(Option<bool>),
    Pair(usize),
    Save,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Layout {
    name: String,
    grid: Grid,
    locked: bool,
    portrait: Option<bool>,
    pair: Option<usize>,
}

impl Layout {
    fn new(name: String, grid: Grid) -> Self {
        Self {
            name,
            grid,
            locked: false,
            portrait: None,
            pair: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Draft {
    id: Option<usize>,
    line: usize,
    layout: Layout,
    pub first: Option<usize>,
    pub second: Option<usize>,
}

impl Draft {
    fn new(id: Option<usize>, layout: Layout) -> Self {
        Self {
            id,
            layout,
            line: 0,
            first: None,
            second: None,
        }
    }

    pub fn preset(&self) -> bool {
        self.id.is_some_and(|id| id < PRESETS.len())
    }

    pub fn grid(&self) -> &Grid {
        &self.layout.grid
    }

    pub fn selection(&self) -> Option<Vec<usize>> {
        let Some(i) = self.first else {
            return Some(Vec::new());
        };
        self.grid().region(i, self.second.unwrap_or(i))
    }

    pub fn locked(&self) -> bool {
        self.layout.locked
    }

    pub fn portrait(&self) -> Option<bool> {
        self.layout.portrait
    }

    pub fn pair(&self) -> Option<usize> {
        self.layout.pair
    }

    pub fn can_pair(&self, id: usize) -> bool {
        self.id != Some(id)
    }

    pub(crate) fn line(&self) -> Option<Edge> {
        let mut lines = self.grid().edges();
        lines.sort_by_key(|e| (e.divider.vertical, e.divider.index));
        lines.dedup_by_key(|e| (e.divider.vertical, e.divider.index));
        if lines.is_empty() {
            None
        } else {
            Some(lines[self.line % lines.len()])
        }
    }

    pub fn can_split(&self) -> bool {
        self.second.is_none() && self.first.is_some_and(|i| self.grid().splittable(i))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layouts {
    entries: Vec<Layout>,
    #[serde(skip)]
    pub(crate) draft: Option<Draft>,
}

impl Default for Layouts {
    fn default() -> Self {
        let entries = PRESETS
            .iter()
            .enumerate()
            .map(|(i, (name, _))| Layout::new(name.to_string(), Grid::preset(i)))
            .collect();
        Self {
            entries,
            draft: None,
        }
    }
}

impl Layouts {
    pub fn valid(&self) -> bool {
        if self.len() < PRESETS.len() {
            return false;
        }
        self.entries.iter().enumerate().all(|(i, e)| {
            if !e.grid.valid()
                || (i >= PRESETS.len() && !valid_name(&e.name))
                || e.pair.is_some_and(|id| {
                    id == i
                        || self
                            .entries
                            .get(id)
                            .is_none_or(|other| other.pair != Some(i))
                })
            {
                return false;
            }
            if i < PRESETS.len() {
                e.grid.same_shape(&Grid::preset(i))
                    && e.name == PRESETS[i].0
                    && e.portrait.is_none()
            } else {
                true
            }
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn name(&self, id: usize) -> &str {
        &self.entries[id].name
    }

    pub fn cells(&self, id: usize) -> Vec<Rect> {
        self.entries[id].grid.cells()
    }

    pub fn locked(&self, id: usize) -> bool {
        self.entries[id].locked
    }

    pub fn toggle_lock(&mut self, id: usize) {
        self.entries[id].locked = !self.entries[id].locked;
    }

    pub fn pair(&self, id: usize) -> Option<usize> {
        self.entries[id].pair
    }

    pub fn compatible(&self, id: usize, portrait: bool) -> bool {
        self.entries[id].portrait.is_none_or(|p| p == portrait)
    }

    pub(crate) fn edges(&self, id: usize) -> Vec<Edge> {
        self.entries[id].grid.edges()
    }

    pub fn hit_divider(
        &self,
        id: usize,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
    ) -> Option<Divider> {
        if !(0.0..=width).contains(&x) || !(0.0..=height).contains(&y) {
            return None;
        }
        self.edges(id)
            .into_iter()
            .filter_map(|edge| Some((edge.distance(x, y, width, height)?, edge.divider)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, divider)| divider)
    }

    pub fn divider(&self, id: usize, x: f32, y: f32, width: f32, height: f32) -> Option<Divider> {
        if self.locked(id) {
            None
        } else {
            self.hit_divider(id, x, y, width, height)
        }
    }

    pub fn move_divider(&mut self, id: usize, divider: Divider, x: f32, y: f32) {
        if !self.locked(id) {
            self.entries[id].grid.move_divider(divider, Some((x, y)));
        }
    }

    pub fn cancel_divider(&mut self, id: usize, divider: Divider) {
        self.entries[id].grid.move_divider(divider, None);
    }

    pub fn draft_name(&self) -> &str {
        self.draft.as_ref().map_or("", |d| &d.layout.name)
    }

    pub fn rename(&mut self, name: &str) {
        let name = name.trim();
        if let Some(d) = &mut self.draft {
            if !d.preset() && valid_name(name) {
                d.layout.name = name.to_string();
            }
        }
    }

    fn unpair(&mut self, id: usize) {
        if let Some(old) = self.entries[id].pair.take() {
            self.entries[old].pair = None;
        }
    }

    // Do not reduce the active wall in place. A new geometry is a new catalogue
    // item. Applying it afterwards uses the normal room-loss confirmation.
    pub(crate) fn save_as_new(&self) -> bool {
        self.draft.as_ref().is_some_and(|d| d.id.is_none())
    }

    fn save(&mut self) -> Option<usize> {
        let draft = self.draft.as_ref()?;
        if !draft.grid().valid() || (!draft.preset() && !valid_name(&draft.layout.name)) {
            return None;
        }
        let draft = self.draft.take()?;
        let entry = draft.layout;
        let id = if let Some(id) = draft.id {
            self.unpair(id);
            id
        } else {
            self.len()
        };
        if let Some(other) = entry.pair {
            self.unpair(other);
            self.entries[other].pair = Some(id);
        }
        if id == self.len() {
            self.entries.push(entry);
        } else {
            self.entries[id] = entry;
        }
        Some(id)
    }

    pub fn edit(&mut self, current: usize, action: GridAction) -> Option<usize> {
        use GridAction::*;
        let count = self.len();
        let next_name = || format!("自定义 {}", count - PRESETS.len() + 1);
        match action {
            Open => {
                self.draft = Some(Draft::new(
                    Some(current),
                    self.entries.get(current)?.clone(),
                ))
            }
            New(n @ 2..=4) => {
                self.draft = Some(Draft::new(None, Layout::new(next_name(), Grid::square(n))));
            }
            Save => return self.save(),
            _ => {
                let d = self.draft.as_mut()?;
                match action {
                    Lock => d.layout.locked = !d.layout.locked,
                    Copy => {
                        d.id = None;
                        d.layout.pair = None;
                        d.layout.name = next_name();
                    }
                    Pair(id) if id < count && d.can_pair(id) => {
                        d.layout.pair = (d.pair() != Some(id)).then_some(id);
                    }
                    Direction(portrait) if !d.preset() => d.layout.portrait = portrait,
                    Reset if !d.locked() => d.layout.grid.reset(),
                    NextLine => d.line += 1,
                    Nudge(step) if !d.locked() => {
                        let edge = d.line()?;
                        let position = edge.position + f32::from(step) * 0.05;
                        d.layout
                            .grid
                            .move_divider(edge.divider, Some((position, position)));
                    }
                    _ if d.locked() || d.preset() => return None,
                    Select(i) if i < d.grid().cells().len() => {
                        if d.first == Some(i) || d.second == Some(i) {
                            d.first = None;
                            d.second = None;
                        } else if d.first.is_none() || d.second.is_some() {
                            d.first = Some(i);
                            d.second = None;
                        } else {
                            d.second = Some(i);
                        }
                    }
                    Merge if d.layout.grid.merge(d.first?, d.second?) => {
                        d.first = None;
                        d.second = None;
                    }
                    Split if d.can_split() && d.layout.grid.split(d.first?) => {
                        d.first = None;
                    }
                    _ => (),
                }
                if let Some(id) = d.id {
                    let old = &self.entries[id];
                    if !d.grid().same_shape(&old.grid) {
                        d.id = None;
                        if d.layout.name == old.name {
                            d.layout.name = next_name();
                        }
                        if d.pair() == old.pair {
                            d.layout.pair = None;
                        }
                    }
                }
            }
        }
        None
    }
}

// Combinations store geometry, never a mutable index into the user's layout catalogue.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Frozen {
    pub(crate) grid: Grid,
    pub name: String,
    pub locked: bool,
    pub portrait: Option<bool>,
}
impl Frozen {
    pub fn valid(&self) -> bool {
        self.grid.valid() && (valid_name(&self.name) || PRESETS.iter().any(|p| p.0 == self.name))
    }
    pub fn cells(&self) -> Vec<Rect> {
        self.grid.cells()
    }
    fn layout(&self, pair: Option<usize>) -> Layout {
        Layout {
            name: self.name.chars().take(12).collect(),
            grid: self.grid.clone(),
            locked: self.locked,
            portrait: self.portrait,
            pair,
        }
    }
}
impl Layouts {
    pub fn freeze(&self, id: usize) -> Frozen {
        let l = &self.entries[id];
        Frozen {
            grid: l.grid.clone(),
            name: l.name.clone(),
            locked: l.locked,
            portrait: l.portrait,
        }
    }
    pub fn restore(&mut self, geometry: &Frozen, other: Option<&Frozen>) -> Option<usize> {
        if !geometry.valid() || other.is_some_and(|v| !v.valid()) {
            return None;
        }
        for i in 0..self.len() {
            let matches = |id: usize, value: &Frozen| {
                let entry = &self.entries[id];
                entry.grid == value.grid
                    && entry.locked == value.locked
                    && entry.portrait == value.portrait
                    && (entry.name == value.name
                        || id >= PRESETS.len() && entry.name == value.layout(None).name)
            };
            if matches(i, geometry)
                && other.is_none_or(|v| self.pair(i).is_some_and(|j| matches(j, v)))
            {
                return Some(i);
            }
        }
        let i = self.len();
        self.entries.push(geometry.layout(other.map(|_| i + 1)));
        if let Some(other) = other {
            self.entries.push(other.layout(Some(i)));
        }
        Some(i)
    }
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.chars().count() <= 12 && !name.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;
    use GridAction::*;

    #[test]
    fn preview_and_playback_share_only_visible_edges() {
        let mut l = Layouts::default();
        assert!(l.valid());
        for i in 0..PRESETS.len() {
            assert_eq!(l.cells(i), crate::layout::cells(i));
        }
        assert_eq!(l.divider(6, 100., 300., 900., 600.), None);
        let d = l.divider(6, 750., 300., 900., 600.).unwrap();
        l.move_divider(6, d, 0.8, 0.1);
        let moved = l.cells(6);
        assert_eq!(moved[0].h, 1.);
        assert_eq!(moved[1].h, 0.25);
        assert_eq!(moved[2].y, 0.25);
        l.cancel_divider(6, d);
        assert_eq!(l.cells(6), crate::layout::cells(6));
        l.toggle_lock(6);
        assert_eq!(l.divider(6, 750., 300., 900., 600.), None);
        l.move_divider(6, d, 0.8, 0.9);
        assert_eq!(l.cells(6), crate::layout::cells(6));
    }

    #[test]
    fn grid_drafts_save_atomically_and_keep_pairing_symmetric() {
        let mut l = Layouts::default();
        for a in [
            Open,
            New(3),
            Select(0),
            Select(2),
            Merge,
            Direction(Some(true)),
            Pair(5),
        ] {
            l.edit(5, a);
        }
        l.rename("  纵向七格  ");
        let persisted: Layouts = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        assert_eq!(persisted, Layouts::default());
        let id = l.edit(5, Save).unwrap();
        assert_eq!(l.cells(id).len(), 7);
        assert_eq!(l.name(id), "纵向七格");
        assert!(!l.compatible(id, false));
        assert!(l.compatible(id, true));
        assert_eq!(l.pair(id), Some(5));
        assert_eq!(l.pair(5), Some(id));
        assert!(l.valid());
        for a in [
            Open,
            Copy,
            Pair(5),
            Select(0),
            Split,
            Nudge(-1),
            Reset,
            Lock,
            Nudge(-1),
        ] {
            l.edit(id, a);
        }
        let copy = l.edit(id, Save).unwrap();
        assert_ne!(copy, id);
        assert_eq!(l.cells(copy), l.cells(5));
        assert!(l.locked(copy));
        assert_eq!(l.cells(id).len(), 7);
        assert_eq!(l.pair(id), None);
        assert_eq!(l.pair(5), Some(copy));
        assert!(l.valid());
        l.entries[5].pair = Some(700);
        assert!(!l.valid());
    }

    #[test]
    fn merge_preserves_active_wall_until_the_new_layout_is_chosen() {
        let mut l = Layouts::default();
        for a in [
            Open,
            New(4),
            Select(0),
            Select(10),
            Merge,
            Select(4),
            Select(5),
            Merge,
            Select(5),
            Select(6),
            Merge,
        ] {
            l.edit(3, a);
        }
        let id = l.edit(3, Save).unwrap();
        let original = l.cells(id);
        assert_eq!(original.len(), 6);
        assert_eq!(
            original[0],
            Rect {
                x: 0.,
                y: 0.,
                w: 0.75,
                h: 0.75
            }
        );
        for a in [Open, Select(4), Select(5), Merge] {
            l.edit(id, a);
        }
        assert!(l.save_as_new());
        let shown = l.draft_name().to_owned();
        assert_ne!(l.name(id), shown);
        let smaller = l.edit(id, Save).unwrap();
        assert_eq!(l.name(smaller), shown);
        assert_ne!(id, smaller);
        assert_eq!(l.cells(id), original);
        assert_eq!(l.cells(smaller).len(), 5);
        assert!(l.valid());
    }
}
