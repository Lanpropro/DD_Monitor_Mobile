use super::*;
use crate::layout::Rect;

fn rect(r: Rect) -> [f32; 4] {
    [r.x, r.y, r.w, r.h]
}
fn rects(rs: Vec<Rect>) -> Vec<[f32; 4]> {
    rs.into_iter().map(rect).collect()
}

impl Session {
    fn name(&self, id: usize) -> String {
        self.follows
            .viewing(id)
            .map(|r| r.name.clone())
            .unwrap_or_else(|| format!("房间 {id}"))
    }

    pub(super) fn filters(&self, value: &mut Value) {
        let f = &self.follows;
        value["filtered"] = json!(f.data.filtered(&f.query));
        value["pickerFiltered"] = json!(f
            .data
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.matches(&f.query))
            .map(|(i, _)| i)
            .collect::<Vec<_>>());
        value["query"] = json!(f.query);
        let mut frequent: Vec<_> = f
            .data
            .entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.visits > 0)
            .collect();
        frequent.sort_by(|(_, a), (_, b)| {
            b.score
                .displayed
                .total_cmp(&a.score.displayed)
                .then(b.visits.cmp(&a.visits))
        });
        value["frequent"] = json!(frequent.into_iter().map(|(i, _)| i).collect::<Vec<_>>());
    }

    pub(super) fn view(&self, include: bool) -> Value {
        let w = &self.wall;
        let h = w.content_height(self.height, self.visible);
        let cells=w.layouts.cells_in(w.preset,self.width,h).into_iter().enumerate().map(|(i,r)|{
            let mut item=json!({"slot":i,"rect":rect(r),"id":null,"footprint":w.layouts.footprint(w.preset,i)});
            if let Some(p)=w.slots[i]{
                let id=p.live.unwrap_or_default();
                let room=self.follows.viewing(id);
                let status=&w.status[p.room];
                let track=&w.audio.tracks[i];
                let offline=self.offline;
                let data=json!({"id":p.live,"name":self.name(id),"title":room.map_or("",|e|&e.title),"generation":p.refreshes,
                    "paused":p.paused,"muted":track.muted,"audible":w.audible(i),"volume":track.volume,"channel":track.channel,
                    "automatic":p.automatic,"quality":p.quality,"qualityLabel":if offline{"超清"}else{status.label()},"choices":status.choices,
                    "state":if offline{"frame"}else{status.state.as_str()},"hint":if offline{""}else{status.tile_hint(p.paused)},
                    "comments":p.comments,"zoom":p.zoom,"fit":p.fit,"aspect":status.aspect,
                    "uid":room.map_or(0,|e|e.uid),"started":room.map_or(0,|e|e.started),"audience":""});
                item.as_object_mut().unwrap().extend(data.as_object().unwrap().clone());
            }
            item
        }).collect::<Vec<_>>();
        let layouts=w.ordinary_layouts().into_iter().chain((0..w.layouts.len()).filter(|&id|!w.is_ordinary(id) &&
            w.layouts.compatible(id,w.rotation.portrait) && !Snap::ALL.iter().any(|k| w.layouts.find_snap(*k)==Some(id))))
            .map(|id|json!({"id":id,"name":w.layouts.name(id),"rects":rects(w.rectangles(id)),"group":if w.is_ordinary(id){"normal"}else{"saved"}})).collect::<Vec<_>>();
        let combos=self.follows.data.sets.entries.iter().map(|s|{
            let active=self.active==Some(s.id);
            let changed=active && Combination::capture(w,s.id,s.name.clone(),s.fields).as_ref().ok()!=Some(s);
            json!({"id":s.id,"name":s.name,"layout":s.grid.name,"rects":rects(s.grid.cells()),
                "rooms":s.slots.iter().map(|slot|slot.as_ref().map(|s|self.name(s.id))).collect::<Vec<_>>(),
                "fields":s.fields,"active":active,"changed":changed,"removed":s.removed(w).map(|p|p.live.map_or_else(||"不可用的直播间".into(),|i|self.name(i))).collect::<Vec<_>>()})
        }).collect::<Vec<_>>();
        let lost = if let Some(Overlay::Shrink(id)) = w.overlay {
            w.slots[w.rectangles(id).len()..]
                .iter()
                .flatten()
                .map(|p| {
                    p.live
                        .map_or_else(|| "不可用的直播间".into(), |id| self.name(id))
                })
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        let mut outputs = w.outputs(self.width, self.height, self.scale, self.visible);
        for o in &mut outputs {
            o["floating"] = json!(false);
        }
        let p = &w.profile.prefs;
        let custom = match w.layouts.snap(w.preset) {
            None => 0,
            Some(Snap::Nine) => 3,
            Some(Snap::Sixteen) => 4,
            Some(Snap::Aspect) => 5,
        };
        let mut audio = json!(w.audio);
        audio["solo"] = json!(w.audio.solo);
        let mut value = json!({"page":w.page as u8,"dock":w.dock as u8,"drawer":w.drawer_open(),"selected":w.selected,
            "fullscreen":w.fullscreen,"layoutName":w.layouts.name(w.preset),"portrait":w.rotation.portrait,"preset":w.preset,
            "custom":custom,"layouts":layouts,"combos":combos,"lost":lost,"paired":w.layouts.pair(w.preset).is_some(),
            "prefs":{"light":p.light,"labels":p.labels,"reverse":p.reverse,"timeout":p.timeout,"reduced":p.reduced,
            "auto_picture":p.auto_picture,"order":p.order,"shown":p.shown,"limits":p.limits},"autoHide":w.auto_hide,
            "grace":w.rotation.grace,"locked":w.rotation.locked,"policy":w.policy,"audio":audio,
            "bindings":json!(w.bindings)["modes"],"chat":self.chat,"cells":cells,"outputs":outputs,
            "picture":w.picture_target().unwrap_or_default(),"pending":w.rotation.pending()>0});
        if include {
            value["catalog"] = json!(self.follows.data);
            value["monitoring"] = json!(self.follows.data.monitoring());
            value["skip"] = json!(self.monitor.skip);
        }
        value
    }
}
