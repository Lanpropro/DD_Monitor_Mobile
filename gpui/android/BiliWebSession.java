package io.github.lanpropro.ddmonitor.gpui;

import android.os.Handler;
import android.os.Looper;
import android.webkit.CookieManager;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebStorage;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import java.util.function.BooleanSupplier;
import java.util.function.Consumer;
import org.json.JSONObject;

// The experimental app owns a separate WebView profile. No authentication material
// crosses into native code. Only the fixed JSON page runs DD's per-action requests.
class BiliWebSession {
    static final String NAV="https://api.bilibili.com/x/web-interface/nav";
    private static final String INVALID="无法核实 B 站返回的账号信息，请稍后重试";
    private static final String NO_SESSION="未确认网页登录，请先完成 B 站登录";
    private final TabletActivity host;
    private final Handler main=new Handler(Looper.getMainLooper());
    private WebView page;
    private Consumer<String> error;
    private boolean clearing;

    BiliWebSession(TabletActivity activity) {
        host=activity;
    }

    static WebView browser(TabletActivity host) {
        WebView web=new WebView(host);
        WebSettings settings=web.getSettings();
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        settings.setCacheMode(WebSettings.LOAD_NO_CACHE);
        settings.setJavaScriptCanOpenWindowsAutomatically(false);
        settings.setJavaScriptEnabled(true);
        CookieManager.getInstance().setAcceptThirdPartyCookies(web,false);
        web.setSaveEnabled(false);
        return web;
    }
    boolean busy() { return page!=null || clearing; }

    void forget() {
        cancel();
        clearing=true;
        WebStorage.getInstance().deleteAllData();
        CookieManager.getInstance().removeAllCookies(ignored->clearing=false);
    }
    void cancel() {
        main.removeCallbacksAndMessages(null);
        WebView previous=page;
        page=null;
        error=null;
        if(previous!=null) {
            previous.stopLoading();
            previous.destroy();
        }
    }
    private void fail(String message) {
        Consumer<String> handler=error;
        cancel();
        if(handler!=null) handler.accept(message);
    }

    void verify(Consumer<WebIdentity> verified,Consumer<String> failure) {
        load(null,(web,user)->{
            cancel();
            verified.accept(user);
        },failure);
    }

    WebView requestPage() { return browser(host); }

    private void load(WebIdentity expected,java.util.function.BiConsumer<WebView,WebIdentity> ready,
                      Consumer<String> failure) {
        if(busy() || !host.interactive()) { failure.accept("请返回 DD 后重试"); return; }
        error=failure;
        try {
            WebView web=page=requestPage();
            web.getSettings().setBlockNetworkImage(true);
            web.setWebViewClient(new WebViewClient() {
                private boolean started;
                @Override public boolean shouldOverrideUrlLoading(WebView view,WebResourceRequest req) {
                    return true;
                }
                @Override public void onReceivedError(WebView view,WebResourceRequest req,WebResourceError e) {
                    if(page==web && req.isForMainFrame()) fail("连接 B 站失败，请检查网络");
                }
                @Override public void onReceivedHttpError(WebView view,WebResourceRequest req,WebResourceResponse r) {
                    if(page==web && req.isForMainFrame()) fail("B 站暂时无法确认账号，请稍后重试");
                }
                @Override public void onPageFinished(WebView view,String url) {
                    if(page!=web || started) return;
                    started=true;
                    if(!NAV.equals(url) || !NAV.equals(web.getUrl())) { fail(INVALID); return; }
                    // Reduce the status response to three public fields inside the document.
                    web.evaluateJavascript("(()=>{try{const j=JSON.parse((document.querySelector('pre')||document.body).innerText);"
                        +"const d=j.data||{};return {code:j.code,data:{isLogin:d.isLogin,mid:d.mid,uname:d.uname}}"
                        +"}catch(e){return null}})()",value->{
                        if(page!=web) return;
                        JSONObject reply;
                        try { reply=new JSONObject(value); } catch(Exception invalid) { fail(INVALID); return; }
                        WebIdentity user=WebIdentity.verified(reply);
                        if(user==null && !WebIdentity.guest(reply)) { fail(INVALID); return; }
                        if(user==null || (expected!=null && user.id!=expected.id)) {
                            fail(expected==null?NO_SESSION:"网页登录已失效或账号已更改，请退出后重新登录");
                        } else if(!host.interactive() || !NAV.equals(web.getUrl())) {
                            fail("已取消，请在 DD 前台重试");
                        } else ready.accept(web,user);
                    });
                }
            });
            main.postDelayed(()->{ if(page==web) fail("请求超时，请先核实结果。不会自动重试"); },20000);
            web.loadUrl(NAV);
        } catch(RuntimeException unavailable) {
            fail("系统网页组件暂不可用");
        }
    }

