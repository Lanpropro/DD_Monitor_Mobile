package io.github.lanpropro.ddmonitor.gpui;

import java.net.URI;
import org.json.JSONObject;

// Only a verified display identity crosses the web view boundary.
final class WebIdentity {
    final long id;
    final String name;
    private WebIdentity(long id,String name) { this.id=id; this.name=name; }

    static boolean guest(JSONObject reply) {
        JSONObject data=reply.optJSONObject("data");
        int code=reply.optInt("code",-1);
        return code==-101 || (code==0 && data!=null && Boolean.FALSE.equals(data.opt("isLogin")));
    }

    static WebIdentity verified(JSONObject reply) {
        JSONObject data=reply.optJSONObject("data");
        if(reply.optInt("code",-1)!=0 || data==null || !Boolean.TRUE.equals(data.opt("isLogin"))
            || data.optLong("mid")<=0 || !(data.opt("uname") instanceof String)) return null;
        String name=data.optString("uname").trim();
        if(name.isEmpty() || name.length()>128 || name.codePoints().anyMatch(Character::isISOControl)) return null;
        return new WebIdentity(data.optLong("mid"),name);
    }

    static boolean allowed(String url) {
        if(url==null) return false;
        try {
            URI uri=new URI(url);
            String host=uri.getHost();
            return "https".equalsIgnoreCase(uri.getScheme()) && uri.getRawUserInfo()==null
                && (uri.getPort()==-1 || uri.getPort()==443) && host!=null
                && (host.equals("bilibili.com") || host.endsWith(".bilibili.com"));
        } catch (java.net.URISyntaxException e) { return false; }
    }
}
