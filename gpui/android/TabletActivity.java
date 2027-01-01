package io.github.lanpropro.ddmonitor.gpui;

import android.app.NativeActivity;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.media.AudioAttributes;
import android.media.AudioFocusRequest;
import android.media.AudioManager;
import android.net.ConnectivityManager;
import android.net.Network;
import android.os.Bundle;
import android.os.Handler;
import android.graphics.PixelFormat;
import android.graphics.drawable.ColorDrawable;
import android.view.Gravity;
import android.view.KeyEvent;
import android.view.WindowManager;
import android.widget.FrameLayout;
import android.util.Log;
import java.util.HashMap;
import java.util.concurrent.Executors;
import java.util.concurrent.ExecutorService;
import org.json.JSONArray;
import org.json.JSONObject;

public final class TabletActivity extends NativeActivity {
    static { System.loadLibrary("ddmonitor_gpui"); }
    static final String TAG = "DDMVideo";
    final ExecutorService resolver = Executors.newFixedThreadPool(2);
    final ExecutorService chatIo = Executors.newFixedThreadPool(2);
    private final HashMap<Long, VideoSession> sessions = new HashMap<>();
    private FrameLayout videos;
    final LocalDocuments documents = new LocalDocuments(this);
    Diagnostics diagnostics;
    private boolean active, started, screenOff;
    private final PicturePlayback picture=new PicturePlayback(this,sessions);
    static native void signal(long id, int generation, String status);

    private ConnectivityManager connectivity;
    private boolean online;
    private int nextSession;
    private final ConnectivityManager.NetworkCallback connection = new ConnectivityManager.NetworkCallback() {
        @Override public void onAvailable(Network network) { networkState(true); }
        // The default callback already knows when no replacement is available.
        // A synchronous query here can still return the disappearing network.
        @Override public void onLost(Network network) { networkState(false); }
    };

    boolean connected() { return online; }

    private void networkState(boolean available) {
        if (isDestroyed() || online == available) return;
        online = available;
        Log.i(TAG,"network="+online);
        diagnostics.event(0,0,Timeline.Event.NETWORK,online?1:0);
        for (VideoSession session : sessions.values()) session.networkChanged(online);
    }

