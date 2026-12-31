package io.github.lanpropro.ddmonitor.gpui;

import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import java.io.IOException;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Future;
import java.util.concurrent.TimeUnit;
import okhttp3.OkHttpClient;
import okhttp3.Request;
import okhttp3.Response;
import okhttp3.WebSocket;
import okhttp3.WebSocketListener;
import okio.ByteString;
import org.json.JSONArray;
import org.json.JSONObject;

// Single read-only subscription, shared by the scrolling and floating outputs.
final class BiliChat {
    interface Listener {
        void status(String state);
        void receive(List<BiliPackets.Message> batch);
    }

    private static final OkHttpClient CLIENT = new OkHttpClient.Builder()
        .connectTimeout(10,TimeUnit.SECONDS).readTimeout(12,TimeUnit.SECONDS)
        .followRedirects(false).retryOnConnectionFailure(false).build();
    private final long room;
    private final Listener output;
    private final ExecutorService io;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ArrayDeque<BiliPackets.Message> pending = new ArrayDeque<>();
    private Future<?> lookup;
    private WebSocket socket;
    private volatile int attempt;
    private int failures;
    private long lastPacket;
    private final Runnable pulse = this::heartbeat;

    BiliChat(ExecutorService io, long room, Listener output) {
        this.io = io;
        this.room = room;
        this.output = output;
    }

    void start() {
        final int token = ++attempt;
        output.status(failures == 0 ? "connecting" : "reconnecting");
        final int server = failures;
        lookup = io.submit(() -> {
            try {
                JSONObject data = BiliSource.request("/room/v1/Danmu/getConf?room_id="+room+"&platform=pc&player=web");
                JSONArray list = data.getJSONArray("host_server_list");
                JSONObject node = list.getJSONObject(server % list.length());
                String host = node.getString("host");
                if (!host.matches("[a-zA-Z0-9-]+(\\.[a-zA-Z0-9-]+)*\\.bilibili\\.com") || node.getInt("wss_port") != 443)
                    throw new IOException();
                String auth = new JSONObject().put("uid",0).put("roomid",room).put("protover",2)
                    .put("platform","web").put("type",2).put("key",data.getString("token")).toString();
                Request request = new Request.Builder().url("wss://"+host+"/sub")
                    .header("Origin","https://live.bilibili.com").build();
                main.post(() -> {
                    if (token != attempt) return;
                    socket = CLIENT.newWebSocket(request,new Connection(token,auth));
                    main.postDelayed(() -> {
                        if (token == attempt && lastPacket==0) failed(token,false);
                    },16000);
                });
            } catch (Exception error) {
                main.post(() -> failed(token,error instanceof SecurityException));
            }
        });
    }

    private void heartbeat() {
        if (socket == null) return;
        if (SystemClock.elapsedRealtime()-lastPacket>70000 ||
            !socket.send(ByteString.of(BiliPackets.packet(2,"{}")))) {
            failed(attempt,false);
        } else main.postDelayed(pulse,30000);
    }

    private void failed(int token, boolean denied) {
        if (token != attempt) return;
        stop();
        if (denied || failures>=3) {
            output.status(denied ? "denied" : "disconnected");
            return;
        }
        main.postDelayed(this::start,2000L << failures++);
        output.status("reconnecting");
    }

    void stop() {
        attempt++;
        if (lookup != null) lookup.cancel(true);
        main.removeCallbacksAndMessages(null);
        if (socket != null) socket.cancel();
        socket = null;
        lastPacket = 0;
        synchronized (pending) { pending.clear(); }
    }

    private final class Connection extends WebSocketListener implements BiliPackets.Sink {
        private final int token;
        private final String auth;
        private boolean ready;

        Connection(int token, String auth) { this.token = token; this.auth = auth; }

        @Override public void onOpen(WebSocket ws, Response response) {
            if (token!=attempt) { ws.cancel(); return; }
            ws.send(ByteString.of(BiliPackets.packet(7,auth)));
        }
        @Override public void onMessage(WebSocket ws, ByteString bytes) {
            if (token!=attempt || bytes.size()>1024*1024) return;
            try { BiliPackets.read(bytes.toByteArray(),this); }
            catch (IOException malformed) { main.post(() -> failed(token,false)); }
        }
        @Override public void onClosing(WebSocket ws, int code, String reason) {
            main.post(() -> failed(token,false));
        }
        @Override public void onFailure(WebSocket ws, Throwable cause, Response response) {
            boolean denied = response!=null && (response.code()==401 || response.code()==403);
            main.post(() -> failed(token,denied));
        }
        @Override public void authenticated(boolean ok) {
            if (ready) return;
            ready = ok;
            main.post(() -> {
                if (token!=attempt) return;
                if (!ok) { failed(token,true); return; }
                lastPacket = SystemClock.elapsedRealtime();
                output.status("connected");
                BiliChat.this.heartbeat();
                main.postDelayed(() -> { if (token==attempt) failures=0; },60000);
            });
        }
        @Override public void heartbeat() {
            main.post(() -> { if (token==attempt) lastPacket=SystemClock.elapsedRealtime(); });
        }
        @Override public void message(BiliPackets.Message m) {
            if (!ready) return;
            synchronized (pending) {
                if (token!=attempt) return;
                if (pending.isEmpty()) main.postDelayed(this::deliver,160);
                if (pending.size()>=24) pending.removeFirst();
                pending.addLast(m);
            }
        }
        private void deliver() {
            List<BiliPackets.Message> batch;
            synchronized (pending) {
                if (token!=attempt) return;
                batch = new ArrayList<>(pending);
                pending.clear();
            }
            lastPacket = SystemClock.elapsedRealtime();
            output.receive(batch);
        }
    }
}
