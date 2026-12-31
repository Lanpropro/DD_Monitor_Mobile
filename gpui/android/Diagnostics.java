package io.github.lanpropro.ddmonitor.gpui;

import android.app.AlertDialog;
import android.os.Build;
import android.os.Debug;
import android.os.Handler;
import android.os.PowerManager;
import android.os.SystemClock;
import android.widget.ArrayAdapter;
import android.widget.ListView;
import java.nio.charset.StandardCharsets;
import java.util.Collection;
import org.json.JSONArray;
import org.json.JSONObject;
import static io.github.lanpropro.ddmonitor.gpui.Timeline.Event.*;

final class Diagnostics {
    private final Timeline timeline = new Timeline();
    private final TabletActivity host;
    private final Collection<VideoSession> players;
    private final Handler handler;
    private final Runnable tick = this::sample;
    private int created, released;
    private long previous;
    private String notice = "";

    Diagnostics(TabletActivity host, Collection<VideoSession> players) {
        this.host = host;
        this.players = players;
        handler = new Handler(host.getMainLooper());
    }

    void event(int session, int slot, Timeline.Event event, long... fields) {
        if (!timeline.active()) return;
        if (event == CREATE) created++;
        else if (event == RELEASE) released++;
        timeline.record(SystemClock.elapsedRealtime(), session, slot, event, fields);
    }

    void state(int session, int slot, String state) {
        if (timeline.active()) timeline.playback(SystemClock.elapsedRealtime(),session,slot,state);
    }

    void tap(String action, int slot) {
        if (!timeline.active()) return;
        int target = 0;
        for (VideoSession s : players) {
            if (s.slot == slot) target = s.session;
        }
        timeline.tap(SystemClock.elapsedRealtime(),target,slot,action);
    }

    private void reportStatus(JSONArray samples) {
        try {
            JSONObject status = new JSONObject().put("active",timeline.active())
                .put("count",timeline.size()).put("message",notice).put("samples",samples);
            TabletActivity.signal(0,0,"diagnostics:"+status);
        } catch (org.json.JSONException ignored) {}
    }

    private void sample() {
        if (!timeline.active()) return;
        handler.removeCallbacks(tick);
        long now = SystemClock.elapsedRealtime();
        JSONArray info = new JSONArray();
        for (VideoSession s : players) info.put(s.sample(now,previous));
        int thermal = Build.VERSION.SDK_INT >= 29
            ? host.getSystemService(PowerManager.class).getCurrentThermalStatus() : -1;
        event(0,0,SYSTEM,Debug.getPss(),thermal,players.size(),created,released);
        reportStatus(info);
        previous = now;
        handler.postDelayed(tick,5000);
    }

    void command(String action) {
        switch (action) {
            case "begin":
                if (timeline.active()) return;
                int build = 0;
                try {
                    build = host.getPackageManager().getPackageInfo(host.getPackageName(),0).versionCode;
                } catch (android.content.pm.PackageManager.NameNotFoundException ignored) {}
                timeline.begin(SystemClock.elapsedRealtime(),build,Build.VERSION.SDK_INT,
                    host.getResources().getConfiguration().smallestScreenWidthDp >= 600);
                created = released = 0;
                previous = 0;
                event(0,0,NETWORK,host.connected()?1:0);
                notice = "正在本机采样";
                sample();
                break;
            case "mark":
                if (!timeline.active()) return;
                event(0,0,MARK);
                notice = "已标记当前时间";
                sample();
                break;
            case "stop":
                if (!timeline.active()) return;
                sample();
                handler.removeCallbacks(tick);
                timeline.end(SystemClock.elapsedRealtime());
                notice = "采样已停止，记录仅保留在内存中";
                reportStatus(null);
                break;
            case "preview":
                if (!timeline.active() && timeline.size() > 0) preview();
                break;
            case "clear":
                if (timeline.active()) return;
                timeline.clear();
                notice = "已清除本次记录";
                reportStatus(null);
                break;
        }
    }

    String report() {
        return timeline.report();
    }

    private void preview() {
        String report = report();
        ListView lines = new ListView(host);
        lines.setAdapter(new ArrayAdapter<>(host,android.R.layout.simple_list_item_1,timeline.preview()));
        lines.setSelection(Math.max(0,lines.getCount()-8));
        new AlertDialog.Builder(host).setTitle("诊断记录 · " + timeline.size() + " 条")
            .setView(lines).setNegativeButton("返回", null)
            .setPositiveButton("另存为文件", (d,which) -> host.documents.save(
                "DDMonitor-diagnostics.txt","text/plain",report.getBytes(StandardCharsets.UTF_8),
                result -> { notice = result; reportStatus(null); })).show();
    }

    void close() {
        handler.removeCallbacks(tick);
        timeline.clear();
    }
}
