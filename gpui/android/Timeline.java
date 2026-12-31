package io.github.lanpropro.ddmonitor.gpui;

import java.util.ArrayDeque;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Set;

// Reports accept enumerated events and measurements only, never arbitrary log lines.
final class Timeline {
    static final int LIMIT = 2048;
    private static final Set<String> STATES = new HashSet<>(Arrays.asList(
        "checking","offline","waiting","loading","denied","unavailable","retry","error","decoder","frame"));
    private static final Set<String> ACTIONS = new HashSet<>(Arrays.asList(
        "Pause","Sound","Refresh","Quality","Remove","Fullscreen","Follow","Page","Control","Layout","Move","Audio","Mark"));
    private final ArrayDeque<String> lines = new ArrayDeque<>();
    private boolean active;
    private long origin;
    private int discarded;
    private String header = "";

    enum Event {
        NETWORK, ACTIVE, ROTATION, MARK, STOP, CREATE, RELEASE, BIND, INTENT,
        REQUEST, RESOLVED, LOOKUP_FAILED, PLAYER_ERROR, BUFFERING, PLAYING,
        RECOVER_LIVE, RETRY_SOURCE, RETRY_CDN, VIDEO, AUDIO, OUTPUT, SYSTEM
    }

    boolean active() { return active; }
    int size() { return lines.size(); }

    void begin(long now, int build, int api, boolean tablet) {
        clear();
        origin = now;
        active = true;
        header = "DD Monitor Android build=" + build + " api=" + api + " tablet=" + tablet
            + " platform=bili\nms\tsession\tslot\tevent\tvalues\n";
    }

    void clear() {
        active = false;
        lines.clear();
        discarded = 0;
        header = "";
    }

    void end(long now) {
        record(now,0,0,Event.STOP);
        active = false;
    }

    private void add(long now, int session, int slot, String event, long... values) {
        if (!active) return;
        StringBuilder text = new StringBuilder().append(Math.max(0,now-origin)).append('\t')
            .append(session).append('\t').append(slot).append('\t').append(event);
        for (long v : values) text.append('\t').append(v);
        if (lines.size() >= LIMIT) {
            lines.removeFirst();
            discarded++;
        }
        lines.addLast(text.toString());
    }

    void record(long now, int session, int slot, Event event, long... values) {
        add(now,session,slot,event.name(),values);
    }

    void playback(long now, int session, int slot, String state) {
        if (STATES.contains(state)) add(now,session,slot,state);
    }

    void tap(long now, int session, int slot, String action) {
        if (ACTIONS.contains(action)) add(now,session,slot,"TAP_" + action);
    }

    String[] preview() {
        java.util.ArrayList<String> rows = new java.util.ArrayList<>();
        if (discarded > 0) rows.add("已滚动移除 " + discarded + " 条旧记录");
        for (String line : lines) {
            String[] f = line.split("\t");
            String prefix = f[0] + " ms　" + ("0".equals(f[2]) ? "全局" : "第 " + f[2] + " 格 · #" + f[1]) + "　";
            String detail;
            try {
                switch (f[3]) {
                case "MARK": detail = "已标记问题"; break;
                case "STOP": detail = "停止采样"; break;
                case "NETWORK": detail = f[4].equals("1") ? "网络已连接" : "网络断开"; break;
                case "ACTIVE": detail = f[4].equals("1") ? "回到前台" : "进入后台"; break;
                case "REQUEST": detail = "请求播放源 · 第 " + f[5] + " 次 · QN " + f[6]; break;
                case "RESOLVED": detail = "解析用时 " + f[5] + " ms · QN " + f[6] + (f[7].equals("1") ? " · HLS" : " · FLV"); break;
                case "BIND": detail = "输出区域 " + f[4] + " × " + f[5]; break;
                case "frame": detail = "首帧已送达"; break;
                case "RETRY_SOURCE": detail = "重新获取播放源"; break;
                case "RETRY_CDN": detail = "切换线路"; break;
                case "PLAYER_ERROR": detail = "播放器错误 " + f[4]; break;
                case "BUFFERING": detail = "开始缓冲 · 第 " + f[4] + " 次"; break;
                case "OUTPUT": detail = f[4] + " × " + f[5] + " · 已输出 " + f[7] + " 帧 · 丢 " + f[8] + " 帧 · 缓冲 " + f[10] + " ms"; break;
                case "SYSTEM": detail = "内存 " + Long.parseLong(f[4])/1024 + " MiB · 热状态 " + f[5] + " · " + f[6] + " 路会话"; break;
                default: detail = line.substring(line.indexOf(f[3])).replace("\t"," · ");
                }
            } catch (IndexOutOfBoundsException incomplete) {
                detail = f[3];
            }
            rows.add(prefix + detail);
        }
        return rows.toArray(new String[0]);
    }

    String report() {
        if (lines.isEmpty()) return "";
        return header + String.join("\n",lines) + "\ndiscarded=" + discarded + "\n";
    }
}
