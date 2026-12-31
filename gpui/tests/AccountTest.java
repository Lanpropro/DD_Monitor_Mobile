package io.github.lanpropro.ddmonitor.gpui;

import java.io.IOException;
import okhttp3.Request;
import okio.Buffer;
import org.json.JSONArray;
import org.json.JSONObject;

// No live account, HTTP client or WebSocket. Only an in-memory sender can receive these drafts.
public final class AccountTest {
    static void check(boolean value) {
        if (!value) throw new AssertionError();
    }
    private static void externalDestinations() {
        BiliDestination login=BiliDestination.login();
        check(login.deepLink==null && "https://passport.bilibili.com/h5-app/passport/login".equals(login.web));
        check("https://space.bilibili.com/100".equals(BiliDestination.profile(100).web));
        BiliDestination room=BiliDestination.room(12345678901L);
        check("https://live.bilibili.com/12345678901".equals(room.web));
        check("bilibili://live/12345678901".equals(room.deepLink));
        for (long bad:new long[]{-1,0,1000000000000L}) {
            try { BiliDestination.room(bad); throw new AssertionError(); }
            catch(IllegalArgumentException expected) {}
        }
        java.util.List<String> tried=new java.util.ArrayList<>();
        check(room.openApp((app,url)->{
            tried.add(app+" "+url);
            return app.equals("tv.danmaku.bilibilihd");
        }));
        check(tried.size()==3 && tried.get(0).equals("tv.danmaku.bili "+room.deepLink)
            && tried.get(1).equals("tv.danmaku.bili "+room.web));
        check(!login.openApp((app,url)->{ check(url==null); return false; }));
        check(room.openApp((app,url)->{ check(url.equals(room.deepLink)); return true; }));
    }
    private static void webIdentity() throws Exception {
        check(WebIdentity.allowed(BiliDestination.login().web));
        check(WebIdentity.allowed("https://www.bilibili.com/"));
        for(String bad:new String[]{"http://passport.bilibili.com","https://bilibili.com.other.example",
            "https://bilibili.com@other.example","https://other.example@bilibili.com","javascript:void(0)",
            "file:///data","https://bilibili.com:444/","intent:foo","https://notbilibili.com",null})
            check(!WebIdentity.allowed(bad));
        JSONObject data=new JSONObject().put("isLogin",true).put("mid",42).put("uname","Test");
        JSONObject reply=new JSONObject().put("code",0).put("data",data);
        WebIdentity u=WebIdentity.verified(reply);
        check(u!=null && u.id==42 && u.name.equals("Test"));
        check(WebIdentity.verified(reply.put("code",-101))==null && WebIdentity.guest(reply));
        check(!WebIdentity.guest(new JSONObject()) && !WebIdentity.guest(reply.put("code",-412)));
        reply.put("code",0);
        data.put("isLogin",false);
        check(WebIdentity.guest(reply));
        check(WebIdentity.verified(reply)==null);
        data.put("isLogin",true).put("mid",-1);
        check(!WebIdentity.guest(reply));
        check(WebIdentity.verified(reply)==null);
        data.put("mid",42).put("uname"," ");
        check(WebIdentity.verified(reply)==null);
        ChatDrafts box=new ChatDrafts();
        ChatDrafts.Draft draft=box.open(u.id,3,11,12,1);
        draft.text="only a fixture";
        check(!box.begin(draft,u.id,4,12,1,true) && !box.begin(draft,2,3,12,1,true));
        check(box.begin(draft,u.id,3,12,1,false));
        check(!box.begin(draft,u.id,3,12,1,true));
        box.finish(false);
        check(!box.open(u.id,3,11,12,1).text.isEmpty());
        box.clear();
        check(box.open(u.id,3,11,12,1).text.isEmpty());
    }
    private static void retainedAccount() throws Exception {
        // An existing v1 account, without any new login or network access.
        AccountBook saved=AccountBook.decode(new JSONObject(
            "{\"version\":1,\"current\":701,\"primary\":701,\"users\":[{\"id\":701,\"name\":\"Existing\","
           +"\"session\":\"old-session\",\"csrf\":\"old-form\",\"device\":\"\"}],\"rules\":[[55,701]]}"));
        JSONObject[] disk={null};
        AccountBook guest=saved.change(book->disk[0]=book.encode(),null,0,0,saved.primary);
        check(guest.active()==null && guest.users.size()==1 && saved.active()!=null);
        AccountBook reopened=AccountBook.decode(disk[0]);
        check(reopened.active()==null && reopened.display().id==701 && reopened.preference(55)==701);
        check(!reopened.view().toString().contains("old-"));
        check(reopened.view().getString("current").isEmpty() && reopened.view().getInt("count")==1);
        AccountBook resumed=reopened.change(book->disk[0]=book.encode(),reopened.find(701),0,701,reopened.primary);
        check(resumed.active().id==701 && resumed.users.size()==1);
        check(AccountBook.decode(disk[0]).active().session.equals("old-session"));
    }
    public static void main(String[] args) throws Exception {
        webIdentity();
        externalDestinations();
        retainedAccount();
        AccountBook.User a=new AccountBook.User(101,"Alice","fixture-A","form-A",""),
                         b=new AccountBook.User(102,"Bob","fixture-B","form-B","fixture-device");
        AccountBook.Storage store=book->check(AccountBook.decode(book.encode()).active().id==book.active().id);
        AccountBook one=new AccountBook().change(store,a,0,a.id,0);
        try {
            one.change(book->{throw new IOException();},b,0,b.id,0);
            throw new AssertionError();
        } catch (IOException expected) { check(one.active()==a && one.find(b.id)==null); }
        try {
            new AccountBook.User(103,"X","a;masquerade","form","");
            throw new AssertionError();
        } catch(IOException expected) {}
        AccountBook two=one.change(store,b,0,b.id,a.id);
        check(two.active()==b && two.display()==a && two.users.size()==2);
        check(!two.view().toString().contains("fixture") && !two.view().toString().contains("form-B"));
        two=two.prefer(store,9876,b.id);
        check(AccountBook.decode(two.encode()).preference(9876)==b.id);
        AccountBook guest=two.change(book->{},null,b.id,0,a.id);
        check(guest.preference(9876)==-1 && !guest.encode().toString().contains("fixture-B"));
        check(guest.active()==null && guest.find(b.id)==null && guest.display()==a);
        ChatDrafts drafts=new ChatDrafts();
        ChatDrafts.Draft d=drafts.open(one,9876,100,3);
        d.text="local test only";
        drafts.keep(d);
        check(!drafts.begin(d,two,100,3,true));
        check(!drafts.begin(d,one,101,3,true));
        check(!drafts.begin(d,one,100,4,true));
        d=drafts.open(two,9876,100,3);
        check(d.check && !drafts.begin(d,two,100,3,false));
        check(drafts.begin(d,two,100,3,true));
        check(!drafts.begin(d,two,100,3,true));
        int[] calls={0};
        check(!drafts.submit((u,room,msg)->{
            calls[0]++;
            check(u==b && room==9876 && "local test only".equals(msg));
            return false;
        }));
        drafts.finish(false);
        d=drafts.open(two,9876,100,3);
        check(!d.text.isEmpty() && drafts.open(two,9999,9999,3).text.isEmpty());
        check(drafts.begin(d,two,100,3,false));
        check(drafts.submit((u,room,msg)->{calls[0]++;return true;}));
        drafts.finish(true);
        check(calls[0]==2 && drafts.open(two,9876,100,3).text.isEmpty());
        Request request=BiliInteraction.message(b,9876,"仅本地");
        check("POST".equals(request.method()) && request.body().isOneShot() && !request.url().toString().contains("fixture"));
        Buffer buffer=new Buffer();
        request.body().writeTo(buffer);
        String form=buffer.readUtf8();
        check(form.contains("roomid=9876") && form.contains("csrf_token=form-B") && !form.contains("fixture-B"));
        check(ChatDrafts.accepted(new JSONObject("{\"code\":0,\"message\":\"0\"}")));
        for(String result:new String[]{"{}","{\"code\":0,\"msg\":\"f\"}","{\"code\":0,\"data\":{\"message\":\"拒绝\"}}","{\"code\":-101}"})
            check(!ChatDrafts.accepted(new JSONObject(result)));
        JSONArray list=new JSONArray("[{\"mid\":12},{\"mid\":13,\"uname\":\"跳过\"}]");
        JSONObject users=new JSONObject("{\"12\":{\"uid\":12,\"room_id\":123,\"uname\":\"测试\"}}");
        JSONObject preview=BiliInteraction.preview(list,users,1,60);
        check(preview.getJSONArray("rooms").length()==1 && preview.getJSONArray("skipped").length()==1 && preview.getBoolean("next"));
        System.out.println("U01 / D02 external links, v1 account retention, draft, no-retry form and import tests passed");
    }
}
