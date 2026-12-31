package io.github.lanpropro.ddmonitor.gpui;

import java.io.IOException;
import java.util.HashSet;
import java.util.concurrent.TimeUnit;
import okhttp3.Call;
import okhttp3.Cookie;
import okhttp3.FormBody;
import okhttp3.HttpUrl;
import okhttp3.OkHttpClient;
import okhttp3.Request;
import okhttp3.Response;
import org.json.JSONArray;
import org.json.JSONObject;

final class BiliInteraction implements ChatDrafts.Sender {
    private static final String QR="https://passport.bilibili.com/x/passport-login/web/qrcode/";
    private static final String API="https://api.bilibili.com/x/";
    private static final String ORIGIN="https://live.bilibili.com";
    private static final String SEND="https://api.live.bilibili.com/msg/send";
    private final OkHttpClient client=new OkHttpClient.Builder()
        .retryOnConnectionFailure(false).followRedirects(false).followSslRedirects(false)
        .callTimeout(12,TimeUnit.SECONDS).build();
    private volatile Call current;
    private String session="", csrf="", device="";
    void cancel() {
        Call call=current;
        if (call!=null) call.cancel();
    }
    private static Request.Builder request(String url) {
        return new Request.Builder().url(url)
            .header("User-Agent","Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 Chrome/124.0 Mobile Safari/537.36")
            .header("Referer","https://www.bilibili.com/");
    }
    private JSONObject execute(Request request,boolean collect) throws Exception {
        Call call=client.newCall(request);
        current=call;
        try (Response response=call.execute()) {
            if (!response.isSuccessful() || response.body()==null) throw new IOException("Request failed");
            if (response.body().source().request(2097153)) throw new IOException("Reply too large");
            JSONObject j=new JSONObject(response.body().string());
            int code=j.getInt("code");
            if (code==-101 || code==-111) throw new SecurityException();
            if (collect && code==0 && j.getJSONObject("data").getInt("code")==0) {
                for (Cookie c:Cookie.parseAll(request.url(),response.headers())) {
                    if (!"bilibili.com".equals(c.domain()) || !"/".equals(c.path()) || c.expiresAt()<=System.currentTimeMillis()) continue;
                    if ("SESSDATA".equals(c.name())) session=c.value();
                    if ("bili_jct".equals(c.name())) csrf=c.value();
                    if ("buvid3".equals(c.name())) device=c.value();
                }
            }
            return j;
        } finally { current=null; }
    }
    private JSONObject data(Request req,boolean collect) throws Exception {
        JSONObject j=execute(req,collect);
        if (j.getInt("code")!=0) throw new IOException("Bilibili API");
        return j.getJSONObject("data");
    }
    void forget() { session=""; csrf=""; device=""; }
    JSONObject generate() throws Exception {
        forget();
        JSONObject result=data(request(QR+"generate").build(),false);
        HttpUrl link=HttpUrl.get(result.getString("url"));
        if (!link.isHttps() || link.port()!=443 || !link.username().isEmpty() || !link.password().isEmpty()
                || !(link.host().equals("bilibili.com") || link.host().endsWith(".bilibili.com"))
                || result.getString("qrcode_key").isEmpty()) throw new IOException("Invalid login target");
        return result;
    }
    int poll(String key) throws Exception {
        HttpUrl url=HttpUrl.get(QR+"poll").newBuilder().addQueryParameter("qrcode_key",key).build();
        return data(request(url.toString()).build(),true).getInt("code");
    }
    AccountBook.User signedIn() throws Exception {
        try {
            return verify(new AccountBook.User(1,"pending",session,csrf,device),false);
        } finally { forget(); }
    }
    AccountBook.User verify(AccountBook.User user,boolean match) throws Exception {
        JSONObject result=data(request(API+"web-interface/nav").header("Cookie",user.header()).build(),false);
        long id=result.getLong("mid");
        if (!result.optBoolean("isLogin") || result.isNull("uname") || (match && user.id!=id))
            throw new SecurityException();
        return new AccountBook.User(id,result.getString("uname"),user.session,user.csrf,user.device);
    }
    static Request message(AccountBook.User user,long room,String text) {
        if(room<=0) throw new IllegalArgumentException("Invalid room");
        FormBody body=new FormBody.Builder().add("roomid",String.valueOf(room)).add("msg",text)
            .add("dm_type","0").add("rnd",String.valueOf(System.currentTimeMillis()/1000))
            .add("fontsize","25").add("color","16777215").add("mode","1").add("bubble","0")
            .add("csrf",user.csrf).add("csrf_token",user.csrf).build();
        // A 503 with Retry-After: 0 must not cause an automatic second submission.
        okhttp3.RequestBody once=new okhttp3.RequestBody() {
            @Override public boolean isOneShot() { return true; }
            @Override public okhttp3.MediaType contentType() { return body.contentType(); }
            @Override public long contentLength() { return body.contentLength(); }
            @Override public void writeTo(okio.BufferedSink sink) throws IOException { body.writeTo(sink); }
        };
        return request(SEND).post(once).header("Cookie",user.header()).header("Origin",ORIGIN)
            .header("Referer",ORIGIN+"/"+room).build();
    }
    @Override public boolean post(AccountBook.User user,long room,String text) throws Exception {
        return ChatDrafts.accepted(execute(message(user,room,text),false));
    }
    JSONObject follows(AccountBook.User user,int page) throws Exception {
        if (page<=0) throw new IllegalArgumentException();
        JSONObject data=data(request(API+"relation/followings?vmid="+user.id+"&pn="+page+"&ps=50&order=desc")
            .header("Cookie",user.header()).build(),false);
        JSONArray list=data.getJSONArray("list");
        if(list.length()>50) throw new IOException("Too many records");
        StringBuilder path=new StringBuilder("/room/v1/Room/get_status_info_by_uids?");
        for(int i=0;i<list.length();i++) {
            long uid=list.getJSONObject(i).getLong("mid");
            if (uid<=0) throw new IOException("Invalid identity");
            if (i>0) path.append('&');
            path.append("uids%5B%5D=").append(uid);
        }
        JSONObject users=list.length()==0?new JSONObject():BiliSource.request(path.toString());
        return preview(list,users,page,data.optLong("total",-1));
    }
    static JSONObject preview(JSONArray list,JSONObject users,int page,long total) throws Exception {
        JSONArray rooms=new JSONArray(), omitted=new JSONArray();
        HashSet<Long> seen=new HashSet<>();
        for (int i=0;i<list.length();i++) {
            JSONObject follow=list.getJSONObject(i);
            long uid=follow.getLong("mid");
            JSONObject info=users.optJSONObject(String.valueOf(uid));
            try {
                if (info==null || info.optLong("uid")!=uid) throw new IOException();
                long id=info.getLong("room_id");
                JSONObject room=BiliCatalog.metadata(id,info,info);
                if (seen.add(id)) rooms.put(room);
            } catch (IOException | org.json.JSONException invalid) {
                omitted.put(follow.optString("uname","用户 "+(i+1)));
            }
        }
        return new JSONObject().put("rooms",rooms).put("skipped",omitted).put("page",page)
            .put("next",list.length()>0 && (total>=0?total>page*50L:list.length()==50));
    }
}
