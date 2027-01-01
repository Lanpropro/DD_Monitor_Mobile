package io.github.lanpropro.ddmonitor.gpui;

import android.graphics.drawable.ColorDrawable;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import io.flutter.embedding.android.FlutterActivity;
import io.flutter.embedding.android.RenderMode;
import io.flutter.embedding.android.TransparencyMode;
import io.flutter.embedding.engine.FlutterEngine;
import io.flutter.plugin.common.MethodChannel;

abstract class TabletPlatform extends FlutterActivity {
    private MethodChannel channel;

    abstract void updateWall(String snapshot);
    abstract void tabletCommand(String command);

    @Override public RenderMode getRenderMode() { return RenderMode.texture; }
    @Override public TransparencyMode getTransparencyMode() { return TransparencyMode.transparent; }

    // TabletActivity already routes system back to the current wall or overlay.
    @Override public void setFrameworkHandlesBack(boolean handlesBack) {}

    @Override public void configureFlutterEngine(FlutterEngine engine) {
        super.configureFlutterEngine(engine);
        channel = new MethodChannel(engine.getDartExecutor().getBinaryMessenger(), WallChannel.NAME);
        channel.setMethodCallHandler(new WallChannel(
            getFilesDir().getAbsolutePath(), this::updateWall, this::tabletCommand));
    }

    @Override public void cleanUpFlutterEngine(FlutterEngine engine) {
        if (channel != null) {
            channel.setMethodCallHandler(null);
            channel = null;
        }
        super.cleanUpFlutterEngine(engine);
    }

    void reportEvent(long id, int generation, String status) {
        runOnUiThread(() -> {
            if (channel != null && !isDestroyed()) {
                channel.invokeMethod("event", WallChannel.event(id, generation, status));
            }
        });
    }

    void prepareVideoLayer() {
        getWindow().setBackgroundDrawable(new ColorDrawable(0xff101114));
    }

    // TextureView and Flutter share one content rectangle, including in PiP.
    // Keep the Flutter view on top to receive every gesture.
    void attachVideoLayer(FrameLayout videos) {
        ViewGroup content = findViewById(android.R.id.content);
        content.addView(videos, 0, new FrameLayout.LayoutParams(
            ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT));
    }

    void detachVideoLayer(FrameLayout videos) {
        if (videos.getParent() instanceof ViewGroup) {
            ((ViewGroup) videos.getParent()).removeView(videos);
        }
    }
}
