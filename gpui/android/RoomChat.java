package io.github.lanpropro.ddmonitor.gpui;

import android.os.SystemClock;
import android.widget.FrameLayout;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

final class RoomChat implements BiliChat.Listener {
    private final TabletActivity host;
    private final FrameLayout clip;
    private final long id;
    private final int generation;
    private CommentLayer layer;
    private BiliChat subscription;
    private boolean scroll, floating;
    private long room;
    private String previousStyle = "", previousFilter = "";
    private float previousScale;
    private int clipWidth, clipHeight, imageWidth, imageHeight, controlsTop;
    private ChatFilter filter;
    private String state = "disabled";
    private long received;

    RoomChat(TabletActivity host,FrameLayout clip,long id,int generation) {
        this.host = host;
        this.clip = clip;
        this.id = id;
        this.generation = generation;
    }

    void update(JSONObject item, JSONObject options) throws JSONException {
        room = item.getLong("chatRoom");
        controlsTop = item.getInt("chatInset");
        scroll = item.getBoolean("comments");
        floating = item.getBoolean("floating");
        if (!scroll && !floating) {
            stop();
            return;
        }
        JSONObject rules = options.getJSONObject("filter");
        String key = rules.toString();
        if (!key.equals(previousFilter)) {
            filter = new ChatFilter(rules);
            previousFilter = key;
            if (layer != null) layer.clear();
        }
        if (scroll) {
            JSONObject style = options.getJSONObject("scroll");
            float dp = host.getResources().getDisplayMetrics().density;
            float scale = Math.min(1,Math.max(.62f,item.getInt("w")/(720f*dp)));
            if (layer == null) {
                layer = new CommentLayer(host);
                clip.addView(layer,-1,-1);
            }
            String next = style.toString();
            if (scale != previousScale || !next.equals(previousStyle)) {
                layer.configure(style,scale);
                previousScale = scale;
                previousStyle = next;
            }
            layout();
        } else removeLayer();
    }

    void fit(int width, int height, int w, int h) {
        clipWidth = width;
        clipHeight = height;
        imageWidth = Math.min(w,width);
        imageHeight = Math.min(h,height);
        layout();
    }

    private void layout() {
        if (layer==null || clipWidth<=0 || clipHeight<=0) return;
        int blackBar = (clipHeight-imageHeight)/2;
        int top = Math.max(controlsTop,blackBar);
        int height = Math.max(1,clipHeight-blackBar-top);
        FrameLayout.LayoutParams params = new FrameLayout.LayoutParams(imageWidth,height);
        params.leftMargin = (clipWidth-imageWidth)/2;
        params.topMargin = top;
        FrameLayout.LayoutParams old = (FrameLayout.LayoutParams)layer.getLayoutParams();
        if (old.width!=params.width || old.height!=params.height ||
            old.leftMargin!=params.leftMargin || old.topMargin!=params.topMargin) layer.setLayoutParams(params);
    }

    void sync(boolean visible, boolean online) {
        if (!visible || !online || !scroll && !floating) {
            if (subscription != null) stop();
            if (scroll || floating) status(!online ? "offline" : "paused");
            return;
        }
        if (subscription == null) {
            received = 0;
            subscription = new BiliChat(host.chatIo,room,this);
            subscription.start();
        }
    }

    private void removeLayer() {
        if (layer != null) {
            layer.clear();
            clip.removeView(layer);
            layer = null;
            previousStyle = "";
        }
    }

    private void stop() {
        if (subscription != null) {
            subscription.stop();
            subscription = null;
            if (layer != null) layer.clear();
        }
        if (!scroll) removeLayer();
        if (!scroll && !floating) status("disabled");
    }

    void release() {
        scroll = floating = false;
        stop();
    }

    @Override public void status(String next) {
        if (state.equals(next)) return;
        state = next;
        notifyUi(new JSONArray());
    }

    @Override public void receive(List<BiliPackets.Message> batch) {
        if (subscription == null || filter == null) return;
        JSONArray messages = new JSONArray();
        long now = SystemClock.elapsedRealtime();
        for (BiliPackets.Message m:batch) {
            if (!filter.accept(m,now)) continue;
            boolean highlighted = filter.highlight(m);
            if (scroll && layer!=null) layer.add(m,highlighted,now);
            if (floating) messages.put(new JSONArray().put(m.name).put(m.text).put(highlighted));
            received++;
        }
        if (received>0 && (!state.equals("live") || messages.length()>0)) {
            state = "live";
            notifyUi(messages);
        }
    }

    private void notifyUi(JSONArray messages) {
        try {
            JSONObject data = new JSONObject().put("state",state).put("messages",messages);
            TabletActivity.signal(id,generation,"chat:"+data);
        } catch (JSONException ignored) {}
    }
}
