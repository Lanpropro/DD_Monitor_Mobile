use super::*;
use crate::{
    gestures::{GestureAction as G, TRIGGERS},
    policy,
};

impl Session {
    pub(super) fn action(&mut self, op: &str, v: &Value) -> Result<()> {
        let w = &mut self.wall;
        let i = num(v, "slot").unwrap_or(usize::MAX);
        let value = &v["value"];
        let occupied = i < w.capacity() && w.slots[i].is_some();
        let action = match op {
            "page" => Action::Page(
                *[Page::Wall, Page::Follows, Page::Mine]
                    .get(num(v, "value")?)
                    .ok_or(BAD)?,
            ),
            "dock" => Action::Style(
                *[Dock::Bar, Dock::Drawer, Dock::Tabs]
                    .get(num(v, "value")?)
                    .ok_or(BAD)?,
            ),
            "back" => Action::Back,
            "dismiss" => Action::Dismiss,
            "allFollows" => Action::AllFollows,
            "layout" => {
                let id = num(v, "id")?;
                check(id < w.layouts.len(), BAD)?;
                Action::Layout(id)
            }
            "custom" => Action::SnapLayout(match num(v, "kind")? {
                3 => Snap::Nine,
                4 => Snap::Sixteen,
                5 => Snap::Aspect,
                _ => return Err(BAD),
            }),
            "copyLayout" | "resetLayout" => {
                let l = &mut w.layouts;
                l.edit(w.preset, GridAction::Open);
                if op == "copyLayout" {
                    let name = text(v, "name")?.trim();
                    check(
                        (1..=12).contains(&name.chars().count())
                            && !name.chars().any(char::is_control),
                        "布局名称需要 1 至 12 个字符",
                    )?;
                    l.edit(w.preset, GridAction::Copy);
                    l.rename(name);
                } else {
                    l.edit(w.preset, GridAction::Reset);
                }
                Action::Layout(l.edit(w.preset, GridAction::Save).ok_or("无法保存布局")?)
            }
            "divider" => {
                let (x, y, dx, dy): (f32, f32, f32, f32) = (
                    parse(&v["x"])?,
                    parse(&v["y"])?,
                    parse(&v["dx"])?,
                    parse(&v["dy"])?,
                );
                let h = w.content_height(self.height, self.visible);
                let edge = w
                    .layouts
                    .edges(w.preset)
                    .into_iter()
                    .filter_map(|e| Some((e.distance(x * self.width, y * h, self.width, h)?, e)))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .ok_or("请长按画面之间的边缘")?
                    .1;
                w.layouts.move_divider(
                    w.preset,
                    edge.divider,
                    edge.position + dx,
                    edge.position + dy,
                );
                return Ok(());
            }
            "snap" if occupied => return check(w.place_on_grid(i, parse(&v["area"])?), "无法放置"),
            "swap" if occupied => {
                let j = num(v, "to")?;
                check(j < w.capacity(), BAD)?;
                if let Some([_, _, width, height]) = w
                    .layouts
                    .footprint(w.preset, i)
                    .filter(|_| w.layouts.snap(w.preset).is_some())
                {
                    let [_, _, tw, th] = w.layouts.footprint(w.preset, j).ok_or(BAD)?;
                    check((width, height) == (tw, th), "只能交换相同大小的画面")?;
                }
                w.swap(i, j);
                return Ok(());
            }
            "forget" if (w.capacity()..16).contains(&i) => Action::Forget(i),
            "autoHide" => Action::HideControls,
            "locked" => Action::Orientation,
            "grace" => Action::Grace,
            "policyMode" => Action::Policy(policy::Edit::Mode),
            "secondary" => Action::Policy(policy::Edit::Secondary),
            "limit" => Action::Policy(policy::Edit::Limit),
            "prefs" => {
                let p = &mut w.profile.prefs;
                match text(v, "key")? {
                    "labels" => p.labels = parse(value)?,
                    "light" => p.light = parse(value)?,
                    "reverse" => p.reverse = parse(value)?,
                    "auto_picture" => p.auto_picture = parse(value)?,
                    "reduced" => p.reduced = parse(value)?,
                    "timeout" => {
                        let n = parse(value)?;
                        check(matches!(n, 5 | 10 | 15), BAD)?;
                        p.timeout = n
                    }
                    "shown" => p.shown = parse(value)?,
                    "order" => {
                        let a: [usize; 3] = parse(value)?;
                        let mut b = a;
                        b.sort();
                        check(b == [0, 1, 2], BAD)?;
                        p.order = a
                    }
                    "limits" => {
                        let a: [u8; 3] = parse(value)?;
                        check(a.iter().all(|n| (1..=16).contains(n)), BAD)?;
                        p.limits = a
                    }
                    _ => return Err(BAD),
                }
                return Ok(());
            }
            "gesture" | "resetGesture" => {
                let full = parse(&v["full"])?;
                w.bindings.act(G::Mode(full), full);
                if op == "gesture" {
                    let t = TRIGGERS.get(num(v, "index")?).ok_or(BAD)?.0;
                    let cmd = parse(value)?;
                    check(t.choices(full).contains(&cmd), BAD)?;
                    for step in [G::Pick(t), G::Propose(cmd), G::Confirm] {
                        w.bindings.act(step, full);
                    }
                } else {
                    w.bindings.act(G::Reset, full);
                }
                return Ok(());
            }
            "chatSettings" => {
                let mut prefs = self.chat.clone();
                prefs.scroll = parse(&value["scroll"])?;
                prefs.filter = parse(&value["filter"])?;
                check(prefs.valid(), "弹幕参数不在允许范围")?;
                self.chat = prefs;
                return Ok(());
            }
            "silent" => Action::Audio(AudioAction::Silence),
            "exclusive" => Action::Audio(AudioAction::Exclusive),
            "followAudio" => Action::Audio(AudioAction::Follow),
            "pageAudio" => Action::Audio(AudioAction::NextPage),
            _ if !occupied => return Err("此位置没有直播间"),
            "volume" => Action::Audio(AudioAction::Volume(i, parse(value)?)),
            "mute" => Action::Audio(AudioAction::Mute(i)),
            "solo" => Action::Audio(AudioAction::Solo(i)),
            "channel" => Action::Audio(AudioAction::Channel(i)),
            "zoom" => {
                w.slots[i].as_mut().unwrap().zoom = crate::gestures::zoom(1., parse(value)?);
                return Ok(());
            }
            "fit" => {
                w.slots[i].as_mut().unwrap().fit = parse(value)?;
                return Ok(());
            }
            _ => {
                let a = match op {
                    "select" => Action::Select(i),
                    "fullscreen" => Action::Fullscreen,
                    "pause" => Action::Pause,
                    "refresh" => Action::Refresh,
                    "comments" => Action::Comments,
                    "remove" => Action::Remove,
                    "quality" => match num(v, "value")? {
                        0 => Action::AutoQuality,
                        n @ 1..=100000 => Action::Quality(n),
                        _ => return Err(BAD),
                    },
                    _ => return Err(BAD),
                };
                w.selected = Some(i);
                a
            }
        };
        w.act(action);
        if op == "locked" && !w.rotation.locked {
            w.sync_portrait_layouts(self.width, self.height, self.visible);
            w.rotate(self.height > self.width, Instant::now());
        }
        Ok(())
    }

