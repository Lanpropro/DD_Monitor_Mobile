package io.github.lanpropro.ddmonitor.gpui;

import android.app.AlertDialog;
import android.app.AlertDialog.Builder;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.os.Handler;
import android.os.Looper;
import android.text.InputFilter;
import android.view.View;
import android.view.WindowManager;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;
import java.util.concurrent.Callable;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;
import org.json.JSONObject;

final class Accounts {
    private static final String EXPIRED="本机凭据已失效，请切换账号或前往 B 站发言";
    private final TabletActivity host;
    private final Handler main=new Handler(Looper.getMainLooper());
    private final ExecutorService io=Executors.newSingleThreadExecutor();
    private final AccountStore store;
    private final BiliInteraction api=new BiliInteraction();
    private final ChatDrafts drafts=new ChatDrafts();
    private AccountBook book;
    private boolean busy, blocked, closed;
    private final BiliLinks links;
    private AlertDialog dialog;
    Accounts(TabletActivity host) {
        this.host=host;
        links=new BiliLinks(host);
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
        busy=true;
        io.execute(()->{
            try {
                T result=task.call();
                main.post(()->{
                    if (closed) return;
                    busy=false;
                    done.accept(result);
                });
            } catch (Exception problem) {
                main.post(()->{
                    if (closed) return;
                    busy=false;
                    failed.accept(problem instanceof SecurityException?EXPIRED:"请求未完成，请检查网络或稍后重试");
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
        if (book.users.isEmpty()) { info("当前没有保存在本机的账号"); return; }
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
                    .setMessage("移除本机凭据后，本版暂时无法重新添加账号。关注和组合保留。若移除当前账号，将切回游客，草稿需重新核对。")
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
                AccountBook.User verified=api.verify(u);
                return book.change(store,verified,0,verified.id,book.primary);
            })));
    }
    private void external(BiliDestination target, String title, String message, java.util.function.BooleanSupplier valid) {
        show(new Builder(host).setTitle(title).setMessage(message)
            .setNegativeButton("取消",null)
            .setNeutralButton("打开网页",(d,i)->{
                if(valid.getAsBoolean() && !links.browser(target)) copyLink(target);
            })
            .setPositiveButton("打开哔哩哔哩",(d,i)->{
                if(!valid.getAsBoolean() || links.app(target)) return;
                info("未找到可用客户端，尝试在浏览器打开");
                if(!links.browser(target)) copyLink(target);
            }),false);
    }
    private void copyLink(BiliDestination target) {
        show(new Builder(host).setTitle("未找到可用的浏览器").setMessage(target.web)
            .setNegativeButton("取消",null).setPositiveButton("复制链接",(d,i)->
                host.getSystemService(ClipboardManager.class).setPrimaryClip(ClipData.newPlainText("哔哩哔哩",target.web))),false);
    }
    private void login() {
        external(BiliDestination.login(),"前往 B 站登录",
            "在哔哩哔哩「我的」或 B 站登录页操作。返回后 DD 的账号保持不变，不会读取外部登录信息。",()->!closed);
    }
    private boolean current(long source,int generation,long room) {
        if(closed) return false;
        if(host.canPost(source,generation,room)) return true;
        info("房间已更改，请重新选择");
        return false;
    }
    private void openRoom(long source,int generation,long room) {
        external(BiliDestination.room(room),"去 B 站发言",
            "前往 B 站直播间 "+room+"，登录后请自行输入并发送弹幕。不会带出草稿或改变 DD 的账号。",()->current(source,generation,room));
    }
    private void readFollows(int page) {
        AccountBook.User user=book.active();
        if (user==null) { info("请先切换到已有本机账号"); return; }
        final int revision=book.revision;
        info("正在读取 "+user.name+" 的第 "+page+" 页关注");
        run(()->api.follows(user,page),result->{
            if(book.revision!=revision) return;
            try { TabletActivity.signal(0,0,"import:"+result.put("revision",revision)); }
            catch (org.json.JSONException bad) { info("未能读取关注资料"); }
        },this::info);
    }
    private void homepage(long uid) {
        BiliDestination page=BiliDestination.profile(uid);
        if(!links.app(page) && !links.browser(page)) copyLink(page);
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
        long room=r.getLong("room"), source=r.getLong("source");
        int generation=r.getInt("generation");
        if(!current(source,generation,room)) return;
        if(book==null || book.active()==null || blocked) { openRoom(source,generation,room); return; }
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
            .setNegativeButton("返回",null)
            .setNeutralButton("去 B 站",(d,i)->openRoom(source,generation,room))
            .setPositiveButton("发送",null));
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
            editor.getButton(-3).setEnabled(false);
            field.setEnabled(false);
            status.setText("正在发送…");
            Consumer<String> failure=message->{
                drafts.finish(false);
                editor.setCancelable(true);
                editor.getButton(-1).setEnabled(true);
                editor.getButton(-2).setEnabled(true);
                editor.getButton(-3).setEnabled(true);
                field.setEnabled(true);
                status.setText(message+"。草稿已保留，不会自动重发。");
            };
            run(()->drafts.submit(api),ok->{
                if(!ok) { failure.accept("平台未接受弹幕，请核对权限、长度或发送频率"); return; }
                drafts.finish(true);
                field.setText("");
                editor.dismiss();
                info("平台已接收");
            },message->failure.accept(EXPIRED.equals(message)?message:"无法确认发送结果，请先检查直播间"));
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
            if (op.equals("login")) { login(); return; }
            if (busy) { info("正在处理，请稍候"); return; }
            if (op.equals("load")) { if (book==null) load(); else publish(); return; }
            if (op.equals("compose")) { compose(r); return; }
            if (blocked || book==null) { info("请从账号管理重新读取本机账号"); return; }
            switch(op) {
                case "manage": manage(); break;
                case "read": readFollows(r.getInt("page")); break;
                case "prefer": prefer(r.getLong("room")); break;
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
