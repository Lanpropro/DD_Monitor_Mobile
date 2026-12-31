package io.github.lanpropro.ddmonitor.gpui;

import android.app.Dialog;
import android.app.Instrumentation;
import android.os.SystemClock;
import android.view.WindowManager;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.TextView;
import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.atomic.AtomicReference;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import org.json.JSONObject;

// Only the disposable .webtrial.check target can run this fixture. It has no user account.
final class WebLoginTest {
    private static void require(boolean ok,String step) {
        if(!ok) throw new IllegalStateException("Web trial regression: "+step);
    }
    private static Object member(Object value,String key) {
        try {
            java.lang.reflect.Field field=value.getClass().getDeclaredField(key);
            field.setAccessible(true);
            return field.get(value);
        } catch(Exception e) { throw new IllegalStateException("web fixture field "+key); }
    }
    private static void waitFor(Instrumentation test,BooleanSupplier check,String step) {
        long end=SystemClock.elapsedRealtime()+24000;
        boolean[] ok={false};
        do {
            test.runOnMainSync(()->ok[0]=check.getAsBoolean());
            if(ok[0]) return;
            SystemClock.sleep(180);
        } while(SystemClock.elapsedRealtime()<end);
        throw new IllegalStateException("Timed out: "+step);
    }
    static void verify(Instrumentation test,TabletActivity host) {
        require(host.getPackageName().equals("io.github.lanpropro.ddmonitor.gpui.webtrial.check"),"isolated app");
        waitFor(test,host::interactive,"activity");
        waitFor(test,()->member(host,"accounts")!=null,"GPUI account command");
        Accounts account=(Accounts) member(host,"accounts");
        require(account!=null,"GPUI account load");
        BiliWebSession session=(BiliWebSession)member(account,"web");
        require(session!=null,"trial mode");
        test.runOnMainSync(session::forget);
        waitFor(test,()->!session.busy(),"fresh profile");
        test.runOnMainSync(()->account.command("{\"op\":\"login\"}"));
        BiliWebLogin login=(BiliWebLogin)member(account,"loginWindow");
        require(login!=null,"open");
        waitFor(test,()->{
            WebView web=(WebView)member(login,"web");
            return login.showing() && web!=null && web.getProgress()==100
                && WebIdentity.allowed(web.getUrl()) && web.getContentHeight()>100;
        },"visible public H5 document");
        // Count visible controls only on the fresh, anonymous test page. No text or values.
        AtomicReference<Boolean> form=new AtomicReference<>(false);
        waitFor(test,()->{
            if(form.get()) return true;
            WebView web=(WebView)member(login,"web");
            if(web==null || !"passport.bilibili.com".equals(android.net.Uri.parse(web.getUrl()).getHost())) return false;
            web.evaluateJavascript("Array.from(document.querySelectorAll('input')).some(e=>"
                +"e.type!=='hidden'&&e.type!=='checkbox'&&e.offsetWidth>0&&e.offsetHeight>0)",
                value->form.set("true".equals(value)));
            return false;
        },"visible fields on anonymous Bilibili login");
        test.runOnMainSync(()->{
            Dialog dialog=(Dialog)member(login,"dialog");
            require((dialog.getWindow().getAttributes().flags & WindowManager.LayoutParams.FLAG_SECURE)!=0,"protected");
            int width=dialog.getWindow().getDecorView().getWidth();
            int height=dialog.getWindow().getDecorView().getHeight();
            require(width>0 && height>0 && width<=host.getResources().getDisplayMetrics().widthPixels
                && height<=host.getResources().getDisplayMetrics().heightPixels,"window fits");
            require(((Button)member(login,"confirm")).isShown(),"confirmation visible");
            WebView web=(WebView)member(login,"web");
            require(web.getWidth()>0 && web.getHeight()>0 && !web.getSettings().getAllowFileAccess()
                && !web.getSettings().getAllowContentAccess(),"web bounds and permissions");
            ((Button)member(login,"confirm")).performClick();
        });
        waitFor(test,()->!session.busy(),"anonymous status response");
        String[] status={""};
        test.runOnMainSync(()->status[0]=((TextView)member(login,"status")).getText().toString());
        require(status[0].startsWith("未确认网页登录"),"no false positive: "+(status[0].contains("网络")?"network":"status"));
        require(member(account,"identity")==null,"anonymous");
        test.runOnMainSync(login::dismiss);
        waitFor(test,()->!session.busy() && !account.protectedWindow(),"cancel");
        test.runOnMainSync(()->{
            account.command("{\"op\":\"login\"}");
            BiliWebLogin again=(BiliWebLogin)member(account,"loginWindow");
            require(again!=login && again.showing(),"reopen");
            ((Button)member(again,"confirm")).performClick();
            again.dismiss();
        });
        waitFor(test,()->!session.busy() && member(account,"identity")==null,"dismiss pending");
        deviceFixtures(test,host);
    }
    // No HTTP is allowed in these tests. Both the identity page and its local fetch are synthetic.
    static final class LocalPage extends BiliWebSession {
        final TabletActivity context;
        boolean reject;
        int account=731;
        LocalPage(TabletActivity host) { super(host); context=host; }
        @Override WebView requestPage() {
            final String html="<body><pre>{\"code\":0,\"data\":{\"mid\":"+account+",\"isLogin\":true,\"uname\":\"Fixture\"}}</pre>"
                +"<script>Object.defineProperty(document,'cookie',{get:()=>'bili_jct=fixture'});"
                +"let calls=0;window.fetch=async(url,options)=>{if(++calls>1)throw Error();"
                +"if(url==='/x/relation/followings?vmid=731&pn=2&ps=50&order=desc')"
                +"return {json:async()=>({code:0,data:{list:[{mid:82,uname:'Demo',unrelated:'omit'}],total:61}})};"
                +"const b=options.body;if(url!=='https://api.live.bilibili.com/msg/send'||options.method!=='POST'||"
                +"b.get('msg')!==\"test'物\\n\"||b.get('csrf')!=='fixture'||b.get('roomid')!=='51')throw Error();"
                +"return {ok:true,json:async()=>({code:0,message:'"+(reject?"rejected":"")+"'})};};</script></body>";
            return new WebView(context) {
                @Override public void setWebViewClient(WebViewClient delegate) {
                    super.setWebViewClient(new WebViewClient() {
                        @Override public WebResourceResponse shouldInterceptRequest(WebView v,WebResourceRequest r) {
                            return new WebResourceResponse("text/html","UTF-8",new ByteArrayInputStream(
                                (NAV.equals(r.getUrl().toString())?html:"").getBytes(StandardCharsets.UTF_8)));
                        }
                        @Override public void onPageFinished(WebView v,String url){delegate.onPageFinished(v,url);}
                    });
                }
                @Override public void loadUrl(String url) {
                    getSettings().setJavaScriptEnabled(true);
                    getSettings().setBlockNetworkLoads(true);
                    super.loadUrl(url);
                }
            };
        }
    }
    private static void deviceFixtures(Instrumentation test,TabletActivity host) {
        LocalPage api=new LocalPage(host);
        AtomicReference<WebIdentity> id=new AtomicReference<>();
        AtomicReference<JSONObject> page=new AtomicReference<>();
        AtomicReference<String> failed=new AtomicReference<>();
        AtomicReference<Boolean> sent=new AtomicReference<>();
        Consumer<String> failure=failed::set;
        test.runOnMainSync(()->api.verify(id::set,failure));
        waitFor(test,()->!api.busy(),"mock login");
        require(id.get()!=null && id.get().id==731,"mock name");
        test.runOnMainSync(()->api.follows(id.get(),2,page::set,failure));
        waitFor(test,()->!api.busy(),"mock follow");
        require(page.get()!=null && page.get().optJSONArray("list").length()==1
            && page.get().optInt("total")==61 && !page.get().toString().contains("unrelated"),"allowlisted fields");
        for(boolean reject:new boolean[]{false,true}) {
            sent.set(null);
            api.reject=reject;
            test.runOnMainSync(()->api.send(id.get(),51,"test'物\n",()->true,sent::set,failure));
            waitFor(test,()->!api.busy(),"mock send");
            require(sent.get()!=null && sent.get()!=reject,"message binding and rejection");
        }
        test.runOnMainSync(()->api.send(id.get(),51,"not posted",()->false,sent::set,failure));
        waitFor(test,()->!api.busy(),"stale target");
        require(failed.get()!=null && failed.get().contains("房间"),"target change");
        api.account=732;
        failed.set(null);
        test.runOnMainSync(()->api.follows(id.get(),2,page::set,failure));
        waitFor(test,()->!api.busy(),"changed identity");
        require(failed.get()!=null && failed.get().contains("账号"),"identity change");
    }
}