    private AudioManager audio;
    private AudioFocusRequest focus;
    private boolean requested, granted;
    private final BroadcastReceiver unplugged = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            String action=intent.getAction();
            if (AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(action) && requested) {
                silence();
            } else if (Intent.ACTION_SCREEN_OFF.equals(action) || Intent.ACTION_USER_PRESENT.equals(action)
                    || Intent.ACTION_SCREEN_ON.equals(action)) {
                screenOff=Intent.ACTION_SCREEN_OFF.equals(action) || !picture.unlocked();
                updatePlayback();
            }
        }
    };

    // The wall owns one focus request. Individual players must not steal it from one another.
    private void abandon() {
        if (requested) audio.abandonAudioFocusRequest(focus);
        requested = granted = false;
    }

    private void output() {
        for (VideoSession s : sessions.values()) s.allowSound(playing() && picture.permits(s) && granted);
    }

    private void silence() {
        abandon();
        output();
        signal(0,0,"silence");
    }

    private void focusChanged(int change) {
        if (!requested) return;
        Log.i(TAG,"audio focus="+change);
        if (change == AudioManager.AUDIOFOCUS_LOSS) {
            silence();
        } else {
            granted = change == AudioManager.AUDIOFOCUS_GAIN;
            output();
        }
    }

    void syncSound() {
        boolean needed = false;
        for (VideoSession s : sessions.values()) needed |= s.wantsAudio();
        if (!playing() || !needed) {
            abandon();
        } else if (!requested) {
            int result = audio.requestAudioFocus(focus);
            Log.i(TAG,"audio request="+result);
            if (result == AudioManager.AUDIOFOCUS_REQUEST_FAILED) {
                silence();
                return;
            }
            requested = true;
            granted = result == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
        }
        output();
    }

    private BiliCatalog catalog;
    private Accounts accounts;

    boolean canPost(long id, int generation, long room) {
        VideoSession s=sessions.get(id);
        return active && !screenOff && !picture.open() && s!=null && s.generation==generation && s.chatRoom==room;
    }

    // The viewer owns the short-lived target. Never change the system volume in this mode.
    private String volumeTarget;
    private int capturedKeys;

    @Override public boolean dispatchKeyEvent(KeyEvent event) {
        int code=event.getKeyCode();
        int bit=code==KeyEvent.KEYCODE_VOLUME_UP?1:code==KeyEvent.KEYCODE_VOLUME_DOWN?2:0;
        if(bit==0) return super.dispatchKeyEvent(event);
        if(event.getAction()==KeyEvent.ACTION_UP && (capturedKeys & bit)!=0) {
            capturedKeys &= ~bit;
            return true;
        }
        if(event.getAction()==KeyEvent.ACTION_DOWN) {
            if(event.getRepeatCount()==0) capturedKeys &= ~bit;
            if(active && !screenOff && !picture.open() && hasWindowFocus() && volumeTarget!=null) {
                capturedKeys |= bit;
                signal(0,0,"volume-key:"+volumeTarget+(bit==1?":up":":down"));
                return true;
            }
            if((capturedKeys & bit)!=0) return true;
        }
        return super.dispatchKeyEvent(event);
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if(!focused && volumeTarget!=null) {
            volumeTarget=null;
            signal(0,0,"cancel");
        }
    }

    public void tabletCommand(String data) {
        runOnUiThread(() -> {
            if (isDestroyed() || isFinishing()) return;
            if (data.startsWith("volume-target:")) {
                String token=data.substring("volume-target:".length());
                volumeTarget=active && hasWindowFocus() && !"0".equals(token)?token:null;
                return;
            }
            if ("local-hour".equals(data)) {
                signal(0,0,"local-hour:"+java.time.LocalTime.now().getHour());
                return;
            }
            if (data.startsWith("account:")) {
                if (accounts==null) accounts=new Accounts(this);
                accounts.command(data.substring(8));
                return;
            }
            if ("backup:open".equals(data) || "backup:save".equals(data)) {
                documents.backup("backup:open".equals(data));
                return;
            }
            if (data.startsWith("diagnostic:")) {
                diagnostics.command(data.substring(11));
                return;
            }
            if (data.startsWith("tap:")) {
                String[] fields = data.split(":");
                if (fields.length==3 && fields[2].matches("[0-9]{1,2}"))
                    diagnostics.tap(fields[1],Integer.parseInt(fields[2]));
                return;
            }
            if (!data.startsWith("{")) {
                TabletControls.apply(this, data);
                return;
            }
            if (catalog == null) catalog = new BiliCatalog(this, (token, json) -> signal(0, token, json));
            try {
                JSONObject request = new JSONObject(data);
                int token = request.getInt("token");
                if (request.has("room")) catalog.resolve(token, request.getLong("room"));
                else if (request.has("share")) catalog.resolveShare(token, request.getString("share"));
                else if (request.has("rooms")) catalog.refresh(token, request.getJSONArray("rooms"));
                else if (request.has("audience")) catalog.audience(token, request.optLong("audience"), request.optLong("uid"));
                else if (request.has("identities")) catalog.identify(token, request.getJSONArray("identities"));
                else if (request.has("url")) catalog.image(token, request.getString("url"), request.getBoolean("avatar"));
                else TabletControls.prompt(this, token, request);
            } catch (org.json.JSONException invalid) {
                Log.w(TAG, "Invalid catalog request");
            }
        });
    }

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        setVolumeControlStream(AudioManager.STREAM_MUSIC);
        diagnostics = new Diagnostics(this,sessions.values());
        connectivity = getSystemService(ConnectivityManager.class);
        online = connectivity.getActiveNetwork() != null;
        connectivity.registerDefaultNetworkCallback(connection,new Handler(getMainLooper()));
        audio = getSystemService(AudioManager.class);
        focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
            .setAudioAttributes(new AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MOVIE).build())
            .setAcceptsDelayedFocusGain(true)
            .setWillPauseWhenDucked(true)
            .setOnAudioFocusChangeListener(this::focusChanged).build();
        getWindow().setBackgroundDrawable(new ColorDrawable(0));
        getWindow().setFormat(PixelFormat.TRANSLUCENT);
        getWindow().getDecorView().post(this::attachVideos);
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::routeBack);
        }
    }

    @Override public void onConfigurationChanged(android.content.res.Configuration config) {
        super.onConfigurationChanged(config);
        if (accounts!=null) accounts.resize();
        diagnostics.event(0,0,Timeline.Event.ROTATION,config.orientation);
    }

    @Override protected void onActivityResult(int code, int outcome, Intent data) {
        if (!documents.result(code,outcome,data)) super.onActivityResult(code,outcome,data);
    }

    @Override public void onBackPressed() { routeBack(); }

    private boolean handlesBack;
    private void routeBack() {
        if (handlesBack) signal(0,0,"back");
        else moveTaskToBack(true);
    }

    private void attachVideos() {
        if (isDestroyed() || videos != null) return;
        videos = new FrameLayout(this);
        videos.setBackgroundColor(0xff101114);
        videos.addOnLayoutChangeListener((v,l,t,r,b,ol,ot,or,ob) -> picture.layout());
        WindowManager.LayoutParams params = new WindowManager.LayoutParams(
            -1, -1, WindowManager.LayoutParams.TYPE_APPLICATION_MEDIA,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE | WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE
                | WindowManager.LayoutParams.FLAG_LAYOUT_IN_SCREEN | WindowManager.LayoutParams.FLAG_HARDWARE_ACCELERATED,
            PixelFormat.OPAQUE);
        params.gravity = Gravity.TOP | Gravity.START;
        params.token = getWindow().getDecorView().getWindowToken();
        if (android.os.Build.VERSION.SDK_INT >= 30) params.setFitInsetsTypes(0);
        getWindowManager().addView(videos,params);
    }

    // Called only on wall changes, never for individual frames.
    public void updateWall(String snapshot) {
        runOnUiThread(() -> {
            if (isDestroyed()) return;
            try {
                attachVideos();
                JSONObject request = new JSONObject(snapshot);
                if (picture.open()) return;
                handlesBack = request.getBoolean("back");
                picture.candidate = request.optLong("picture",0);
                JSONArray items = request.getJSONArray("outputs");
                HashMap<Long,VideoSession> old = new HashMap<>(sessions);
                for(int i=0; i<items.length(); i++) {
                    JSONObject item = items.getJSONObject(i);
                    long id = item.getLong("id");
                    int generation = item.getInt("generation");
                    VideoSession session = old.remove(id);
                    if (session == null || session.generation != generation) {
                        if (session != null) session.release();
                        session = new VideoSession(this, videos, id, generation, ++nextSession, item.getInt("slot"), items.length());
                        sessions.put(id,session);
                        session.start(item.getLong("room"), item.getInt("qn"));
                    }
                    session.update(item,request.getJSONObject("chat"),playing());
                }
                for(VideoSession s: old.values()) {
                    sessions.remove(s.id);
                    s.release();
                }
                syncSound();
                getWindow().getDecorView().setKeepScreenOn(playing() && !sessions.isEmpty());
            } catch (Exception e) {
                Log.e(TAG,"Wall update failed: "+e.getClass().getSimpleName());
            }
        });
    }

    boolean interactive() { return active && !screenOff && !picture.open() && picture.unlocked(); }

    private void requestPicture() {
        if (active && (accounts==null || !accounts.protectedWindow())) picture.request();
    }

    @Override public boolean onPictureInPictureRequested() {
        requestPicture();
        return true;
    }

    @Override protected void onUserLeaveHint() {
        super.onUserLeaveHint();
        requestPicture();
    }

    @Override public void onPictureInPictureModeChanged(boolean enabled, android.content.res.Configuration config) {
        super.onPictureInPictureModeChanged(enabled,config);
        // Expanding PiP can report false before onResume. Keep the visible
        // stream running across that transition. onStop always suspends it.
        if (enabled || !started || active) picture.changed(enabled);
    }

    private boolean playing() {
        return started && !screenOff && (active || picture.open());
    }

    void updatePlayback() {
        boolean allowed=playing();
        for (VideoSession s:sessions.values()) {
            s.pictureMode(picture.open(),picture.permits(s));
            s.foreground(allowed && picture.permits(s));
        }
        syncSound();
        getWindow().getDecorView().setKeepScreenOn(allowed && !sessions.isEmpty());
    }

    @Override protected void onStart() {
        super.onStart();
        started=true;
        screenOff=!picture.unlocked();
        IntentFilter filter = new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        filter.addAction(Intent.ACTION_SCREEN_OFF);
        filter.addAction(Intent.ACTION_USER_PRESENT);
        filter.addAction(Intent.ACTION_SCREEN_ON);
        if (android.os.Build.VERSION.SDK_INT >= 33) registerReceiver(unplugged,filter,RECEIVER_NOT_EXPORTED);
        else registerReceiver(unplugged,filter);
        updatePlayback();
    }

    @Override protected void onPause() {
        volumeTarget=null;
        capturedKeys=0;
        signal(0, 0, "cancel");
        signal(0, 0, "background");
        active = false;
        diagnostics.event(0,0,Timeline.Event.ACTIVE,0);
        if (!picture.unlocked()) screenOff=true;
        updatePlayback();
        super.onPause();
    }

    @Override protected void onStop() {
        started=false;
        updatePlayback();
        unregisterReceiver(unplugged);
        super.onStop();
    }

    @Override protected void onResume() {
        super.onResume();
        screenOff=!picture.unlocked();
        active = true;
        picture.resume();
        diagnostics.event(0,0,Timeline.Event.ACTIVE,1);
        signal(0, 0, "foreground");
        if (playing()) {
            for(VideoSession s:sessions.values()) if (picture.permits(s)) s.resumeOutput();
        }
        syncSound();
        getWindow().getDecorView().setKeepScreenOn(playing() && !sessions.isEmpty());
    }

    @Override protected void onDestroy() {
        connectivity.unregisterNetworkCallback(connection);
        for(VideoSession s:sessions.values()) s.release();
        sessions.clear();
        if (accounts!=null) accounts.close();
        diagnostics.close();
        documents.close();
        abandon();
        if (catalog != null) catalog.close();
        resolver.shutdownNow();
        chatIo.shutdownNow();
        if (videos != null) getWindowManager().removeViewImmediate(videos);
        super.onDestroy();
    }
}
