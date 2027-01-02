package io.github.lanpropro.ddmonitor.gpui;

import android.app.NativeActivity;
import android.graphics.PixelFormat;
import android.graphics.drawable.ColorDrawable;
import android.view.Gravity;
import android.view.WindowManager;
import android.widget.FrameLayout;

// NativeActivity renders the GPUI foreground above a separate media window.
abstract class TabletPlatform extends NativeActivity {
    static { System.loadLibrary("ddmonitor_gpui"); }

    void reportEvent(long id, int generation, String status) {
        TabletActivity.signal(id, generation, status);
    }

    void prepareVideoLayer() {
        getWindow().setBackgroundDrawable(new ColorDrawable(0));
        getWindow().setFormat(PixelFormat.TRANSLUCENT);
    }

    void attachVideoLayer(FrameLayout videos) {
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

    void detachVideoLayer(FrameLayout videos) {
        getWindowManager().removeViewImmediate(videos);
    }
}
