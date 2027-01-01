package io.github.lanpropro.ddmonitor.gpui;

import java.io.File;
import java.io.IOException;
import java.nio.file.Files;
import java.util.Arrays;
import org.json.JSONArray;
import org.json.JSONObject;

// Standalone JVM regression checks. Use Android's org.json implementation ahead of android.jar.
// Optionally pass public room IDs as arguments to check the anonymous API and image CDN.
public final class BiliCatalogTest {
    private static void check(boolean condition, String message) {
        if (!condition) throw new AssertionError(message);
    }

    private static void reject(long room, JSONObject init, JSONObject detail) throws Exception {
        try {
            BiliCatalog.metadata(room, init, detail);
            throw new AssertionError("accepted inconsistent identity");
        } catch (IOException expected) {}
    }

    private static JSONObject stream(boolean hls, String host, String codec, int qn) throws Exception {
        JSONObject track = new JSONObject().put("codec_name",codec)
            .put("base_url","/stream").put("current_qn",qn)
            .put("url_info",new JSONArray().put(new JSONObject().put("host",host)));
        JSONObject format = new JSONObject().put("format_name",hls ? "fmp4" : "flv")
            .put("codec",new JSONArray().put(track));
        return new JSONObject().put("protocol_name",hls ? "http_hls" : "http_stream")
            .put("format",new JSONArray().put(format));
    }

    private static void shares() throws Exception {
        check(BiliShare.shortUrl("ABcd123").toString().equals("https://b23.tv/ABcd123"),"preserve share case");
        for(String bad:new String[]{"", "foo?token=abc", "../wrong", "a/b", "a#b", "a%2Fb", "example.org"})
            try { BiliShare.shortUrl(bad); throw new AssertionError("unsafe share"); }
            catch(IOException expected) {}
        for(String ok:new String[]{"https://live.bilibili.com/55?track=1","http://live.bilibili.com/blanc/55/",
                "//m.live.bilibili.com/h5/55#abc","https://m.bilibili.com/live/55?source=web"})
            check(BiliShare.roomId(ok)==55,"live share redirect");
        for(String bad:new String[]{null,"","https://b23.tv/abc","https://www.bilibili.com/video/55",
                "https://live.bilibili.com@other.test/55","https://u@live.bilibili.com/55",
                "https://live.bilibili.com:8888/55","https://live.bilibili.com.invalid/55",
                "file://live.bilibili.com/55","https://live.bilibili.com/55/sub",
                "https://live.bilibili.com/%35%35","https://live.bilibili.com/1234567890123",
                "https://live.bilibili.com/0","https://example.org/?url=https://live.bilibili.com/55"})
            check(BiliShare.roomId(bad)==0,"must not follow arbitrary redirect");
        System.out.println("pass Bilibili share allowlist, one redirect, no arbitrary URL");
    }

    private static void fallback() throws Exception {
        JSONObject hls = stream(true,"https://a.example.test","avc",250);
        JSONObject flv = stream(false,"https://b.example.test","avc",150);
        JSONObject both = new JSONObject().put("stream",new JSONArray().put(flv).put(hls));
        for (int count : new int[]{1,2,3,4,9,16}) {
            boolean prefer = BiliSource.preferProgressive(count);
            check(BiliSource.select(both,prefer).hls == (count < 4), "initial transport for "+count);
        }
        check(BiliSource.select(both,false).hls, "default HLS unchanged");
        BiliSource other = BiliSource.select(both,true);
        check(!other.hls && other.current == 150 && other.qualities.has("150") && !other.qualities.has("250"),
            "use FLV's actual quality after repeated live-window errors");
        for (JSONObject rejected : new JSONObject[]{stream(false,"http://b.example.test","avc",250),
                stream(false,"https://b.example.test","hevc",250)}) {
            both.put("stream",new JSONArray().put(rejected).put(hls));
            check(BiliSource.select(both,true).hls, "no cleartext or unsupported codec");
        }
        both.put("stream",new JSONArray().put(flv));
        check(!BiliSource.select(both,false).hls,"FLV-only stream");
        System.out.println("pass T01 bounded alternate transport and actual quality");
    }

