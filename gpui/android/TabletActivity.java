package io.github.lanpropro.ddmonitor.gpui;

import android.app.NativeActivity;
import android.os.Bundle;
import android.graphics.PixelFormat;
import android.graphics.drawable.ColorDrawable;
import android.view.Gravity;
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
    private final HashMap<Integer, VideoSession> sessions = new HashMap<>();
    private FrameLayout videos;
    private boolean active;
    static native void signal(int id, int generation, String status);

    @Override protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().setBackgroundDrawable(new ColorDrawable(0));
        getWindow().setFormat(PixelFormat.TRANSLUCENT);
        getWindow().getDecorView().post(this::attachVideos);
        if (android.os.Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::routeBack);
        }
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
                handlesBack = request.getBoolean("back");
                JSONArray items = request.getJSONArray("outputs");
                HashMap<Integer,VideoSession> old = new HashMap<>(sessions);
                for(int i=0; i<items.length(); i++) {
                    JSONObject item = items.getJSONObject(i);
                    int id = item.getInt("id");
                    int generation = item.getInt("generation");
                    VideoSession session = old.remove(id);
                    if (session == null || session.generation != generation) {
                        if (session != null) session.release();
                        session = new VideoSession(this, videos, id, generation);
                        sessions.put(id,session);
                        session.start(item.getLong("room"), item.getInt("qn"));
                    }
                    session.update(item,active);
                }
                for(VideoSession s: old.values()) {
                    sessions.remove(s.id);
                    s.release();
                }
                getWindow().getDecorView().setKeepScreenOn(active && !sessions.isEmpty());
            } catch (Exception e) {
                Log.e(TAG,"Wall update failed: "+e.getClass().getSimpleName());
            }
        });
    }

    @Override protected void onPause() {
        active = false;
        for(VideoSession s:sessions.values()) s.foreground(false);
        super.onPause();
    }

    @Override protected void onResume() {
        super.onResume();
        active = true;
        for(VideoSession s:sessions.values()) s.resumeOutput();
    }

    @Override protected void onDestroy() {
        for(VideoSession s:sessions.values()) s.release();
        sessions.clear();
        resolver.shutdownNow();
        if (videos != null) getWindowManager().removeViewImmediate(videos);
        super.onDestroy();
    }
}
