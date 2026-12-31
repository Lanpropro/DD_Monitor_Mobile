use super::*;
use crate::{
    catalog::{self, Room},
    grid::GridAction,
    model::Action,
};
use serde_json::{json, Value};
fn sample() -> Value {
    json!({
      "format":DESKTOP,"version":1,
      "settings":{"screenshot_dir":"local-only","streamer_defaults":{
        "55":{"playback":720,"volume":0,"windows_live_notice":true,"auto_record":true},
        "1101":{"playback":{"qn":400},"volume":65},
        "1102":{"playback":540}
      }},
      "shortcuts":{"mute":"private-binding"},
      "follows":{"rooms":["55","21144080","1101","1101","1102","twitch:sample"],
        "custom_order":["1101","55"],"pinned":["1101"],
        "platform_rooms":{"1101":{"uname":"示例房间","resolved_room_id":"1101","follow_account_ref":true,"sec_uid":"private-id"},"1102":{"resolved_room_id":"1102"}},
        "follow_folders":[{"id":"a","type":"normal","name":"赛事","rooms":["55","1101","twitch:sample"]},
            {"id":"b","type":"smart","name":"筛选","rooms":[]}]}
    })
}
fn read(value: &Value) -> Result<Backup> {
    Backup::read(value.to_string().as_bytes())
}
fn all() -> Changes {
    Changes {
        scopes: [true; 6],
        ..Default::default()
    }
}
fn wall() -> Wall {
    let mut w = Wall::default();
    w.act(Action::Layout(3));
    w.place_live(w.target(0).unwrap(), 1101).unwrap();
    w.layouts.edit(3, GridAction::New(3));
    w.layouts.edit(3, GridAction::Pair(3));
    w.layouts.edit(3, GridAction::Save).unwrap();
    w
}
#[test]
fn desktop_conversion_is_idempotent_and_never_takes_credentials_or_recording_settings() {
    let b = read(&sample()).unwrap();
    assert!(b.desktop());
    assert!(b.verify_numbers(&Catalog::default()).is_empty());
    let reverse =
        read(&json!({"format":DESKTOP,"version":1,"follows":{"rooms":["21144080","55"]}})).unwrap();
    assert!(reverse.verify_numbers(&Catalog::default()).is_empty());
    let w = wall();
    let chat = Preferences::default();
    let c = Catalog::default();
    let p = b.plan(&c, &w, &chat, &all()).unwrap();
    assert_eq!(
        (
            p.report.added,
            p.report.repeated,
            p.report.unavailable,
            p.report.skipped
        ),
        (3, 2, 1, 2)
    );
    assert!(c.entries.is_empty());
    let entries = &p.catalog.entries;
    assert_eq!(entries[0].room.name, "示例房间");
    assert!(entries[0].pinned && entries[0].matches("slfj"));
    assert_eq!(entries[0].folder, 1);
    assert_eq!(entries[0].rule.play.quality, Some(400));
    assert_eq!(entries[1].rule.play.quality, Some(250));
    assert_eq!(entries[1].room.id, 21144080);
    assert!(entries[1].rule.start);
    assert_eq!(entries[1].rule.play.volume, Some(0));
    assert_eq!(entries[2].rule.play.quality, None);
    let again = b.plan(&p.catalog, &w, &chat, &all()).unwrap();
    assert_eq!(
        (
            again.report.added,
            again.report.groups,
            again.report.conflicts
        ),
        (0, 0, 0)
    );
    assert_eq!(again.catalog.unavailable.len(), 1);
    let exported = Backup::export(&again.catalog, &w, &chat, DEFAULT_SCOPES, 123).unwrap();
    let raw = std::str::from_utf8(&exported).unwrap();
    for forbidden in [
        "local-only",
        "private-id",
        "private-binding",
        "account",
        "auto_record",
        "url",
        "avatar",
        "history",
        "appearance",
    ] {
        assert!(!raw.contains(forbidden), "{forbidden}");
    }
    assert_eq!(
        Backup::read(&exported)
            .unwrap()
            .follows
            .unwrap()
            .people
            .len(),
        4
    );
}
#[test]
fn desktop_short_numbers_need_confirmation_and_can_never_duplicate_rooms() {
    let b = read(&json!({"format":DESKTOP,"version":1,"follows":{
        "rooms":["6","7734200","7","twitch:example"],
        "follow_folders":[{"id":"games","name":"赛事","type":"normal","rooms":["6"]}]}}))
    .unwrap();
    let c = Catalog::default();
    let w = wall();
    let prefs = Preferences::default();
    assert_eq!(b.verify_numbers(&c), vec![6, 7, 7734200]);
    let mut sel = all();
    let offline = b.plan(&c, &w, &prefs, &sel).unwrap();
    assert_eq!(
        (
            offline.report.added,
            offline.report.unresolved,
            offline.report.unavailable
        ),
        (0, 3, 1)
    );
    sel.verified
        .extend([(6, 7734200), (7734200, 7734200), (7, 0)]);
    let p = b.plan(&c, &w, &prefs, &sel).unwrap();
    assert_eq!(
        (p.report.added, p.report.unresolved, p.report.repeated),
        (1, 1, 1)
    );
    let e = &p.catalog.entries[0];
    assert_eq!((e.room.id, e.room.alias, e.folder), (7734200, 6, 1));
    assert_eq!(b.verify_numbers(&p.catalog), vec![7]);
    let later = b.plan(&p.catalog, &w, &prefs, &all()).unwrap();
    assert_eq!(
        (
            later.report.added,
            later.report.repeated,
            later.report.conflicts
        ),
        (0, 3, 0)
    );
}
#[test]
fn keep_local_order_and_overrides_until_each_difference_is_chosen() {
    let w = wall();
    let chat = Preferences::default();
    let mut c = Catalog::default();
    c.add(
        Room {
            platform: BILI.into(),
            name: "原房间".into(),
            id: 21144080,
            ..Default::default()
        },
        0,
    );
    c.entries[0].rule.play.volume = Some(95);
    c.entries[0].rule.play.quality = Some(150);
    c.set_note(0, "自己的备注");
    let b = read(&sample()).unwrap();
    let p = b.plan(&c, &w, &chat, &all()).unwrap();
    assert_eq!(p.report.conflicts, 1);
    assert_eq!(p.catalog.entries[0].rule, c.entries[0].rule);
    assert_eq!(p.catalog.entries[0].folder, 0);
    assert_eq!(p.catalog.entries[0].note, "自己的备注");
    let mut take = all();
    take.chosen.insert((21144080, 1));
    let p = b.plan(&c, &w, &chat, &take).unwrap();
    assert_eq!(p.catalog.entries[0].rule.play.volume, Some(0));
    assert_eq!(p.catalog.entries[0].rule.play.quality, Some(150));
    assert!(!p.catalog.entries[0].rule.start);
    assert_eq!(p.catalog.entries[0].note, "自己的备注");
}
#[test]
fn mobile_controls_scope_and_copies_do_not_multiply() {
    let mut w = wall();
    w.profile.prefs.light = true;
    let mut chat = Preferences::default();
    chat.filter.words = "word".into();
    let mut c = Catalog::default();
    c.add(
        Room {
            platform: BILI.into(),
            id: 1101,
            name: "房间".into(),
            avatar: "https://x?token=private".into(),
            ..Default::default()
        },
        0,
    );
    c.record(1101, 999);
    c.record(1101, 1000);
    let item = Combination::capture(&w, 0, "副本".into(), [true; 8]).unwrap();
    c.sets.save(item.clone()).unwrap();
    c.sets.save(item).unwrap();
    let bytes = Backup::export(&c, &w, &chat, [true; 6], 1200).unwrap();
    assert!(!std::str::from_utf8(&bytes).unwrap().contains("private"));
    let b = Backup::read(&bytes).unwrap();
    let mut base = Wall::default();
    let mut p = b
        .plan(
            &Catalog::default(),
            &base,
            &Preferences::default(),
            &Changes {
                scopes: DEFAULT_SCOPES,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(p.catalog.sets.entries.len(), 2);
    assert_eq!(p.catalog.history.recent.len(), 0);
    assert_eq!(p.catalog.entries[0].visits, 0);
    assert_eq!(p.chat.filter.words, "word");
    assert!(!p.light);
    base.layouts = p.layouts.clone();
    for _ in 0..2 {
        p = b.plan(&p.catalog, &base, &p.chat, &all()).unwrap();
        assert_eq!((p.report.added, p.report.sets, p.report.layouts), (0, 0, 0));
        assert_eq!(p.catalog.history.recent.len(), 1);
        assert_eq!(p.catalog.entries[0].visits, 2);
        assert!(p.light);
    }
    let mut bad: Value = serde_json::from_slice(&bytes).unwrap();
    bad["layouts"][0]["primary"]["grid"]["x"] = json!([0, 0, 2]);
    assert!(read(&bad).is_err());
    let mut bad: Value = serde_json::from_slice(&bytes).unwrap();
    bad["combinations"][0]["slots"] = json!([]);
    assert!(read(&bad).is_err());
}
#[test]
fn reject_unknown_versions_invalid_ranges_and_invalid_input() {
    for (key, value) in [
        ("version", json!(2)),
        ("version", json!(-1)),
        ("format", json!("other")),
        ("follows", json!(false)),
    ] {
        let mut bad = sample();
        bad[key] = value;
        assert!(read(&bad).is_err());
    }
    let mut bad = sample();
    bad["settings"]["streamer_defaults"]["55"]["volume"] = json!(130);
    assert!(read(&bad).is_err());
    let mut bad = sample();
    bad["follows"]["rooms"] = json!(["123/4"]);
    assert!(read(&bad).is_err());
    assert!(Backup::read(&vec![0; MAX_BYTES + 1]).is_err());
    assert!(Backup::read(b"{").is_err());
    assert!(Backup::export(
        &Catalog::default(),
        &wall(),
        &Preferences::default(),
        [false; 6],
        100
    )
    .is_err());
}
#[test]
fn failure_during_second_write_rolls_back_the_roster_and_preserves_active_wall() {
    use std::fs;
    let dir = std::env::temp_dir().join(format!("ddm-transfer-save-{}", std::process::id()));
    let c = Catalog::default();
    let w = wall();
    let chat = Preferences::default();
    catalog::save(&dir, &c).unwrap();
    let data = w.encode().unwrap();
    crate::snapshot::save(&dir, &data).unwrap();
    let mut plan = read(&sample())
        .unwrap()
        .plan(&c, &w, &chat, &all())
        .unwrap();
    plan.chat.filter.words = "imported".into();
    fs::create_dir(dir.join("chat-v1.tmp")).unwrap();
    assert!(transaction::commit(&dir, &plan, &w, &chat, [true; 6]).is_err());
    assert!(catalog::load(&dir).unwrap().entries.is_empty());
    assert_eq!(fs::read(dir.join("wall-v1.json")).unwrap(), data);
    fs::remove_dir(dir.join("chat-v1.tmp")).unwrap();
    transaction::commit(&dir, &plan, &w, &chat, [true; 6]).unwrap();
    assert_eq!(catalog::load(&dir).unwrap().entries.len(), 3);
    assert_eq!(Preferences::load(&dir).unwrap().filter.words, "imported");
    for n in ["chat-v1.json", "wall-v1.json", "follows-v1.json"] {
        fs::remove_file(dir.join(n)).unwrap();
    }
    fs::remove_dir(dir).unwrap();
}
