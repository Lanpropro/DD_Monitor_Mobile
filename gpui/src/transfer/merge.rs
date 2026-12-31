use super::*;
use crate::{
    catalog::Room,
    monitor::{Field, FIELDS},
};
use std::collections::HashMap;

#[derive(Default, Clone)]
pub struct Changes {
    pub scopes: [bool; 6],
    pub chosen: HashSet<(usize, usize)>,
    pub verified: HashMap<usize, usize>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Difference {
    pub key: (usize, usize),
    pub label: &'static str,
    pub current: String,
    pub incoming: String,
}
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Row {
    pub title: String,
    pub detail: String,
    pub fields: Vec<Difference>,
}
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Report {
    pub added: usize,
    pub repeated: usize,
    pub unavailable: usize,
    pub skipped: usize,
    pub unresolved: usize,
    pub groups: usize,
    pub sets: usize,
    pub layouts: usize,
    pub conflicts: usize,
    pub rows: Vec<Row>,
}
pub struct Plan {
    pub catalog: Catalog,
    pub layouts: Layouts,
    pub chat: Preferences,
    pub light: bool,
    pub report: Report,
}

fn same_set(old: &Combination, other: &Combination) -> bool {
    old.name == other.name
        && old.fields == other.fields
        && old.slots == other.slots
        && old.grid == other.grid
        && old.pair == other.pair
}
fn on(flag: bool) -> String {
    if flag {
        "开".into()
    } else {
        "关".into()
    }
}
fn differences(
    p: &Person,
    old: &crate::catalog::Entry,
    desktop: bool,
    id: usize,
) -> Vec<Difference> {
    let mut out = vec![];
    let mut add = |index, label, current: String, incoming: String| {
        if current != incoming {
            out.push(Difference {
                key: (id, index),
                label,
                current,
                incoming,
            });
        }
    };
    for (i, (f, title)) in FIELDS.into_iter().enumerate() {
        let mut new = old.rule.play;
        new.take_field(p.rule.play, f);
        if new != old.rule.play
            && (!desktop
                || matches!(f, Field::Quality) && p.rule.play.quality.is_some()
                || matches!(f, Field::Volume) && p.rule.play.volume.is_some())
        {
            add(i, title, old.rule.play.value(f, false), new.value(f, false));
        }
    }
    if !desktop || p.rule.start {
        add(6, "开播提醒", on(old.rule.start), on(p.rule.start));
    }
    if !desktop {
        add(7, "下播提醒", on(old.rule.end), on(p.rule.end));
        add(8, "特别关注", on(old.special), on(p.special));
        add(9, "备注", old.note.clone(), p.note.clone());
    }
    add(10, "置顶", on(old.pinned), on(p.pinned));
    out
}
fn use_field(c: &mut Catalog, i: usize, p: &Person, k: usize) {
    let old = &mut c.entries[i];
    match k {
        0..=5 => old.rule.play.take_field(p.rule.play, FIELDS[k].0),
        6 => old.rule.start = p.rule.start,
        7 => old.rule.end = p.rule.end,
        8 => old.special = p.special,
        9 => c.set_note(i, &p.note),
        10 => old.pinned = p.pinned,
        _ => (),
    }
}

impl Backup {
    // Local identities and explicit desktop resolved IDs need no network.
    // Unknown numbers are never inserted as if they were canonical.
    pub fn verify_numbers(&self, current: &Catalog) -> Vec<usize> {
        let mut ids = self.unverified.clone();
        for e in &current.entries {
            if e.room.platform == BILI {
                ids.remove(&e.room.id);
                ids.remove(&e.room.alias);
            }
        }
        let mut ids = Vec::from_iter(ids);
        ids.sort_unstable();
        ids
    }
    pub fn plan(
        &self,
        current: &Catalog,
        w: &Wall,
        chat: &Preferences,
        changes: &Changes,
    ) -> Result<Plan> {
        let mut c = current.clone();
        let mut layouts = w.layouts.clone();
        let mut prefs = chat.clone();
        let mut light = w.profile.prefs.light;
        let mut r = Report::default();
        let use_part = changes.scopes;
        if !self
            .available()
            .iter()
            .zip(use_part)
            .any(|(has, chosen)| *has && chosen)
        {
            return Err("请至少选择一项可导入的内容");
        }
        let mut existing: HashMap<usize, usize> = c
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.room.platform == BILI)
            .map(|(i, e)| (e.room.id, i))
            .collect();
        let aliases: HashMap<usize, usize> = c
            .entries
            .iter()
            .filter(|e| e.room.platform == BILI && e.room.alias > 0)
            .map(|e| (e.room.alias, e.room.id))
            .collect();
        if let Some(roster) = self.follows.as_ref().filter(|_| use_part[0]) {
            r.skipped = self.skipped;
            r.repeated = self.repeated;
            let mut groups = HashMap::new();
            for name in &roster.groups {
                let i = if let Some(i) = c.groups.iter().position(|s| name == s) {
                    i
                } else {
                    r.groups += 1;
                    c.add_group(name).ok_or("无法添加分组")?
                };
                groups.insert(name, i);
            }
            let mut deferred = c
                .unavailable
                .iter()
                .map(|p| (p.platform.clone(), p.id.clone()))
                .collect::<HashSet<_>>();
            let mut imported = HashSet::new();
            for p in &roster.people {
                let mut title = format!("{} · {}", p.name, p.id);
                if p.platform != BILI {
                    let new = deferred.insert((p.platform.clone(), p.id.clone()));
                    if new {
                        c.unavailable.push(p.clone());
                        r.unavailable += 1;
                    } else {
                        r.repeated += 1;
                    }
                    r.rows.push(Row {
                        title,
                        detail: format!("{} 暂不可播放 · {} · 仅保留备份", p.platform, p.group),
                        ..Default::default()
                    });
                    continue;
                }
                let raw = room_number(&p.id).ok_or(INVALID)?;
                let id = if let Some(id) = aliases.get(&raw) {
                    *id
                } else if self.unverified.contains(&raw) && !existing.contains_key(&raw) {
                    let Some(id) = changes
                        .verified
                        .get(&raw)
                        .copied()
                        .filter(|n| (1..=999999999999).contains(n) && canonical(*n) == *n)
                    else {
                        r.unresolved += 1;
                        r.skipped += 1;
                        r.rows.push(Row {
                            title,
                            detail: "未核实 B 站房间号，已跳过。可返回重新核验".into(),
                            ..Default::default()
                        });
                        continue;
                    };
                    id
                } else {
                    raw
                };
                if id != raw {
                    title.push_str(&format!(" → {id}"));
                }
                if !imported.insert(id) {
                    r.repeated += 1;
                    r.rows.push(Row {
                        title,
                        detail: "同一房间重复出现，采用文件中的第一条".into(),
                        ..Default::default()
                    });
                    continue;
                }
                if let Some(&i) = existing.get(&id) {
                    r.repeated += 1;
                    let e = &c.entries[i];
                    let fields = differences(p, e, self.desktop(), id);
                    let local = &c.groups[e.folder];
                    let detail = if *local != p.group {
                        format!("保留本机分组「{local}」 · 文件分组「{}」", p.group)
                    } else {
                        format!("已有关注 · {local}")
                    };
                    if !fields.is_empty() || *local != p.group {
                        r.conflicts += 1
                    }
                    for diff in &fields {
                        if changes.chosen.contains(&diff.key) {
                            use_field(&mut c, i, p, diff.key.1);
                        }
                    }
                    r.rows.push(Row {
                        title,
                        detail,
                        fields,
                    });
                } else {
                    let room = Room {
                        platform: BILI.into(),
                        id,
                        name: p.name.clone(),
                        alias: if id != raw { raw } else { 0 },
                        ..Default::default()
                    };
                    let folder = *groups.get(&p.group).ok_or(INVALID)?;
                    let i = c.append(room, folder);
                    existing.insert(id, i);
                    if !p.note.is_empty() {
                        c.set_note(i, &p.note);
                    }
                    let entry = &mut c.entries[i];
                    entry.rule = p.rule;
                    entry.special = p.special;
                    entry.pinned = p.pinned;
                    r.added += 1;
                    r.rows.push(Row {
                        title,
                        detail: format!("新增关注 · {}", p.group),
                        ..Default::default()
                    });
                }
            }
        }
        if let Some(items) = self.combinations.as_ref().filter(|_| use_part[1]) {
            // Match by value with multiplicity. Two intentional identical copies
            // survive a round trip; importing the same file again adds neither.
            let mut matched = vec![false; current.sets.entries.len()];
            let mut additions = vec![];
            for item in items {
                let known = current
                    .sets
                    .entries
                    .iter()
                    .enumerate()
                    .position(|(i, s)| !matched[i] && same_set(s, item));
                if let Some(i) = known {
                    matched[i] = true;
                    r.repeated += 1;
                } else {
                    let mut copy = item.clone();
                    copy.id = 0;
                    additions.push(copy);
                    r.sets += 1;
                }
                let unavailable = item
                    .slots
                    .iter()
                    .flatten()
                    .filter(|s| s.platform != BILI)
                    .count();
                r.rows.push(Row {
                    title: item.name.clone(),
                    detail: format!(
                        "{}组合 · {}{}",
                        if known.is_some() { "已有" } else { "新增" },
                        item.grid.name,
                        if unavailable > 0 {
                            format!(" · {unavailable} 格平台不可用")
                        } else {
                            String::new()
                        }
                    ),
                    ..Default::default()
                });
            }
            for item in additions.into_iter().rev() {
                c.sets.save(item)?;
            }
        }
        if let Some(items) = self.layouts.as_ref().filter(|_| use_part[2]) {
            for layout in items {
                let before = layouts.len();
                layouts
                    .restore(&layout.primary, layout.pair.as_ref())
                    .ok_or("无法恢复布局")?;
                let added = layouts.len() - before;
                if added == 0 {
                    r.repeated += 1
                }
                r.layouts += added;
                r.rows.push(Row {
                    title: layout.primary.name.clone(),
                    detail: match added {
                        0 => "已有布局",
                        1 => "新增布局",
                        _ => "新增一对布局",
                    }
                    .into(),
                    ..Default::default()
                })
            }
        }
        if let Some(f) = self.filter.as_ref().filter(|_| use_part[3]) {
            if *f != prefs.filter {
                r.rows.push(Row {
                    title: "弹幕过滤".into(),
                    detail: "应用文件中的屏蔽词、用户、等级和高亮设置".into(),
                    ..Default::default()
                });
                prefs.filter = f.clone()
            }
        }
        if let Some(h) = self.history.as_ref().filter(|_| use_part[4]) {
            for row in &h.recent {
                if let Some(v) = c.history.recent.iter_mut().find(|v| v.room.id == row.id) {
                    v.time = v.time.max(row.time);
                    continue;
                }
                let room = existing
                    .get(&row.id)
                    .map(|&i| c.entries[i].room.clone())
                    .unwrap_or_else(|| Room {
                        platform: BILI.into(),
                        id: row.id,
                        name: row.name.clone(),
                        ..Default::default()
                    });
                c.history.recent.push(Visit {
                    room,
                    time: row.time,
                });
            }
            c.history.recent.sort_by_key(|v| std::cmp::Reverse(v.time));
            c.history.recent.truncate(crate::history::LIMIT);
            for (id, count) in &h.counts {
                if let Some(&i) = existing.get(id) {
                    c.entries[i].visits = c.entries[i].visits.max(*count)
                } else {
                    r.skipped += 1
                }
            }
            r.rows.push(Row {
                title: "合并观看历史".into(),
                detail: format!(
                    "保留最近 {} 个房间 · 次数取较大值，不相加",
                    c.history.recent.len()
                ),
                ..Default::default()
            });
        }
        if let Some(a) = self.appearance.as_ref().filter(|_| use_part[5]) {
            light = a.light;
            prefs.scroll = a.scroll.clone();
            prefs.list = a.list.clone();
            r.rows.push(Row {
                title: "外观与弹幕样式".into(),
                detail: format!(
                    "切换到{}，保留本机导航、手势和浮窗位置",
                    if light { "浅色" } else { "深色" }
                ),
                ..Default::default()
            });
        }
        if !c.valid() || !layouts.valid() || !prefs.valid() {
            return Err(INVALID);
        }
        r.rows.sort_by_key(|row| row.fields.is_empty());
        Ok(Plan {
            catalog: c,
            layouts,
            chat: prefs,
            light,
            report: r,
        })
    }
}