    void follows(WebIdentity user,int number,Consumer<JSONObject> done,Consumer<String> failure) {
        if(number<=0 || number>100000) { failure.accept("无效页码"); return; }
        String url="/x/relation/followings?vmid="+user.id+"&pn="+number+"&ps=50&order=desc";
        load(user,(web,id)->execute(web,
            "const r=await fetch('"+url+"',{credentials:'same-origin',redirect:'error',cache:'no-store'});"
            +"const j=await r.json();if(j.code!==0||!Array.isArray(j.data.list)||j.data.list.length>50)throw 0;"
            +"return {list:j.data.list.map(u=>({mid:u.mid,uname:u.uname})),total:j.data.total};",
            done,"读取关注失败，请检查网络或平台权限"),failure);
    }

    void send(WebIdentity user,long room,String text,BooleanSupplier current,Consumer<Boolean> done,
              Consumer<String> failure) {
        if(room<=0 || room>999999999999L || text.trim().isEmpty() || text.codePointCount(0,text.length())>100) {
            failure.accept("请核对房间和弹幕内容"); return;
        }
        load(user,(web,id)->{
            if(!current.getAsBoolean()) { fail("房间或身份已改变，已取消发送"); return; }
            // A user click authorizes exactly one form POST. Its form token stays in WebView.
            execute(web, "const f=document.cookie.split(';').map(s=>s.trim()).find(s=>s.startsWith('bili_jct='));"
                +"if(!f)return {accepted:false};const csrf=f.substring(9);"
                +"const body=new URLSearchParams({roomid:'"+room+"',msg:"+JSONObject.quote(text)+","
                +"dm_type:'0',rnd:String(Math.floor(Date.now()/1000)),fontsize:'25',color:'16777215',"
                +"mode:'1',bubble:'0',csrf,csrf_token:csrf});"
                +"const r=await fetch('https://api.live.bilibili.com/msg/send',"
                +"{method:'POST',credentials:'include',redirect:'error',body});"
                +"const j=await r.json();const empty=s=>s==null||String(s).trim()===''||String(s).trim()==='0';"
                +"return {accepted:r.ok&&j.code===0&&[j,j.data||{}].every(o=>empty(o.message)&&empty(o.msg))};",
                value->done.accept(value.optBoolean("accepted")),"无法确认发送结果，请先检查直播间");
        },failure);
    }

    private void execute(WebView web,String operation,Consumer<JSONObject> done,String failed) {
        String script="(async()=>{try{window.ddResult={data:await (async()=>{"+operation+"})()}}"
            +"catch(e){window.ddResult={failed:true}}})();void 0;";
        web.evaluateJavascript(script,ignored->poll(web,done,failed));
    }
    private void poll(WebView web,Consumer<JSONObject> done,String failed) {
        if(page!=web) return;
        web.evaluateJavascript("window.ddResult||null",result->{
            if(page!=web) return;
            if("null".equals(result)) {
                main.postDelayed(()->poll(web,done,failed),180);
                return;
            }
            JSONObject data=null;
            try { data=new JSONObject(result).getJSONObject("data"); } catch(Exception invalid) { }
            if(data==null) { fail(failed); return; }
            cancel();
            done.accept(data);
        });
    }
}