    pub(super) fn combo(&mut self, op: &str, v: &Value) -> Result<()> {
        let id = v["id"].as_u64().unwrap_or(0);
        let catalog = &mut self.follows.data;
        let sets = &mut catalog.sets;
        if op == "comboApply" {
            let s = sets.find(id).cloned().ok_or("组合不存在")?;
            check(
                s.removed(&self.wall).next().is_none() || v["confirm"] == true,
                "请确认将要移出的房间",
            )?;
            self.wall = s.prepare(&self.wall, catalog)?;
            self.active = Some(id);
        } else if op == "comboDelete" {
            sets.entries.retain(|s| s.id != id);
            if self.active == Some(id) {
                self.active = None;
            }
        } else {
            let name = text(v, "name")?.trim();
            check(
                crate::combinations::valid_name(name),
                "组合名需要 1 至 24 个字符",
            )?;
            check(
                !sets.entries.iter().any(|s| s.name == name && s.id != id),
                "已有同名组合，请确认覆盖",
            )?;
            if op == "comboRename" {
                let mut item = sets.find(id).ok_or("组合不存在")?.clone();
                item.name = name.into();
                sets.save(item)?;
            } else {
                let item = Combination::capture(&self.wall, id, name.into(), parse(&v["fields"])?)?;
                self.active = Some(sets.save(item)?);
            }
        }
        self.catalog_changed = true;
        Ok(())
    }
}
