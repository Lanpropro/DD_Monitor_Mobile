//! Exercise the same JSON commands and disk format as the Flutter controller.
use super::*;
use std::{
    fs,
    sync::atomic::{AtomicUsize, Ordering},
};

struct Store(PathBuf);
impl Store {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ddmonitor-session-{}-{}-{}",
            std::process::id(),
            now(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        // Never reuse a directory left by another process.
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn session(&self) -> Session {
        Session::open(&json!({"dir":self.0})).unwrap()
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn room(id: usize, name: &str, live: bool) -> Value {
    json!(Room {
        platform: BILI.into(),
        id,
        name: name.into(),
        live: Some(live),
        ..Default::default()
    })
}

#[test]
fn initial_wall_and_fullscreen_gestures() {
    let store = Store::new();
    let mut s = store.session();
    let v = s.handle("open", &json!({})).unwrap();
    assert_eq!(v["layoutName"], "主画面 + 5 小环绕");
    let cells = v["cells"].as_array().unwrap();
    assert_eq!(cells.len(), 6);
    assert!(cells.iter().all(|c| c["id"].is_null()));
    assert!(cells[0]["rect"][2].as_f64() > cells[1]["rect"][2].as_f64());
    assert_eq!(v["bindings"][0][3], "Volume");
    assert_eq!(v["bindings"][1][3], "Brightness");
    assert_eq!(v["bindings"][1][4], "Volume");
    assert!(s
        .handle("gesture", &json!({"index":3,"full":true,"value":"Move"}))
        .is_err());
    s.handle("gesture", &json!({"index":3,"full":true,"value":"Volume"}))
        .unwrap();
    s.handle("prefs", &json!({"key":"timeout","value":10}))
        .unwrap();
    s.handle("flush", &json!({})).unwrap();
    let mut restored = store.session();
    let v = restored.handle("open", &json!({})).unwrap();
    assert_eq!(v["prefs"]["timeout"], 10);
    assert_eq!(v["bindings"][1][3], "Volume");
    let v = restored
        .handle("resetGesture", &json!({"full":true}))
        .unwrap();
    assert_eq!(v["bindings"][1][3], "Brightness");
    assert_eq!(v["bindings"][0][3], "Volume");
}

#[test]
fn floating_dock_keeps_tiles_and_video_outputs_fixed() {
    let store = Store::new();
    let mut s = Session::open(&json!({"dir":store.0,"seed":"offline"})).unwrap();
    s.handle("comments", &json!({"slot":0})).unwrap();
    for (w, h, aspect) in [(1280, 800, false), (800, 1280, false), (1280, 800, true)] {
        let viewport = |visible| json!({"w":w,"h":h,"scale":1.5,"visible":visible});
        s.handle("viewport", &viewport(true)).unwrap();
        if aspect {
            s.handle("custom", &json!({"kind":5})).unwrap();
        }
        let shown = s.handle("viewport", &viewport(true)).unwrap();
        let hidden = s.handle("viewport", &viewport(false)).unwrap();
        assert_eq!(shown["cells"], hidden["cells"]);
        let mut outputs = shown["outputs"].clone();
        assert_eq!(outputs.as_array().unwrap().len(), 2);
        assert!(outputs[0]["chatInset"].as_i64().unwrap() > 0);
        // The top toolbar only changes the selected video's comment inset.
        outputs[0]["chatInset"] = json!(0);
        assert_eq!(outputs, hidden["outputs"]);
        let restored = s.handle("viewport", &viewport(true)).unwrap();
        assert_eq!(restored["outputs"], shown["outputs"]);
        assert_eq!(restored["cells"], shown["cells"]);
    }
}

#[test]
fn floating_dock_keeps_divider_hit_area_fixed() {
    let store = Store::new();
    let mut s = store.session();
    s.handle("layout", &json!({"id":3})).unwrap();
    for visible in [true, false] {
        s.handle(
            "viewport",
            &json!({"w":1280,"h":800,"scale":1,"visible":visible}),
        )
        .unwrap();
        // 12.8 logical pixels below the divider is outside its 12 px hit area.
        assert!(s
            .handle("divider", &json!({"x":0.2,"y":0.516,"dx":0,"dy":0.15}))
            .is_err());
    }
}

#[test]
fn follows_search_sort_and_picker_have_distinct_scopes() {
    let store = Store::new();
    let mut s = store.session();
    s.handle("addGroup", &json!({"name":"测试分组"})).unwrap();
    assert!(s.handle("addGroup", &json!({"name":"测试分组"})).is_err());
    for (i, r) in [
        room(101, "Z", false),
        room(102, "A", true),
        room(103, "B", true),
    ]
    .into_iter()
    .enumerate()
    {
        s.handle("add", &json!({"room":r,"folder":if i==2 {0}else{1}}))
            .unwrap();
    }
    let v = s
        .handle("sort", &json!({"folder":1,"value":"Live"}))
        .unwrap();
    assert_eq!(v["filtered"], json!([2, 1, 0]));
    let v = s.handle("freeze", &json!({"folder":1})).unwrap();
    assert_eq!(v["catalog"]["folder_sort"]["测试分组"], "Custom");
    assert_eq!(v["filtered"], json!([2, 1, 0]));
    assert!(s.handle("reorder", &json!({"from":2,"to":0})).is_err());
    let v = s.handle("reorder", &json!({"from":0,"to":1})).unwrap();
    assert_eq!(v["filtered"], json!([2, 0, 1]));
    s.handle("note", &json!({"index":2,"value":"山野"}))
        .unwrap();
    s.handle("catalog", &json!({"key":"group","value":{"Folder":1}}))
        .unwrap();
    let v = s.handle("search", &json!({"value":"shanye"})).unwrap();
    assert_eq!(v["filtered"], json!([]));
    assert_eq!(v["pickerFiltered"], json!([2]));
    let v = s
        .handle("move", &json!({"indices":[2],"folder":1}))
        .unwrap();
    assert_eq!(v["filtered"], json!([2]));
    let v = s.handle("deleteGroup", &json!({"folder":1})).unwrap();
    assert_eq!(v["catalog"]["entries"][2]["folder"], 0);
    assert_eq!(v["catalog"]["entries"][2]["note"], "山野");
}

#[test]
fn placing_reuses_existing_slots_and_rejects_partial_batches() {
    let store = Store::new();
    let mut s = store.session();
    let first = room(101, "A", true);
    let second = room(102, "B", true);
    let third = room(103, "C", true);
    s.handle("place", &json!({"room":first,"slot":1})).unwrap();
    s.handle("page", &json!({"value":1})).unwrap();
    let v = s.handle("place", &json!({"room":first,"slot":2})).unwrap();
    assert_eq!(v["page"], 0);
    assert_eq!(v["selected"], 1);
    assert!(v["cells"][2]["id"].is_null());
    assert!(s
        .handle("place", &json!({"room":second,"slot":1,"confirm":false}))
        .is_err());
    for invalid in [
        json!({"rooms":[second,third],"slots":[2,2],"confirm":true}),
        json!({"rooms":[second,second],"slots":[2,3],"confirm":true}),
        json!({"rooms":[second,first],"slots":[2,3],"confirm":true}),
        json!({"rooms":[second,third],"slots":[2,1],"confirm":false}),
        json!({"rooms":[second,third],"slots":[2,99],"confirm":true}),
    ] {
        assert!(s.handle("batch", &invalid).is_err());
        let v = s.handle("open", &json!({})).unwrap();
        assert_eq!(v["cells"][1]["id"], 101);
        assert!(v["cells"][2]["id"].is_null());
    }
    let v = s
        .handle(
            "batch",
            &json!({"rooms":[second,third],"slots":[2,1],"confirm":true}),
        )
        .unwrap();
    assert_eq!(v["cells"][2]["id"], 102);
    assert_eq!(v["cells"][1]["id"], 103);
}

#[test]
fn per_slot_volume_and_combinations_survive_reopen() {
    let store = Store::new();
    let mut s = store.session();
    s.handle(
        "batch",
        &json!({"rooms":[room(101,"A",true),room(102,"B",true)],"slots":[0,1]}),
    )
    .unwrap();
    let v = s.handle("volume", &json!({"slot":1,"value":37})).unwrap();
    assert_eq!(v["cells"][0]["volume"], 100);
    assert_eq!(v["cells"][1]["volume"], 37);
    let v = s.handle("mute", &json!({"slot":1})).unwrap();
    assert_eq!(v["cells"][1]["volume"], 37);
    assert_eq!(v["cells"][1]["muted"], false);
    assert_eq!(v["cells"][0]["muted"], true);
    let args = json!({"name":"组合","fields":[true,true,true,true,true,true,false,false]});
    let v = s.handle("comboSave", &args).unwrap();
    let id = &v["combos"][0]["id"];
    assert!(s.handle("comboSave", &args).is_err());
    s.handle("flush", &json!({})).unwrap();
    let mut restored = store.session();
    let v = restored.handle("open", &json!({})).unwrap();
    assert_eq!(v["cells"][1]["id"], 102);
    assert_eq!(v["cells"][1]["volume"], 37);
    assert_eq!(v["combos"][0]["id"], *id);
    restored
        .handle(
            "place",
            &json!({"room":room(103,"C",true),"slot":1,"confirm":true}),
        )
        .unwrap();
    assert!(restored.handle("comboApply", &json!({"id":id})).is_err());
    let v = restored
        .handle("comboApply", &json!({"id":id,"confirm":true}))
        .unwrap();
    assert_eq!(v["cells"][1]["id"], 102);
    assert_eq!(v["cells"][1]["volume"], 37);
}

#[test]
fn import_requires_preview_and_persists_only_after_confirmation() {
    let src = Store::new();
    let dest = Store::new();
    let mut original = src.session();
    original
        .handle("addGroup", &json!({"name":"测试分组"}))
        .unwrap();
    original
        .handle("add", &json!({"room":room(101,"A",true),"folder":1}))
        .unwrap();
    original
        .handle("note", &json!({"index":0,"value":"原备注"}))
        .unwrap();
    original.handle("export", &json!({})).unwrap();
    let file = dest.0.join("transfer-in.tmp");
    fs::copy(src.0.join("transfer-out.tmp"), &file).unwrap();
    let mut staged = dest.session();
    assert!(staged.handle("import", &json!({})).is_err());
    let preview = staged.handle("previewImport", &json!({})).unwrap();
    assert_eq!(preview["counts"][0], 1);
    assert!(!file.exists());
    assert_eq!(
        staged.handle("open", &json!({})).unwrap()["catalog"]["entries"],
        json!([])
    );
    let request = json!({"scopes":preview["available"]});
    let result = staged.handle("import", &request).unwrap();
    assert_eq!(result["catalog"]["entries"][0]["note"], "原备注");
    assert!(staged.handle("import", &request).is_err());
    let restored = dest.session().handle("open", &json!({})).unwrap();
    assert_eq!(restored["catalog"]["groups"][1], "测试分组");
    assert_eq!(restored["catalog"]["entries"][0]["room"]["id"], 101);
    assert_eq!(restored["catalog"]["entries"][0]["folder"], 1);
    assert_eq!(restored["catalog"]["entries"][0]["note"], "原备注");
}

#[test]
fn rotation_exposes_only_current_presets_and_preserves_custom_boards() {
    let store = Store::new();
    let mut s = store.session();
    let landscape = json!({"w":1280,"h":800,"scale":1,"visible":true});
    let portrait = json!({"w":800,"h":1280,"scale":1,"visible":true});
    let original = s.handle("viewport", &landscape).unwrap();
    let rotated = s.handle("viewport", &portrait).unwrap();
    assert_eq!(rotated["portrait"], true);
    assert_eq!(
        rotated["layouts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["rects"].as_array().unwrap().len())
            .collect::<Vec<_>>(),
        [3, 5, 7]
    );
    assert_eq!(rotated["cells"][0]["rect"][2], 1.0);
    let restored = s.handle("viewport", &landscape).unwrap();
    assert_eq!(restored["preset"], original["preset"]);
    assert_eq!(restored["layouts"], original["layouts"]);
    for (kind, name, size) in [
        (3, "自定义九格", 9),
        (4, "自定义十六格", 16),
        (5, "等比十六格", 16),
    ] {
        let v = s.handle("custom", &json!({"kind":kind})).unwrap();
        assert_eq!(v["custom"], kind);
        assert_eq!(v["layoutName"], name);
        assert_eq!(v["cells"].as_array().unwrap().len(), size);
        if kind == 5 {
            let r = &v["cells"][0]["rect"];
            let width = r[2].as_f64().unwrap() * 1280.0 - 6.0;
            let height = r[3].as_f64().unwrap() * 800.0 - 6.0;
            assert!((width / height - 16.0 / 9.0).abs() < 0.001);
        }
    }
    assert!(s.handle("custom", &json!({"kind":6})).is_err());
    s.handle("place", &json!({"slot":0,"room":room(101,"A",true)}))
        .unwrap();
    let v = s
        .handle("snap", &json!({"slot":0,"area":[0,0,2,2]}))
        .unwrap();
    assert_eq!(v["cells"][0]["footprint"], json!([0, 0, 2, 2]));
    s.handle("viewport", &portrait).unwrap();
    let v = s.handle("viewport", &landscape).unwrap();
    assert_eq!(v["custom"], 5);
    assert_eq!(v["cells"][0]["id"], 101);
    assert_eq!(v["cells"][0]["footprint"], json!([0, 0, 2, 2]));
}

#[test]
fn refresh_notifies_once_and_respects_quiet_time_and_background() {
    let store = Store::new();
    let mut s = store.session();
    s.handle("add", &json!({"room":room(678,"测试",false),"folder":0}))
        .unwrap();
    s.handle(
        "rule",
        &json!({"index":0,"value":{"start":true,"end":true,"play":{}}}),
    )
    .unwrap();
    let mut refresh = |live: bool, fg: bool| {
        s.handle(
            "refreshRooms",
            &json!({"rooms":[room(678,"测试",live)],"hour":10,"foreground":fg}),
        )
        .unwrap()
    };
    assert_eq!(refresh(true, true)["notices"], json!(["测试 开播了"]));
    assert!(refresh(true, true)["notices"].is_null());
    assert!(refresh(false, false)["notices"].is_null());
    assert!(refresh(true, true)["notices"].is_null());
    s.handle(
        "settings",
        &json!({"value":{"quiet":true,"from":9,"to":11}}),
    )
    .unwrap();
    let v = s
        .handle(
            "refreshRooms",
            &json!({"rooms":[room(678,"测试",false)],"hour":10,"foreground":true}),
        )
        .unwrap();
    assert!(v["notices"].is_null());
}

#[test]
fn ratio_and_rename_round_trip_without_resetting_playback() {
    let store = Store::new();
    let mut s = store.session();
    s.handle("addGroup", &json!({"name":"分组甲"})).unwrap();
    s.handle("sort", &json!({"folder":1,"value":"Live"}))
        .unwrap();
    s.handle("renameGroup", &json!({"folder":1,"name":"分组乙"}))
        .unwrap();
    s.handle("layout", &json!({"id":3})).unwrap();
    let a = s
        .handle("place", &json!({"slot":0,"room":room(678,"一",true)}))
        .unwrap();
    let b = s
        .handle(
            "divider",
            &json!({"slot":0,"x":0.5,"y":0.2,"dx":0.15,"dy":0}),
        )
        .unwrap();
    assert_eq!(a["cells"][0]["generation"], b["cells"][0]["generation"]);
    assert_ne!(a["cells"][0]["rect"], b["cells"][0]["rect"]);
    let original = b["cells"][0]["rect"].clone();
    s.handle("copyLayout", &json!({"name":"左侧放大"})).unwrap();
    s.save().unwrap();
    let mut restored = store.session();
    let v = restored.handle("open", &json!({})).unwrap();
    assert_eq!(v["layoutName"], "左侧放大");
    assert_eq!(v["cells"][0]["rect"], original);
    assert_eq!(v["catalog"]["folder_sort"]["分组乙"], "Live");
    assert!(v["catalog"]["folder_sort"]["分组甲"].is_null());
    let old = v["cells"][0]["generation"].clone();
    let v = restored.handle("refresh", &json!({"slot":0})).unwrap();
    assert_ne!(v["cells"][0]["generation"], old);
    assert_eq!(
        restored
            .handle(
                "status",
                &json!({"id":678,"generation":old,"event":{"state":"frame"}})
            )
            .unwrap(),
        json!({})
    );
    restored.handle("locked", &json!({})).unwrap();
    let portrait = json!({"w":720,"h":1024,"scale":1,"visible":true});
    assert_eq!(
        restored.handle("viewport", &portrait).unwrap()["portrait"],
        false
    );
    assert_eq!(
        restored.handle("locked", &json!({})).unwrap()["portrait"],
        true
    );
}
