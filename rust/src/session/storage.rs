use super::*;
use std::fs;
const IO: &str = "无法读写本机数据，请检查存储空间和目录权限";
impl Session {
    pub(super) fn open(v: &Value) -> Result<Self> {
        let root = PathBuf::from(text(v, "dir")?);
        check(root.is_absolute(), BAD)?;
        fs::create_dir_all(&root).map_err(|_| IO)?;
        transfer::transaction::recover(&root).map_err(|_| IO)?;
        let mut wall = snapshot::load(&root).map_err(|_| "直播墙存档无法读取，已保留原件")?;
        wall.dock = preference::load(&root);
        if let Some((p, auto)) = preference::read_options(&root) {
            wall.profile.prefs = p;
            wall.auto_hide = auto;
        }
        wall.resume_pending(Instant::now());
        let chat = chat::Preferences::load(&root).map_err(|_| "弹幕设置无法读取，已保留原件")?;
        let mut follows = Following::new(Some(&root));
        check(!follows.unreadable, "关注文件读取失败，已保留原件")?;
        let offline = v["seed"] == "offline";
        if (offline || v["seed"] == "live")
            && !root.join("wall-v1.json").exists()
            && !root.join("follows-v1.json").exists()
        {
            let rooms = [
                ("海岸放映室", "日落时分 · 灯塔与潮汐"),
                ("夜行电台", "霓虹都市 · 深夜漫游"),
                ("山野频道", "雪线之上 · 穿过云海"),
                ("深空观测站", "星球轨道 · 蓝色时刻"),
            ];
            for (i, (name, title)) in rooms.into_iter().enumerate() {
                if !offline && i > 1 {
                    break;
                }
                let alias = [55, 999, 0, 0][i];
                let id = if offline {
                    1001 + i
                } else {
                    crate::placement::canonical(alias)
                };
                let room = Room {
                    platform: BILI.into(),
                    id,
                    alias: if offline { 0 } else { alias },
                    uid: 0,
                    name: if offline {
                        name.into()
                    } else {
                        format!("房间 {alias}")
                    },
                    title: if offline { title.into() } else { String::new() },
                    avatar: String::new(),
                    cover: String::new(),
                    live: offline.then_some(true),
                    started: 0,
                    updated: 0,
                };
                follows.data.add(room, 0);
                if i < 2 {
                    wall.place_live(wall.target(i).ok_or(BAD)?, id)?;
                }
            }
            wall.selected = Some(0);
            wall.audio.silent = true;
        }
        Ok(Self {
            wall,
            monitor: Default::default(),
            follows,
            chat,
            root,
            active: None,
            width: 1280.,
            height: 800.,
            scale: 1.,
            visible: true,
            incoming: None,
            catalog_changed: true,
            offline,
        })
    }
    pub(super) fn save(&self) -> Result<()> {
        let w = &self.wall;
        let data = w.encode().map_err(|_| IO)?;
        snapshot::save(&self.root, &data).map_err(|_| IO)?;
        catalog::save(&self.root, &self.follows.data).map_err(|_| IO)?;
        preference::save(&self.root, w.dock).map_err(|_| IO)?;
        preference::save_options(&self.root, w.profile.prefs, w.auto_hide).map_err(|_| IO)?;
        self.chat.save(&self.root).map_err(|_| IO)
    }
    pub(super) fn backup(&mut self, op: &str, v: &Value) -> Result<Value> {
        let scopes = if v["scopes"].is_null() {
            transfer::DEFAULT_SCOPES
        } else {
            parse(&v["scopes"])?
        };
        if op == "export" {
            let bytes = transfer::Backup::export(
                &self.follows.data,
                &self.wall,
                &self.chat,
                scopes,
                now(),
            )?;
            fs::write(self.root.join("transfer-out.tmp"), bytes).map_err(|_| IO)?;
            return Ok(json!({}));
        }
        if op == "previewImport" {
            self.incoming = None;
            let path = self.root.join("transfer-in.tmp");
            let bytes = fs::read(&path).map_err(|_| IO)?;
            let _ = fs::remove_file(path);
            let backup = transfer::Backup::read(&bytes)?;
            let result = json!({"available":backup.available(),"counts":backup.scope_counts()});
            self.incoming = Some(backup);
            return Ok(result);
        }
        let plan = self.incoming.as_ref().ok_or(BAD)?.plan(
            &self.follows.data,
            &self.wall,
            &self.chat,
            &transfer::Changes {
                scopes,
                ..Default::default()
            },
        )?;
        transfer::transaction::commit(&self.root, &plan, &self.wall, &self.chat, scopes)?;
        self.wall.layouts = plan.layouts;
        self.wall.profile.prefs.light = plan.light;
        self.chat = plan.chat;
        self.follows.data = plan.catalog;
        self.monitor = Default::default();
        self.incoming = None;
        self.catalog_changed = true;
        self.handle("open", v)
    }
}
