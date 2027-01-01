//! Anonymous Windows playback. Only fixed public API paths and public image URLs
//! reach curl. Signed video URLs are returned in memory to the player.
use crate::{catalog::Room, following::BILI};
use serde_json::{json, Value};
use std::{
    os::windows::process::CommandExt,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

pub(super) const PLAYER_UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36";
type Result<T> = std::result::Result<T, &'static str>;

fn download(url: &str) -> Result<Vec<u8>> {
    let curl =
        PathBuf::from(std::env::var_os("SystemRoot").ok_or("error")?).join("System32/curl.exe");
    // Ignore user curl configuration, never follow redirects or read site credentials.
    let output = Command::new(curl)
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .args(["-q", "--silent", "--globoff", "--proto", "=https"])
        .args([
            "--connect-timeout",
            "6",
            "--max-time",
            "12",
            "--max-filesize",
            "2097152",
        ])
        .args([
            "--user-agent",
            PLAYER_UA,
            "--referer",
            "https://live.bilibili.com/",
        ])
        .args(["--write-out", "%{http_code}", "--url", url])
        .output()
        .map_err(|_| "error")?;
    let mut data = output.stdout;
    if !output.status.success() || data.len() < 3 {
        return Err("error");
    }
    let end = data.len() - 3;
    match &data[end..] {
        b"200" => {
            data.truncate(end);
            Ok(data)
        }
        b"401" | b"403" | b"412" | b"429" => Err("denied"),
        _ => Err("error"),
    }
}

fn request(path: &str) -> Result<Value> {
    let bytes = download(&format!("https://api.live.bilibili.com{path}"))?;
    let mut response: Value = serde_json::from_slice(&bytes).map_err(|_| "error")?;
    match response["code"].as_i64() {
        Some(0) if response["data"].is_object() => Ok(response["data"].take()),
        Some(-101 | -403 | -412 | -352) => Err("denied"),
        _ => Err("error"),
    }
}

fn public_image(url: &str) -> Option<String> {
    if url.len() > 1024 {
        return None;
    }
    let clean = url.split(['?', '#']).next()?;
    let path = clean
        .strip_prefix("https:")
        .or_else(|| clean.strip_prefix("http:"))
        .unwrap_or(clean)
        .strip_prefix("//")?;
    let (host, file) = path.split_once("/bfs/")?;
    let index = host.strip_prefix('i')?.strip_suffix(".hdslb.com")?;
    let (name, ext) = file.rsplit_once('.')?;
    if index.is_empty()
        || !index.bytes().all(|c| c.is_ascii_digit())
        || name.is_empty()
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"/_-".contains(&c))
        || !matches!(
            ext.to_ascii_lowercase().as_str(),
            "jpg" | "jpeg" | "png" | "webp" | "gif" | "avif"
        )
    {
        return None;
    }
    Some(format!("https://{path}"))
}

pub(super) fn cover(url: &str) -> Option<Vec<u8>> {
    let source = public_image(url)?;
    let size = if source.contains("/bfs/face/") {
        "120w_120h"
    } else {
        "480w_270h"
    };
    download(&format!("{source}@{size}_1c.jpg")).ok()
}

fn metadata(ids: &[usize], key: &str, r: &Value, updated: u64) -> Option<Room> {
    let id = r["room_id"].as_u64()? as usize;
    let alias = r["short_id"].as_u64().unwrap_or(0) as usize;
    if key != id.to_string() || !(ids.contains(&id) || ids.contains(&alias)) {
        return None;
    }
    let room = Room {
        platform: BILI.into(),
        id,
        alias,
        uid: r["uid"].as_u64()? as usize,
        name: r["uname"].as_str()?.trim().into(),
        title: r["title"].as_str().unwrap_or_default().into(),
        cover: ["cover_from_user", "cover", "keyframe"]
            .iter()
            .find_map(|field| public_image(r[*field].as_str()?))
            .unwrap_or_default(),
        live: match r["live_status"].as_i64() {
            Some(1) => Some(true),
            Some(0 | 2) => Some(false),
            _ => None,
        },
        updated,
        ..Room::default()
    };
    (room.valid() && room.uid > 0).then_some(room)
}

