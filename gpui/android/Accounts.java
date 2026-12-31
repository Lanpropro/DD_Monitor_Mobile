package io.github.lanpropro.ddmonitor.gpui;

import android.app.AlertDialog;
import android.app.AlertDialog.Builder;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.text.InputFilter;
import android.view.View;
import android.view.WindowManager;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;
import com.google.zxing.BarcodeFormat;
import com.google.zxing.common.BitMatrix;
import com.google.zxing.qrcode.QRCodeWriter;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;
import org.json.JSONObject;

final class Accounts {
    private final TabletActivity host;
    private final Handler main=new Handler(Looper.getMainLooper());
    private final ExecutorService io=Executors.newSingleThreadExecutor();
    private final AccountStore store;
    private final BiliInteraction api=new BiliInteraction();
    private final ChatDrafts drafts=new ChatDrafts();
    private AccountBook book;
    private boolean busy, blocked, closed;
    private int flow;
    private AlertDialog dialog;
    Accounts(TabletActivity host) {
        this.host=host;
        store=new AccountStore(host);
    }
    private void info(String message) {
        if(!closed) Toast.makeText(host,message,Toast.LENGTH_LONG).show();
    }
    private void publish() {
        if (closed) return;
        try {
            JSONObject view=book==null?new AccountBook().view():book.view();
            TabletActivity.signal(0,0,"accounts:"+view.put("blocked",blocked));
        } catch (org.json.JSONException invalid) { info("无法显示本机账号"); }
    }
    private <T> void run(Callable<T> task,Consumer<T> done,Consumer<String> failed) {
        int ticket=flow;
        busy=true;
        io.execute(()->{
            try {
                T result=task.call();
                main.post(()->{
                    if (closed || ticket!=flow) return;
                    busy=false;
                    done.accept(result);
                });
            } catch (Exception problem) {
                main.post(()->{
                    if (closed || ticket!=flow) return;
                    busy=false;
                    failed.accept(problem instanceof SecurityException?"身份失效，请重新扫码登录":"请求未完成，请检查网络或稍后重试");
                });
            }
        });
    }
    private void load() {
        run(store::load,b->{book=b; blocked=false; publish();},message->{
            blocked=true;
            publish();
            info("无法打开本机凭据，已保留原件。可在账号管理重试");
        });
    }
    private AlertDialog show(Builder builder) {
        return show(builder,true);
    }
    private AlertDialog show(Builder builder,boolean protect) {
        if (dialog!=null) dialog.dismiss();
        dialog=builder.create();
        if(protect) dialog.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        dialog.show();
        return dialog;
    }
    private void update(Callable<AccountBook> edit) {
        run(edit,next->{ book=next; publish(); info("已更新本机账号"); },
            message->info("未更改原账号。"+message));
    }
    private void manage() {
        if (book.users.isEmpty()) { info("请先扫码添加 B 站账号"); return; }
        String[] names=new String[book.users.size()+1];
        for (int i=0;i<book.users.size();i++) {
            AccountBook.User u=book.users.get(i);
            names[i]=u.name+(u.id==book.current?"  ·  当前互动":"")+(u.id==book.primary?"  ·  资料展示":"");
        }
        names[names.length-1]="切回游客（保留本机账号）";
        show(new Builder(host).setTitle("管理 B 站账号").setItems(names,(d,index)->{
            if(index==book.users.size()) { confirmSwitch(null); return; }
            AccountBook.User u=book.users.get(index);
            show(new Builder(host).setTitle(u.name).setItems(new String[]{"用此账号互动","设为主展示身份","跟随互动身份展示","退出此账号"},(a,i)->{
                if(i==0) confirmSwitch(u);
                if(i==1 || i==2) update(()->book.change(store,null,0,book.current,i==1?u.id:0));
                if(i==3) show(new Builder(host).setTitle("退出 "+u.name+"？")
                    .setMessage("移除本机登录凭据。不会删除本地关注或组合。退出当前账号后所有房间改用游客，保留的草稿需要重新核对。")
                    .setNegativeButton("取消",null).setPositiveButton("退出",(b,n)->
                        update(()->book.change(store,null,u.id,book.current==u.id?0:book.current,book.primary==u.id?0:book.primary))));
            }).setNegativeButton("取消",null));
        }).setNegativeButton("取消",null));
    }
    private void confirmSwitch(AccountBook.User u) {
        show(new Builder(host).setTitle("切换为"+(u==null?"游客":" "+u.name)+"？")
            .setMessage("所有 B 站房间的弹幕发送与关注读取将切换身份。匿名播放不变，草稿需重新核对。")
            .setNegativeButton("取消",null).setPositiveButton("切换",(d,i)->update(()->{
                if(u==null) return book.change(store,null,0,0,book.primary);
                AccountBook.User verified=api.verify(u,true);
                return book.change(store,verified,0,verified.id,book.primary);
            })));
    }
    private void login() {
        show(new Builder(host).setTitle("使用 B 站扫码登录")
            .setMessage("请用另一台设备上的哔哩哔哩扫描。确认后在本机加密保存，并用于所有 B 站房间的发言和读取关注。播放仍为游客。旧草稿需重新核对。")
            .setNegativeButton("取消",null).setPositiveButton("获取二维码",(d,i)->qr()),false);
    }
    private void qr() {
        ImageView image=new ImageView(host);
        image.setAdjustViewBounds(true);
        int size=(int)(260*host.getResources().getDisplayMetrics().density);
        image.setMaxHeight(size);
        image.setMaxWidth(size);
        AlertDialog qr=show(new Builder(host).setTitle("正在获取二维码…").setView(image)
            .setNegativeButton("取消",null));
        qr.setOnDismissListener(d->{
            flow++;
            busy=false;
            api.cancel();
            main.removeCallbacksAndMessages(qr);
            if (!closed) io.execute(api::forget);
            image.setImageDrawable(null);
        });
        run(api::generate,result->{
            try {
                BitMatrix matrix=new QRCodeWriter().encode(result.getString("url"),BarcodeFormat.QR_CODE,512,512);
                int[] pixels=new int[512*512];
                for(int y=0;y<512;y++) for(int x=0;x<512;x++)
                    pixels[y*512+x]=matrix.get(x,y)?0xff000000:0xffffffff;
                image.setImageBitmap(Bitmap.createBitmap(pixels,512,512,Bitmap.Config.ARGB_8888));
                qr.setTitle("请用哔哩哔哩扫码");
                poll(qr,result.getString("qrcode_key"),SystemClock.elapsedRealtime()+180000);
            } catch (Exception error) { qr.setTitle("二维码不可用，请取消后重试"); }
        },qr::setTitle);
    }
    private void poll(AlertDialog qr,String key,long deadline) {
        main.postAtTime(()->{
            if(closed || !qr.isShowing()) return;
            if (SystemClock.elapsedRealtime()>=deadline) { qr.setTitle("二维码已过期，请取消后重试"); return; }
            run(()->api.poll(key),code->{
                if(!qr.isShowing()) return;
                if(code==0) {
                    qr.setTitle("正在核对 B 站身份…");
                    run(api::signedIn,user->{
                        if(!qr.isShowing()) return;
                        qr.setOnDismissListener(null);
                        qr.dismiss();
                        update(()->book.change(store,user,0,user.id,book.primary));
                    },qr::setTitle);
                } else if(code==86101 || code==86090) {
                    if(code==86090) qr.setTitle("已扫码，请在哔哩哔哩确认");
                    poll(qr,key,deadline);
                } else qr.setTitle("二维码已过期或失效，请取消后重试");
            },qr::setTitle);
        },qr,SystemClock.uptimeMillis()+2000);
    }
    private void readFollows(int page) {
        AccountBook.User user=book.active();
        if (user==null) { login(); return; }
        final int revision=book.revision;
        info("正在读取 "+user.name+" 的第 "+page+" 页关注");
        run(()->api.follows(user,page),result->{
            if(book.revision!=revision) return;
            try { TabletActivity.signal(0,0,"import:"+result.put("revision",revision)); }
            catch (org.json.JSONException bad) { info("未能读取关注资料"); }
        },this::info);
    }
    private void homepage(long uid) {
        if(uid<=0) return;
        String page="https://space.bilibili.com/"+uid;
        try {
            host.startActivity(new Intent(Intent.ACTION_VIEW,Uri.parse("bilibili://space/"+uid)).setPackage("tv.danmaku.bili"));
        } catch (ActivityNotFoundException | SecurityException unsupported) {
            show(new Builder(host).setTitle("未找到哔哩哔哩客户端").setMessage(page)
                .setNegativeButton("取消",null).setNeutralButton("复制链接",(d,i)->
                    host.getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("主播主页",page)))
                .setPositiveButton("浏览器打开",(d,i)->{
                    try { host.startActivity(new Intent(Intent.ACTION_VIEW,Uri.parse(page))); }
                    catch (ActivityNotFoundException | SecurityException error) { info("没有可用的浏览器"); }
                }),false);
        }
    }
    private void prefer(long room) {
        long selected=book.preference(room);
        String[] options=new String[book.users.size()+1];
        options[0]="跟随当前互动身份";
        int checked=selected==0?0:-1;
        for(int i=0;i<book.users.size();i++){
            AccountBook.User u=book.users.get(i);
            options[i+1]=u.name;
            if(u.id==selected) checked=i+1;
        }
        show(new Builder(host).setTitle(checked<0?"原身份已退出，请重新选择":"首选发言身份 · 仅提示")
            .setSingleChoiceItems(options,checked,(d,i)->{
                d.dismiss();
                update(()->book.prefer(store,room,i==0?0:book.users.get(i-1).id));
            }).setNegativeButton("取消",null));
    }
    private void compose(JSONObject r) throws Exception {
        if(book.active()==null) { login(); return; }
        long room=r.getLong("room"), source=r.getLong("source");
        int generation=r.getInt("generation");
        if(!host.canPost(source,generation,room)) { info("房间已更改，请重新选择"); return; }
        ChatDrafts.Draft draft=drafts.open(book,room,source,generation);
        long preferred=book.preference(room);
        String warning="";
        if (preferred!=0 && preferred!=book.current) {
            AccountBook.User other=book.find(preferred);
            warning=other==null?"首选身份已退出。":"首选身份为 "+other.name+"。";
            draft.check=true;
        }
        LinearLayout box=new LinearLayout(host);
        box.setOrientation(LinearLayout.VERTICAL);
        int dp=(int)(16*host.getResources().getDisplayMetrics().density);
        box.setPadding(dp,dp/2,dp,0);
        TextView target=new TextView(host);
        target.setText("B 站  ·  "+book.active().name+"\n发往 "+r.getString("name")+"（房间 "+room+"）");
        box.addView(target);
        EditText field=new EditText(host);
        field.setHint("说点什么");
        field.setSingleLine(true);
        field.setFilters(new InputFilter[]{new InputFilter.LengthFilter(100)});
        field.setText(draft.text);
        field.setSelection(field.length());
        field.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        field.setImeOptions(android.view.inputmethod.EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING | android.view.inputmethod.EditorInfo.IME_ACTION_DONE);
        box.addView(field);
        CheckBox confirm=new CheckBox(host);
        confirm.setText(warning+"我已核对本次使用的身份和房间");
        if(draft.check) box.addView(confirm);
        TextView status=new TextView(host);
        status.setText("只在点「发送」后提交一次。草稿在本次使用中保留。");
        box.addView(status);
        AlertDialog editor=show(new Builder(host).setTitle("发送弹幕").setView(box)
            .setNegativeButton("返回",null).setPositiveButton("发送",null));
        editor.setOnDismissListener(d->{ draft.text=field.getText().toString(); drafts.keep(draft); });
        editor.getButton(-1).setOnClickListener(v->{
            if(busy) return;
            draft.text=field.getText().toString().trim();
            if(!host.canPost(source,generation,room) || !drafts.begin(draft,book,source,generation,confirm.isChecked())) {
                status.setText("请检查内容、目标房间与身份。房间变化时请返回重新打开。");
                return;
            }
            editor.setCancelable(false);
            editor.getButton(-1).setEnabled(false);
            editor.getButton(-2).setEnabled(false);
            field.setEnabled(false);
            status.setText("正在发送…");
            Consumer<String> failure=message->{
                drafts.finish(false);
                editor.setCancelable(true);
                editor.getButton(-1).setEnabled(true);
                editor.getButton(-2).setEnabled(true);
                field.setEnabled(true);
                status.setText(message+"。草稿已保留，不会自动重发。");
            };
            run(()->drafts.submit(api),ok->{
                if(!ok) { failure.accept("平台未接受弹幕，请核对权限、长度或发送频率"); return; }
                drafts.finish(true);
                field.setText("");
                editor.dismiss();
                info("平台已接收");
            },message->failure.accept(message.startsWith("身份")?message:"无法确认发送结果，请先检查直播间"));
        });
        editor.getWindow().setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_STATE_ALWAYS_VISIBLE);
        field.requestFocus();
    }
    void command(String value) {
        if (closed) return;
        try {
            JSONObject r=new JSONObject(value);
            String op=r.getString("op");
            if (dialog!=null && dialog.isShowing()) return;
            if (op.equals("home")) { homepage(r.getLong("uid")); return; }
            if (busy) { info("正在处理，请稍候"); return; }
            if (op.equals("load")) { if (book==null) load(); else publish(); return; }
            if (blocked || book==null) { info("请从账号管理重新读取本机账号"); return; }
            switch(op) {
                case "login": login(); break;
                case "manage": manage(); break;
                case "read": readFollows(r.getInt("page")); break;
                case "prefer": prefer(r.getLong("room")); break;
                case "compose": compose(r); break;
            }
        } catch (Exception invalid) { info("请重新选择房间或账号"); }
    }
    void close() {
        closed=true;
        api.cancel();
        if (dialog!=null) dialog.dismiss();
        main.removeCallbacksAndMessages(null);
        io.shutdownNow();
    }
}
