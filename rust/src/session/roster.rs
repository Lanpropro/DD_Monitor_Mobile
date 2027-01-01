use super::*;
use crate::placement::canonical;
impl Session {
    pub(super) fn place(&mut self, op: &str, v: &Value) -> Result<()> {
        let (rooms, slots): (Vec<Room>, Vec<usize>) = if op == "place" {
            (vec![parse(&v["room"])?], vec![num(v, "slot")?])
        } else {
            (parse(&v["rooms"])?, parse(&v["slots"])?)
        };
        check(!rooms.is_empty() && rooms.len() == slots.len(), BAD)?;
        let mut wall = self.wall.clone();
        let since = wall.generation;
        let mut used = std::collections::HashSet::new();
        for (room, slot) in rooms.iter().zip(slots) {
            check(
                room.valid() && room.platform == BILI,
                "暂不支持此平台的房间",
            )?;
            check(used.insert(slot), "不能重复放入同一个位置")?;
            if let Some(i) = wall.room_slot(room.id) {
                check(
                    i < wall.capacity() && rooms.len() == 1,
                    "该房间已在直播墙上",
                )?;
                wall.act(Action::Page(Page::Wall));
                wall.selected = Some(i);
                continue;
            }
            let target = wall.target(slot).ok_or("位置已改变，请重新选择")?;
            check(
                wall.slots[slot].is_none() || v["confirm"] == true,
                "请确认替换当前画面",
            )?;
            wall.place_live(target, canonical(room.id))?;
        }
        self.follows.data.apply_defaults(&mut wall, since);
        self.wall = wall;
        for mut r in rooms {
            r.id = canonical(r.id);
            self.follows.watching.select(&self.follows.data, r.id);
            self.follows.remember_direct(r);
        }
        Ok(())
    }

    pub(super) fn roster(&mut self, op: &str, v: &Value) -> Result<()> {
        let mut c = self.follows.data.clone();
        let value = &v["value"];
        let folder = || num(v, "folder").and_then(|i| (i < c.groups.len()).then_some(i).ok_or(BAD));
        match op {
            "catalog" => match text(v, "key")? {
                "view" => c.view = parse(value)?,
                "columns" => c.columns = parse(value)?,
                "details" => c.details = parse(value)?,
                "hide_avatar" => c.hide_avatar = parse(value)?,
                "show_identity" => c.show_identity = parse(value)?,
                "group" => c.group = parse(value)?,
                "status" => c.status = parse(value)?,
                "sort" => c.sort = parse(value)?,
                "hide_platform" => c.hide_platform = parse(value)?,
                "platform" => c.platform = parse(value)?,
                "picker_live" => c.picker_live = parse(value)?,
                _ => return Err(BAD),
            },
            "add" => {
                let r: Room = parse(&v["room"])?;
                check(r.valid() && r.platform == BILI, BAD)?;
                c.add(r, folder()?).ok_or(BAD)?;
            }
            "refreshRooms" => {
                let rooms: Vec<Room> = parse(&v["rooms"])?;
                self.monitor.hour = parse(&v["hour"]).unwrap_or(0);
                let mut accepted = 0;
                for r in rooms {
                    let id = r.id;
                    if r.platform == BILI && c.refresh(r) {
                        accepted += 1;
                        if let Some(i) = c.index(BILI, id) {
                            self.monitor
                                .record(&c.entries[i], c.settings, v["foreground"] == true);
                        }
                    }
                }
                self.monitor.completed(accepted == 0);
            }
            "sort" => c.set_sort(folder()?, parse(value)?),
            "addGroup" => {
                c.add_group(text(v, "name")?)
                    .ok_or("名称为空、过长或重复")?;
            }
            "deleteGroup" => check(c.delete_group(folder()?), "不能删除默认分组")?,
            "renameGroup" => check(
                c.rename_group(folder()?, text(v, "name")?),
                "不能重命名默认分组，或名称无效、重复",
            )?,
            "move" | "unfollow" => {
                let indices: Vec<usize> = parse(&v["indices"])?;
                check(indices.iter().all(|i| *i < c.entries.len()), BAD)?;
                if op == "move" {
                    check(c.move_to(&indices, folder()?), BAD)?;
                } else {
                    for i in &indices {
                        self.monitor.forget(c.entries[*i].room.id);
                    }
                    c.remove(&indices);
                }
            }
            "reorder" => {
                let (a, b) = (num(v, "from")?, num(v, "to")?);
                check(
                    a < c.entries.len() && b < c.entries.len() && c.can_reorder(a, b),
                    "请在同分组内调整顺序",
                )?;
                c.fix_order(c.entries[a].folder, Some((a, b)));
            }
            "freeze" => c.fix_order(folder()?, None),
            "note" | "special" | "pin" | "rule" => {
                let i = num(v, "index")?;
                let entry = c.entries.get_mut(i).ok_or(BAD)?;
                match op {
                    "note" => c.set_note(i, text(v, "value")?),
                    "special" => entry.special = parse(value)?,
                    "pin" => entry.pinned = parse(value)?,
                    _ => entry.rule = parse(value)?,
                }
            }
            "settings" => c.settings = parse(value)?,
            "clearHistory" => c.clear_history(),
            "pauseHistory" => c.history.paused = !c.history.paused,
            _ => return Err(BAD),
        }
        check(c.valid(), BAD)?;
        if op == "rule" {
            let e = &c.entries[num(v, "index")?];
            self.monitor.forget(e.room.id);
            self.monitor.record(e, c.settings, true);
        }
        self.follows.data = c;
        self.catalog_changed = true;
        Ok(())
    }
}
