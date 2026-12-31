use crate::catalog::{Catalog, Room};
use crate::following::BILI;
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edit {
    Login,
    WebExit,
    Manage,
    Load,
    Read(usize),
    Toggle(usize),
    All,
    Import,
    Cancel,
    Compose(usize),
    Home(usize),
}

#[derive(Default, Deserialize)]
pub struct Identity {
    pub current: String,
    pub display: String,
    pub count: usize,
    pub revision: u32,
    pub blocked: bool,
    #[serde(default)]
    pub web_trial: bool,
}

#[derive(Deserialize)]
pub struct Remote {
    pub page: usize,
    pub next: bool,
    pub rooms: Vec<Room>,
    pub skipped: Vec<String>,
    revision: u32,
    #[serde(skip)]
    pub selected: HashSet<usize>,
}

#[derive(Default)]
pub struct Accounts {
    pub user: Identity,
    pub remote: Option<Remote>,
    pub report: String,
}

impl Accounts {
    pub fn update(&mut self, data: &str) {
        if let Ok(view) = serde_json::from_str::<Identity>(data) {
            if view.revision != self.user.revision || view.blocked || view.current.is_empty() {
                self.remote = None;
                self.report.clear();
            }
            self.user = view;
        }
    }

    pub fn preview(&mut self, data: &str) {
        let Ok(page) = serde_json::from_str::<Remote>(data) else {
            self.report = "资料格式错误，请重试".into();
            return;
        };
        if !self.user.current.is_empty()
            && page.revision == self.user.revision
            && page.page > 0
            && page.rooms.len() <= 50
            && page
                .rooms
                .iter()
                .all(|r| r.platform == BILI && r.uid != 0 && r.id != 0)
        {
            self.remote = Some(page);
            self.report.clear();
        }
    }

    pub fn apply(&mut self, catalog: &mut Catalog) {
        let Some(page) = &mut self.remote else { return };
        if page.revision != self.user.revision
            || self.user.current.is_empty()
            || page.selected.is_empty()
        {
            return;
        }
        let mut added = 0;
        let mut exists = 0;
        let mut failed = Vec::new();
        for item in &page.rooms {
            if !page.selected.contains(&item.id) {
                continue;
            }
            match catalog.add(item.clone(), 0) {
                Some((_, true)) => added += 1,
                Some((_, false)) => exists += 1,
                None => failed.push(item.name.clone()),
            }
        }
        page.selected.clear();
        self.report = format!(
            "已加入默认分组 {added} 人，跳过已有 {exists} 人，失败 {} 人　{}",
            failed.len(),
            failed.join("、")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn web_session_exit_discards_unconfirmed_imports_and_late_pages() {
        let mut a = Accounts::default();
        a.update(r#"{"current":"测试","display":"测试","count":0,"revision":3,"blocked":false,"web_trial":true}"#);
        assert!(a.user.web_trial);
        let response = r#"{"page":1,"rooms":[],"skipped":[],"revision":3,"next":false}"#;
        a.preview(response);
        assert!(a.remote.is_some());
        a.update(r#"{"current":"","display":"","count":0,"revision":4,"blocked":false,"web_trial":true}"#);
        a.preview(response);
        assert!(a.remote.is_none());
        assert!(a.user.current.is_empty());
    }

    #[test]
    fn import_is_opt_in_deduplicated_and_invalidated_on_switch() {
        let mut a = Accounts::default();
        let mut c = Catalog::default();
        let room = |id: usize| Room {
            platform: BILI.into(),
            id,
            uid: id + 1,
            name: format!("T{id}"),
            ..Default::default()
        };
        c.add_group("组");
        c.add(room(2), 1);
        c.entries[0].note = "保留".into();
        let page=json!({"page":1,"rooms":[room(2),room(5)],"skipped":["未开通"],"revision":1,"next":false}).to_string();
        a.preview(&page);
        assert!(a.remote.is_none());
        a.update(r#"{"current":"甲","display":"乙","count":2,"revision":1,"blocked":false}"#);
        assert!(!a.user.web_trial);
        assert_eq!(a.user.count, 2);
        assert_eq!(a.user.display, "乙");
        a.preview(&page);
        a.apply(&mut c);
        assert_eq!(c.entries.len(), 1);
        let r = a.remote.as_mut().unwrap();
        assert_eq!(r.skipped.len(), 1);
        assert!(!r.next);
        r.selected.extend([2, 5]);
        a.apply(&mut c);
        assert_eq!(c.entries.len(), 2);
        assert_eq!(c.entries[0].folder, 1);
        assert_eq!(c.entries[0].note, "保留");
        a.update(r#"{"current":"乙","display":"乙","count":2,"revision":2,"blocked":false}"#);
        a.preview(&page);
        assert!(a.remote.is_none());
    }
}
