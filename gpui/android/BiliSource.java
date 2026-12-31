package io.github.lanpropro.ddmonitor.gpui;

import java.net.URLEncoder;
import org.json.JSONArray;
import org.json.JSONObject;
import java.io.InputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.net.URL;
import java.util.ArrayList;
import java.util.List;
import javax.net.ssl.HttpsURLConnection;

// Public rooms only. Signed CDN URLs stay in memory and never enter UI events.
final class BiliSource {
    static final String PLAYER_UA = "Mozilla/5.0 BiliDroid/6.25.0 (bbcallen@gmail.com) os/android model/MuMu "
        + "mobi_app/android build/6250300 channel/bili innerVer/6250300 osVer/6.0.1 network/2";

    final List<String> urls = new ArrayList<>();
    final JSONObject qualities = new JSONObject();
    boolean hls;
    int current;

    static byte[] download(String address) throws IOException {
        HttpsURLConnection c = (HttpsURLConnection) new URL(address).openConnection();
        c.setInstanceFollowRedirects(false);
        c.setConnectTimeout(10000);
        c.setReadTimeout(12000);
        c.setRequestProperty("User-Agent","Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36");
        c.setRequestProperty("Referer","https://live.bilibili.com/");
        try {
            int code = c.getResponseCode();
            if (code == 401 || code == 403) throw new SecurityException();
            if (code != 200) throw new IOException("HTTP " + code);
            try (InputStream in = c.getInputStream(); ByteArrayOutputStream bytes = new ByteArrayOutputStream()) {
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) != -1) {
                    if (Thread.currentThread().isInterrupted() || bytes.size() + n > 2097152) throw new IOException();
                    bytes.write(buf, 0, n);
                }
                return bytes.toByteArray();
            }
        } finally {
            c.disconnect();
        }
    }

    static JSONObject request(String path) throws Exception {
        byte[] bytes = download("https://api.live.bilibili.com" + path);
        JSONObject response = new JSONObject(new String(bytes, java.nio.charset.StandardCharsets.UTF_8));
        int code = response.getInt("code");
        if (code == -101 || code == -403) throw new SecurityException();
        if (code != 0) throw new IOException("Live API");
        return response.getJSONObject("data");
    }

    static boolean live(int status) throws IOException {
        if (status == 0 || status == 2) return false;
        if (status != 1) throw new IOException("Unknown live state");
        return true;
    }

    static final class NoSource extends IOException {}

    // Concurrent HLS starts can exhaust the live window before all four decoders render.
    static boolean preferProgressive(int outputs) {
        return outputs >= 4;
    }

    static BiliSource resolve(long room, int qn, boolean preferProgressive) throws Exception {
        JSONObject info = request("/room/v1/Room/room_init?id=" + room);
        if (!live(info.getInt("live_status"))) return null;
        long id = info.getLong("room_id");
        String path = "/xlive/app-room/v2/index/getRoomPlayInfo?appkey=iVGUTjsxvpLeuDCf&build=6250300"
            + "&c_locale=zh_CN&channel=bili&codec=0&device=android&device_name=MuMu&dolby=1&format=0%2C2"
            + "&free_type=0&http=0&mask=0&mobi_app=android&network=wifi&no_playurl=0&only_audio=0&only_video=0"
            + "&platform=android&play_type=0&protocol=0%2C1&qn=" + qn + "&room_id=" + id
            + "&s_locale=zh_CN&statistics=" + URLEncoder.encode("{\"appId\":1,\"platform\":3,\"version\":\"6.25.0\",\"abtest\":\"\"}","UTF-8")
            + "&ts=" + System.currentTimeMillis()/1000;
        return select(request(path).getJSONObject("playurl_info").getJSONObject("playurl"),preferProgressive);
    }

    static BiliSource select(JSONObject play, boolean preferProgressive) throws Exception {
        JSONArray streams = play.getJSONArray("stream");
        String[] protocols = preferProgressive ? new String[]{"http_stream","http_hls"}
                : new String[]{"http_hls","http_stream"};
        for (String protocol : protocols) {
            for (int s=0; s<streams.length(); s++) {
                JSONObject stream = streams.getJSONObject(s);
                if (!protocol.equals(stream.optString("protocol_name"))) continue;
                JSONArray formats = stream.getJSONArray("format");
                for (int f=0; f<formats.length(); f++) {
                    JSONObject format = formats.getJSONObject(f);
                    if ("http_stream".equals(protocol) && !"flv".equals(format.optString("format_name"))) continue;
                    JSONArray codecs = format.getJSONArray("codec");
                    for (int k=0; k<codecs.length(); k++) {
                        JSONObject codec = codecs.getJSONObject(k);
                        if (!"avc".equals(codec.optString("codec_name"))) continue;
                        BiliSource result = new BiliSource();
                        result.hls = protocol.equals("http_hls");
                        JSONArray cdns = codec.getJSONArray("url_info");
                        for(int j=0; j<cdns.length(); j++) {
                            JSONObject cdn = cdns.getJSONObject(j);
                            String url = cdn.getString("host")+codec.getString("base_url")+cdn.optString("extra");
                            if (url.startsWith("https://") && !result.urls.contains(url)) result.urls.add(url);
                        }
                        if (result.urls.isEmpty()) continue;
                        result.current = codec.getInt("current_qn");
                        result.qualities.put(String.valueOf(result.current), "QN "+result.current);
                        JSONArray options = codec.optJSONArray("accept_qn");
                        JSONArray labels = play.optJSONArray("g_qn_desc");
                        for(int j=0; labels != null && j<labels.length(); j++) {
                            JSONObject label = labels.getJSONObject(j);
                            int id = label.getInt("qn");
                            boolean available = id == result.current;
                            for(int i=0; options != null && i<options.length(); i++) available |= options.optInt(i)==id;
                            if (available && id>0) result.qualities.put(String.valueOf(id),label.getString("desc"));
                        }
                        return result;
                    }
                }
            }
        }
        throw new NoSource();
    }
}