    private static void metadata() throws Exception {
        JSONObject init = new JSONObject().put("room_id", 2001).put("short_id", 5).put("uid", 9876543210L);
        JSONObject detail = new JSONObject(init.toString()).put("uname", "主播").put("title", "标题")
            .put("live_status", 1).put("live_time", 1234)
            .put("face", "http://i0.hdslb.com/bfs/face/abc.jpg?x=123")
            .put("cover_from_user", "//i1.hdslb.com/bfs/live/new_room_cover/img.png#hash")
            .put("keyframe", "https://i2.hdslb.com/bfs/live-key-frame/x.jpg");
        JSONObject room = BiliCatalog.metadata(5, init, detail);
        check(room.getString("platform").equals("bilibili") && room.getLong("id") == 2001
                && room.getLong("alias") == 5 && room.getLong("uid") == 9876543210L, "canonical ID");
        check(room.getString("name").equals("主播") && room.getString("title").equals("标题"), "display");
        check(room.getBoolean("live") && room.getLong("started") == 1234 && room.getLong("updated") > 0,
            "live times");
        check(room.getString("avatar").equals("https://i0.hdslb.com/bfs/face/abc.jpg")
                && room.getString("cover").equals("https://i1.hdslb.com/bfs/live/new_room_cover/img.png"),
            "public image references");
        detail.remove("cover_from_user");
        for (int status : new int[]{0, 2, 3, -1}) {
            detail.put("live_status", status);
            JSONObject refreshed = BiliCatalog.metadata(2001, init, detail);
            check(refreshed.getLong("started") == 0 && refreshed.getString("cover").equals(detail.getString("keyframe")),
                "non-live state");
            check(status == 0 || status == 2 ? !refreshed.getBoolean("live") : refreshed.isNull("live"),
                "offline vs unknown");
        }
        detail.put("live_status", 1.2);
        check(BiliCatalog.metadata(5, init, detail).isNull("live"), "malformed status");
        detail.remove("live_status");
        check(BiliCatalog.metadata(5, init, detail).isNull("live"), "missing status");
        reject(7, init, detail);
        reject(5, init, new JSONObject(detail.toString()).put("uid", 42));
        reject(5, init, new JSONObject(detail.toString()).put("room_id", 99));
        reject(5, init, new JSONObject(detail.toString()).put("uname", JSONObject.NULL));
        System.out.println("pass room identity, labels, timestamps, unknown state and conflicts");
    }

    private static void batchRows() throws Exception {
        JSONObject good = new JSONObject().put("room_id", 100).put("uid", 9876543210L)
            .put("short_id", 7).put("uname", "主播").put("live_status", 1)
            .put("cover", "https://i1.hdslb.com/bfs/live/a.jpg").put("live_time", "2026-01-01 08:00:00");
        JSONObject rows = new JSONObject().put("100", good).put("101", good)
            .put("102", new JSONObject().put("room_id", 102).put("uid", 123));
        JSONArray keys = new JSONArray().put(7).put(100).put(101).put(102);
        JSONObject identities = BiliCatalog.identities(keys,rows);
        check(identities.length() == 2 && identities.getLong("7") == 100 && identities.getLong("100") == 100,
            "S01 alias and canonical identity, no missing or malformed rooms");
        JSONObject ambiguous = new JSONObject(rows.toString())
            .put("105",new JSONObject(good.toString()).put("room_id",105));
        check(BiliCatalog.identities(keys,ambiguous).getLong("7") == 0,"S01 ambiguous alias");
        JSONArray ids = new JSONArray().put(100).put(101).put(102).put(103);
        JSONObject result = BiliCatalog.batchResult(ids, rows);
        check(result.length() == 1, "missing, mismatched and malformed rows isolated");
        JSONObject room = result.getJSONObject("100");
        check(room.getLong("started") == 1767225600L && room.getLong("alias") == 7, "UTC+8 start and alias");
        check(room.getString("cover").equals(good.getString("cover")) && room.getString("avatar").isEmpty(),
            "status does not require face");
        good.put("live_time", "0000-00-00 00:00:00");
        check(BiliCatalog.started(good) == 0, "invalid date");
        System.out.println("pass room batch identity, partial updates and UTC+8 timestamps");
    }

    private static void audience() throws Exception {
        JSONObject data = new JSONObject().put("onlineNum", 12345).put("onlineNumText", "1.2万+")
            .put("room", 123).put("uid", 50).put("OnlineRankItem", new JSONArray()).put("ownInfo", new JSONObject());
        JSONObject result = BiliCatalog.audienceResult(87, 26, data);
        check(result.length() == 4 && result.getLong("room") == 87 && result.getLong("uid") == 26
            && result.getLong("onlineNum") == 12345 && result.getString("onlineNumText").equals("1.2万+"),
            "only audience count and request identity");
        result = BiliCatalog.audienceResult(87, 26, data.put("onlineNum", "0").put("onlineNumText", "invalid"));
        check(result.getLong("onlineNum") == 0 && result.getString("onlineNumText").equals("0"), "zero count");
        for (Object invalid : new Object[]{JSONObject.NULL, -1, 1.5, "2+"}) {
            try {
                BiliCatalog.audienceResult(87, 26, data.put("onlineNum", invalid).put("online", 999));
                throw new AssertionError("accepted invalid count or popularity");
            } catch (IOException expected) {}
        }
        System.out.println("pass audience count and rank filtering");
    }

