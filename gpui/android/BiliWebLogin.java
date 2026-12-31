package io.github.lanpropro.ddmonitor.gpui;

import android.app.Dialog;
import android.graphics.Color;
import android.graphics.drawable.GradientDrawable;
import android.view.Gravity;
import android.view.ViewGroup;
import android.view.Window;
import android.view.WindowManager;
import android.webkit.WebResourceError;
import android.webkit.WebResourceRequest;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.function.Consumer;

// A protected modal over NativeActivity. No form hooks, JS bridge or external intent.
final class BiliWebLogin {
    private final TabletActivity host;
    private final BiliWebSession session;
    private final Consumer<WebIdentity> accept;
    private Dialog dialog;
    private WebView web;
    private TextView status;
    private Button confirm;
    private WebIdentity candidate;
    private boolean accepted;

    BiliWebLogin(TabletActivity host,BiliWebSession session,Consumer<WebIdentity> accept) {
        this.host=host;
        this.session=session;
        this.accept=accept;
    }

    boolean showing() { return dialog!=null && dialog.isShowing(); }
    private int dp(int n) { return Math.round(n*host.getResources().getDisplayMetrics().density); }
    private Button button(String label) {
        Button b=new Button(host,null,android.R.attr.borderlessButtonStyle);
        b.setText(label);
        b.setTextSize(15);
        b.setTextColor(0xff007ba4);
        b.setMinHeight(dp(48));
        return b;
    }

    void open() {
        accepted=false;
        dialog=new Dialog(host,android.R.style.Theme_Material_Light_Dialog_NoActionBar);
        dialog.setCanceledOnTouchOutside(false);
        Window window=dialog.getWindow();
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
        GradientDrawable panel=new GradientDrawable();
        panel.setColor(Color.WHITE);
        panel.setCornerRadius(dp(16));
        window.setBackgroundDrawable(panel);
        LinearLayout root=new LinearLayout(host);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setPadding(dp(12),dp(6),dp(12),dp(10));
        LinearLayout bar=new LinearLayout(host);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        TextView title=new TextView(host);
        title.setText("B 站网页登录");
        title.setTextSize(18);
        title.setTextColor(0xff202631);
        title.setPadding(dp(10),0,0,0);
        bar.addView(title,new LinearLayout.LayoutParams(0,-2,1));
        Button retry=button("重新加载");
        retry.setOnClickListener(v->{ if(!session.busy()) start(); });
        bar.addView(retry);
        Button close=button("取消");
        close.setOnClickListener(v->dismiss());
        bar.addView(close);
        root.addView(bar);
        status=new TextView(host);
        status.setTextSize(14);
        status.setTextColor(0xff425063);
        status.setPadding(dp(10),dp(5),dp(10),dp(5));
        root.addView(status);
        web=BiliWebSession.browser(host);
        web.getSettings().setDomStorageEnabled(true);
        web.setWebViewClient(new WebViewClient(){
            @Override public boolean shouldOverrideUrlLoading(WebView view,WebResourceRequest request) {
                return request.isForMainFrame() && !WebIdentity.allowed(request.getUrl().toString());
            }
            @Override public void onPageStarted(WebView view,String url,android.graphics.Bitmap icon) {
                if(web!=view || candidate!=null) return;
                if(!WebIdentity.allowed(url)) {
                    view.stopLoading();
                    status.setText("页面不在 B 站站内，请重新加载");
                    return;
                }
                status.setText(android.net.Uri.parse(url).getHost()+"  ·  请在 B 站页面操作，登录后点下方按钮核对账号");
            }
            @Override public void onReceivedError(WebView view,WebResourceRequest request,WebResourceError e) {
                if(web==view && candidate==null && request.isForMainFrame()) status.setText("无法打开登录页，请检查网络后重新加载");
            }
        });
        root.addView(web,new LinearLayout.LayoutParams(-1,0,1));
        confirm=button("我已登录，核对账号");
        confirm.setTextColor(Color.WHITE);
        GradientDrawable blue=new GradientDrawable();
        blue.setCornerRadius(dp(10));
        blue.setColor(0xff007fa9);
        confirm.setBackground(blue);
        confirm.setOnClickListener(v->check());
        root.addView(confirm,new LinearLayout.LayoutParams(-1,dp(48)));
        dialog.setContentView(root);
        dialog.setOnDismissListener(d->dispose());
        dialog.show();
        start();
    }

    void resize() {
        if(!showing()) return;
        android.util.DisplayMetrics m=host.getResources().getDisplayMetrics();
        dialog.getWindow().setLayout(Math.min(dp(520),m.widthPixels-dp(28)),
            candidate==null?Math.min(dp(690),m.heightPixels-dp(52)):-2);
    }
    private void start() {
        session.cancel();
        candidate=null;
        web.setVisibility(WebView.VISIBLE);
        resize();
        confirm.setText("我已登录，核对账号");
        confirm.setEnabled(true);
        status.setText("正在打开 passport.bilibili.com");
        web.loadUrl(BiliDestination.login().web);
    }
    private void check() {
        if(!showing() || !host.interactive() || session.busy()) return;
        if(candidate!=null) {
            WebIdentity user=candidate;
            accepted=true;
            dismiss();
            accept.accept(user);
            return;
        }
        confirm.setEnabled(false);
        status.setText("正在向 B 站核对当前身份…");
        session.verify(user->{
            if(!showing()) return;
            candidate=user;
            web.stopLoading();
            web.setVisibility(WebView.GONE);
            resize();
            status.setText("登录成功  ·  "+user.name+"\n在本次 DD 会话中使用该账号，可按需读取关注并手动发弹幕。");
            confirm.setText("使用此账号");
            confirm.setEnabled(true);
        },message->{
            if(!showing()) return;
            status.setText(message);
            confirm.setEnabled(true);
        });
    }

    void dismiss() {
        if(dialog!=null) dialog.dismiss();
        dispose();
    }
    private void dispose() {
        if(web==null) return;
        session.cancel();
        web.stopLoading();
        if(web.getParent() instanceof ViewGroup) ((ViewGroup)web.getParent()).removeView(web);
        web.destroy();
        web=null;
        dialog=null;
        candidate=null;
        if(!accepted) session.forget();
    }
}
