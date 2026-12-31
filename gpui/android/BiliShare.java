package io.github.lanpropro.ddmonitor.gpui;

import java.io.IOException;
import java.net.URI;
import java.net.URL;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.net.ssl.HttpsURLConnection;
import org.json.JSONObject;

// Request one fixed short-link host anonymously. The redirect is data, never a request target.
final class BiliShare {
    private static final Pattern LIVE=Pattern.compile("/(?:(?:blanc|h5)/)?([0-9]{1,12})/?");
    private static final Pattern MOBILE=Pattern.compile("/live/([0-9]{1,12})/?");

    static URL shortUrl(String key) throws IOException {
        if(key==null || !key.matches("[a-zA-Z0-9]{1,32}")) throw new IOException("Invalid share code");
        return new URL("https://b23.tv/"+key);
    }

    static long roomId(String location) {
        if(location==null || location.length()>4096) return 0;
        try {
            URI u=URI.create(location.startsWith("//") ? "https:"+location : location);
            if(!"https".equalsIgnoreCase(u.getScheme()) && !"http".equalsIgnoreCase(u.getScheme())) return 0;
            String host=u.getRawAuthority();
            if(host==null || !host.equalsIgnoreCase(u.getHost())) return 0;
            Pattern pattern;
            if("live.bilibili.com".equalsIgnoreCase(host) || "m.live.bilibili.com".equalsIgnoreCase(host)) pattern=LIVE;
            else if("m.bilibili.com".equalsIgnoreCase(host)) pattern=MOBILE;
            else return 0;
            Matcher match=pattern.matcher(u.getRawPath());
            return match.matches()?Long.parseLong(match.group(1)):0;
        } catch(IllegalArgumentException invalid) { return 0; }
    }

    static JSONObject resolve(String key) throws Exception {
        HttpsURLConnection c=(HttpsURLConnection)shortUrl(key).openConnection();
        c.setInstanceFollowRedirects(false);
        c.setUseCaches(false);
        c.setConnectTimeout(6000);
        c.setReadTimeout(6000);
        try {
            int status=c.getResponseCode();
            if(status==401 || status==403) throw new SecurityException();
            if(status!=301 && status!=302 && status!=303 && status!=307 && status!=308)
                throw new IOException("Unresolved short link");
            return new JSONObject().put("room",roomId(c.getHeaderField("Location")));
        } finally { c.disconnect(); }
    }
}