fn records(ids: &[usize]) -> Result<Vec<Room>> {
    if !(1..=50).contains(&ids.len()) || ids.iter().any(|id| !(1..=999_999_999_999).contains(id)) {
        return Err("error");
    }
    let mut path =
        String::from("/xlive/web-room/v1/index/getRoomBaseInfo?req_biz=web_room_componet");
    for id in ids {
        path.push_str(&format!("&room_ids={id}"));
    }
    let base = request(&path)?;
    let rows = base["by_room_ids"].as_object().ok_or("error")?;
    let updated = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let mut rooms: Vec<_> = rows
        .iter()
        .filter_map(|(key, r)| metadata(ids, key, r, updated))
        .collect();
    // This endpoint provides the avatar and numeric start time. Missing optional
    // information must not discard a usable room or invalidate the other rows.
    if !rooms.is_empty() {
        let mut path = String::from("/room/v1/Room/get_status_info_by_uids?");
        for room in &rooms {
            path.push_str(&format!("uids%5B%5D={}&", room.uid));
        }
        if let Ok(users) = request(path.trim_end_matches('&')) {
            for room in &mut rooms {
                let u = &users[room.uid.to_string()];
                if u["room_id"] == room.id && u["uid"] == room.uid {
                    room.avatar = u["face"]
                        .as_str()
                        .and_then(public_image)
                        .unwrap_or_default();
                    if room.live == Some(true) {
                        room.started = u["live_time"].as_u64().unwrap_or(0);
                    }
                }
            }
        }
    }
    Ok(rooms)
}

pub(super) fn room(id: usize) -> Result<Room> {
    let mut rows = records(&[id])?;
    if rows.len() != 1 {
        return Err("unavailable");
    }
    rows.pop().ok_or("unavailable")
}

pub(super) fn audience(room: u64, uid: u64) -> Result<Value> {
    if !(1..=999_999_999_999).contains(&room) || uid == 0 || uid > i64::MAX as u64 {
        return Err("error");
    }
    let data = request(&format!(
        "/xlive/general-interface/v1/rank/getOnlineGoldRank?ruid={uid}&roomId={room}&page=1&pageSize=1"
    ))?;
    audience_result(room, uid, &data)
}

// Only the aggregate is public UI state. Never forward rank entries or ownInfo.
fn audience_result(room: u64, uid: u64, data: &Value) -> Result<Value> {
    let count = match &data["onlineNum"] {
        Value::String(s) if s.bytes().all(|b| b.is_ascii_digit()) => s.parse::<i64>().ok(),
        n => n.as_i64(),
    }
    .filter(|n| *n >= 0)
    .ok_or("unavailable")?;
    let text = data["onlineNumText"]
        .as_str()
        .filter(|s| {
            let number = s.strip_suffix('+').unwrap_or(s);
            let number = number.strip_suffix(['万', '亿']).unwrap_or(number);
            let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
            s.chars().count() <= 16
                && match number.split_once('.') {
                    Some((a, b)) => digits(a) && digits(b),
                    None => digits(number),
                }
        })
        .map_or_else(|| count.to_string(), str::to_owned);
    Ok(json!({"room":room,"uid":uid,"onlineNum":count,"onlineNumText":text}))
}

pub(super) fn batch(ids: &[usize]) -> Result<Value> {
    Ok(Value::Object(
        records(ids)?
            .into_iter()
            .filter(|r| ids.contains(&r.id))
            .map(|r| (r.id.to_string(), json!(r)))
            .collect(),
    ))
}

pub(super) struct Source {
    pub urls: Vec<String>,
    pub current: usize,
    pub qualities: Value,
}

fn stream_url(cdn: &Value, base: &str) -> Option<String> {
    let host = cdn["host"].as_str()?.strip_prefix("https://")?;
    if !host.ends_with(".bilivideo.com")
        || !host
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
        || !base.starts_with('/')
    {
        return None;
    }
    let extra = cdn["extra"].as_str().unwrap_or_default();
    let url = format!("https://{host}{base}{extra}");
    (!url.chars().any(|c| c.is_whitespace() || c.is_control())).then_some(url)
}