    private static void thumbnails() throws Exception {
        check(BiliCatalog.fitsThumbnail(470, 264, 480, 270), "rounded public preview");
        check(BiliCatalog.fitsThumbnail(120, 120, 120, 120), "exact avatar");
        check(BiliCatalog.fitsThumbnail(72, 72, 120, 120), "smaller avatar");
        check(!BiliCatalog.fitsThumbnail(481, 270, 480, 270), "too wide");
        check(!BiliCatalog.fitsThumbnail(470, 271, 480, 270), "too tall");
        check(!BiliCatalog.fitsThumbnail(100, 110, 480, 270), "wrong aspect");
        check(!BiliCatalog.fitsThumbnail(0, 0, 480, 270), "empty thumbnail");
        for (String url : new String[]{null, "", "file:///x", "https://i0.hdslb.com.evil.test/bfs/x.jpg",
                "https://i0.hdslb.com/bfs/../x.png", "https://i0.hdslb.com/bfs/not-an-image",
                "https://i0.hdslb.com@evil.test/bfs/x.jpg", "https://i0.hdslb.com:443/bfs/y.jpg"}) {
            check(BiliCatalog.publicImage(url).isEmpty(), "URL filter");
        }
        byte[] bytes = BiliCatalog.bgra(new int[]{0xff112233, 0x44556677});
        check(Arrays.equals(bytes, new byte[]{0x33,0x22,0x11,-1,0x77,0x66,0x55,0x44}), "BGRA packing");
        File dir = Files.createTempDirectory("cover-cache").toFile();
        File image = new File(dir, "sample.bgra");
        File old = new File(dir, "old.bgra");
        try {
            try (java.io.RandomAccessFile stale = new java.io.RandomAccessFile(old, "rw")) {
                stale.setLength(32L * 1024 * 1024);
            }
            old.setLastModified(1000L);
            BiliCatalog.save(image, bytes);
            check(!old.exists() && Arrays.equals(bytes, Files.readAllBytes(image.toPath())), "bounded cache");
            BiliCatalog.save(image, new byte[]{4});
            check(image.length() == 1 && dir.list().length == 1, "replace without partial files");
        } finally {
            old.delete();
            image.delete();
            dir.delete();
        }
        System.out.println("pass image filtering, BGRA bytes, eviction and atomic replacement");
    }

    public static void main(String[] args) throws Exception {
        if (BiliSource.live(0) || !BiliSource.live(1) || BiliSource.live(2)) throw new AssertionError();
        try {
            BiliSource.live(9);
            throw new AssertionError("unknown state treated as offline");
        } catch (java.io.IOException expected) {}
        metadata();
        thumbnails();
        batchRows();
        audience();
        fallback();
        shares();
        if(args.length>1 && args[0].equals("--watch")) {
            for(int i=1; i<args.length; i++) {
                long id=Long.parseLong(args[i]);
                JSONObject room=BiliCatalog.lookup(id);
                long canonical=room.getLong("id");
                BiliSource source=BiliSource.resolve(canonical,250,i>1);
                if(source==null) {
                    System.out.println("public room="+id+" off air");
                    continue;
                }
                check(source.current>0 && source.qualities.has(String.valueOf(source.current)),"actual quality");
                check(!source.urls.isEmpty() && source.urls.stream().allMatch(u->u.startsWith("https://")),"secure transport");
                System.out.println("public room="+id+" canonical="+canonical+" qn="+source.current+" choices="+
                    source.qualities.length()+" transport="+(source.hls?"HLS":"FLV")+" routes="+source.urls.size());
            }
            return;
        }
        if (args.length > 1 && args[0].equals("--batch")) {
            JSONArray ids = new JSONArray();
            for (int i = 1; i < args.length; i++) ids.put(Long.parseLong(args[i]));
            JSONObject result = BiliCatalog.batch(ids);
            check(result.length() == ids.length(), "public batch");
            System.out.println("pass public room batch " + result.length());
            return;
        }
        for (String arg : args) {
            JSONObject room = BiliCatalog.lookup(Long.parseLong(arg));
            System.out.println("public room=" + arg + " id=" + room.getLong("id") + " live=" + room.get("live"));
            for (String key : new String[]{"cover", "avatar"}) {
                String url = room.getString(key);
                if (url.isEmpty()) continue;
                byte[] image = BiliSource.download(url + (key.equals("cover") ? "@480w_270h_1c.jpg" : "@120w_120h_1c.jpg"));
                check(image.length > 2 && image[0] == -1 && image[1] == -40, "CDN thumbnail");
                java.awt.image.BufferedImage jpeg = javax.imageio.ImageIO.read(new java.io.ByteArrayInputStream(image));
                boolean cover = key.equals("cover");
                check(BiliCatalog.fitsThumbnail(jpeg.getWidth(), jpeg.getHeight(), cover ? 480 : 120, cover ? 270 : 120),
                    "CDN thumbnail dimensions");
                System.out.println("pass " + key + " " + jpeg.getWidth() + "x" + jpeg.getHeight());
            }
        }
    }
}