fn items(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn qualities(play: &Value, codec: &Value, current: usize) -> Value {
    let mut choices = json!({});
    choices[current.to_string()] = json!(format!("QN {current}"));
    for label in items(&play["g_qn_desc"]) {
        let qn = label["qn"].as_u64().unwrap_or(0) as usize;
        let accepted = qn == current || items(&codec["accept_qn"]).contains(&label["qn"]);
        if qn > 0 && accepted && label["desc"].as_str().is_some_and(|s| !s.is_empty()) {
            choices[qn.to_string()] = label["desc"].clone();
        }
    }
    choices
}

fn select(play: &Value) -> Result<Source> {
    let mut source = Source {
        urls: vec![],
        current: 0,
        qualities: Value::Null,
    };
    // Keep fallback CDNs on the same actual quality so users always see the right label.
    for protocol in ["http_stream", "http_hls"] {
        let codecs = items(&play["stream"])
            .iter()
            .filter(|s| s["protocol_name"] == protocol)
            .flat_map(|s| items(&s["format"]))
            .filter(|f| protocol == "http_hls" || f["format_name"] == "flv")
            .flat_map(|f| items(&f["codec"]))
            .filter(|c| c["codec_name"] == "avc");
        for codec in codecs {
            let current = codec["current_qn"].as_u64().unwrap_or(0) as usize;
            if current == 0 || (source.current != 0 && current != source.current) {
                continue;
            }
            let base = codec["base_url"].as_str().unwrap_or_default();
            for url in items(&codec["url_info"])
                .iter()
                .filter_map(|cdn| stream_url(cdn, base))
            {
                if !source.urls.contains(&url) {
                    source.urls.push(url);
                }
            }
            if source.current == 0 && !source.urls.is_empty() {
                source.current = current;
                source.qualities = qualities(play, codec, current);
            }
        }
    }
    if source.urls.is_empty() {
        return Err("unavailable");
    }
    Ok(source)
}

pub(super) fn resolve(id: usize, qn: usize) -> Result<Source> {
    if !(1..=999_999_999_999).contains(&id) {
        return Err("error");
    }
    let data = request(&format!("/xlive/web-room/v2/index/getRoomPlayInfo?room_id={id}&protocol=0%2C1&format=0%2C2&codec=0&qn={qn}&platform=web&ptype=8"))?;
    if data["room_id"] != id && data["short_id"] != id {
        return Err("error");
    }
    match data["live_status"].as_i64() {
        Some(1) => select(&data["playurl_info"]["playurl"]),
        Some(0 | 2) => Err("waiting"),
        _ => Err("error"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_distinguishes_alias_live_and_rerun() {
        let row = json!({"room_id":87,"short_id":6,"uid":26,"uname":" test ","live_status":2,
            "cover":"http://i0.hdslb.com/bfs/live/a.jpg?token=unused"});
        let r = metadata(&[6], "87", &row, 3).unwrap();
        assert_eq!((r.id, r.alias, r.live, r.updated), (87, 6, Some(false), 3));
        assert_eq!(r.cover, "https://i0.hdslb.com/bfs/live/a.jpg");
        assert!(metadata(&[78], "87", &row, 3).is_none());
        assert!(metadata(&[87], "88", &row, 3).is_none());
        assert!(public_image("https://i0.hdslb.com@other.test/bfs/a.jpg").is_none());
        assert!(public_image("https://i0.hdslb.com/bfs/../img.jpg").is_none());
    }

    #[test]
    fn audience_returns_only_verified_counts_and_request_identity() {
        let data = json!({"onlineNum":12345,"onlineNumText":"1.2万+",
            "uid":50,"room":123,"OnlineRankItem":[{}],"ownInfo":{}});
        assert_eq!(
            audience_result(87, 26, &data).unwrap(),
            json!({"room":87,"uid":26,"onlineNum":12345,"onlineNumText":"1.2万+"})
        );
        let zero =
            audience_result(87, 26, &json!({"onlineNum":"0","onlineNumText":"invalid"})).unwrap();
        assert_eq!(zero["onlineNum"], 0);
        assert_eq!(zero["onlineNumText"], "0");
        for invalid in [Value::Null, json!(-1), json!(1.5), json!("2+")] {
            assert!(audience_result(
                87,
                26,
                &json!({"onlineNum":invalid,"online":999,"watched_show":{}})
            )
            .is_err());
        }
        assert!(audience(0, 26).is_err());
        assert!(audience(87, 0).is_err());
    }

    #[test]
    fn avc_flv_precedes_hls_and_uses_channel_quality() {
        let stream = |protocol: &str, format: &str, current: usize, base: &str| {
            json!({
                "protocol_name":protocol,"format":[{"format_name":format,"codec":[{
                    "codec_name":"avc","current_qn":current,"accept_qn":[150],
                    "base_url":base,"url_info":[{"host":"https://live.bilivideo.com"},
                        {"host":"http://live.bilivideo.com"},{"host":"https://live.bilivideo.com"}]
                }]}]
            })
        };
        let play = json!({"stream":[stream("http_hls","fmp4",250,"/alt"),
            stream("http_hls","fmp4",400,"/different"),
            stream("http_stream","flv",250,"/preferred")],
            "g_qn_desc":[{"qn":250,"desc":"超清"},{"qn":150,"desc":"高清"},{"qn":400,"desc":"蓝光"}]});
        let s = select(&play).unwrap();
        assert_eq!(
            s.urls,
            [
                "https://live.bilivideo.com/preferred",
                "https://live.bilivideo.com/alt"
            ]
        );
        assert_eq!(s.current, 250);
        assert_eq!(s.qualities, json!({"250":"超清","150":"高清"}));
    }

    #[test]
    fn invalid_sources_fail_without_network() {
        assert!(stream_url(
            &json!({"host":"https://fake.bilivideo.com@other.test"}),
            "/a"
        )
        .is_none());
        assert!(stream_url(&json!({"host":"https://a.bilivideo.com"}), "/a\nx").is_none());
        assert!(matches!(select(&json!({"stream":[]})), Err("unavailable")));
        assert!(matches!(resolve(0, 250), Err("error")));
        assert!(batch(&[2; 51]).is_err());
    }
}
