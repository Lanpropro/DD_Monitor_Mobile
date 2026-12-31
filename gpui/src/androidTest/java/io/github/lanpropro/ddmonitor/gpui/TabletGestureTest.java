package io.github.lanpropro.ddmonitor.gpui;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Intent;
import android.content.pm.ApplicationInfo;
import android.os.Build;
import android.os.Bundle;
import android.os.SystemClock;
import android.util.Log;
import android.view.InputDevice;
import android.view.MotionEvent;
import android.view.View;

/** Replay G01 in the debug target's own window. Assertions on rendered frames are manual. */
public final class TabletGestureTest extends Instrumentation {
    private static final String TAG = "DDMGestureTest";
    private static final String TARGET = "io.github.lanpropro.ddmonitor.gpui";
    private Activity activity;
    private boolean dualFixture, accountFixture, endedFixture, webFixture;
    private int soakMinutes;

    @Override public void onCreate(Bundle args) {
        super.onCreate(args);
        webFixture = args != null && "web".equals(args.getString("fixture"));
        accountFixture = args != null && "account".equals(args.getString("fixture"));
        if (args != null && "four".equals(args.getString("fixture"))) {
            String minutes = args.getString("minutes");
            if ("1".equals(minutes) || "120".equals(minutes)) soakMinutes = Integer.parseInt(minutes);
        }
        endedFixture = args != null && "ended".equals(args.getString("fixture"));
        dualFixture = args != null && "dual".equals(args.getString("fixture"));
        start();
    }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            String target=webFixture?TARGET+".webtrial.check":TARGET;
            if ((!webFixture && !dualFixture && !accountFixture && !endedFixture && soakMinutes == 0) || !target.equals(getTargetContext().getPackageName())
                    || (getTargetContext().getApplicationInfo().flags & ApplicationInfo.FLAG_DEBUGGABLE) == 0
                    || !"ranchu".equals(Build.HARDWARE) || !"x86_64".equals(Build.SUPPORTED_ABIS[0])) {
                throw new IllegalStateException("Requires the x86_64 emulator debug app and -e fixture dual, ended, account, web (trial.check only) or four with -e minutes 1 or 120");
            }
            if (accountFixture) {
                AccountStoreTest.verify(getTargetContext());
                result.putString("stream","Isolated Android Keystore round trip and logout passed.");
                finish(Activity.RESULT_OK,result);
                return;
            }
            Intent intent = new Intent(Intent.ACTION_MAIN)
                .setClassName(target, TARGET + ".TabletActivity")
                .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_CLEAR_TASK);
            activity = startActivitySync(intent);
            waitForIdleSync();
            SystemClock.sleep(2800);
            if (webFixture) {
                WebLoginTest.verify(this,(TabletActivity)activity);
                result.putString("stream","WEB_OK: protected H5, guest, cancel, isolated identity, follows, send, rejection, stale room.");
                finish(Activity.RESULT_OK,result);
                return;
            }
            if (endedFixture) {
                requireFixtureWindow();
                EndedTest.verify(this, (TabletActivity) activity);
                result.putString("stream", "Ended stream released and rejoined. Other player retained.");
                finish(Activity.RESULT_OK, result);
                return;
            }
            if (soakMinutes > 0) {
                requireFixtureWindow();
                SoakTest.measure(this, (TabletActivity) activity, soakMinutes);
                result.putString("stream", "Sampling complete. Check each slot's logged measurements.");
                finish(Activity.RESULT_OK, result);
                return;
            }
            pair(110, 110);
            mark("solo", 1500);
            pair(110, 110);
            mark("solo_off", 550);
            doubleTap();
            mark("fullscreen", 900);
            pair(110, 240);
            mark("zoom", 2000);
            pair(240, 110);
            mark("reset", 850);
            doubleTap();
            mark("wall", 800);
            result.putString("stream", "Gesture replay complete. Inspect DDMVideo, DDMonitorGPUI and screenshots.");
            finish(Activity.RESULT_OK, result);
        } catch (RuntimeException e) {
            Log.e(TAG, "Gesture replay failed", e);
            result.putString("stream", e.toString());
            finish(Activity.RESULT_CANCELED, result);
        }
    }

    private void mark(String step, long waitMs) {
        Log.i(TAG, step);
        SystemClock.sleep(waitMs);
    }

    private void requireFixtureWindow() {
        boolean[] valid = {false};
        runOnMainSync(() -> {
            View root = activity.getWindow().getDecorView();
            // Only the read-only four-stream fixture has no pixel-based gestures.
            boolean reduced = soakMinutes > 0 && root.getWidth() == 1280 && root.getHeight() == 800
                && root.getResources().getDisplayMetrics().densityDpi == 160;
            boolean full = root.getWidth() == 2560 && root.getHeight() == 1600;
            valid[0] = activity.hasWindowFocus() && (full || reduced);
        });
        if (!valid[0]) throw new IllegalStateException("Expected a focused 2560x1600 tablet (1280x800 mdpi also allowed for four)");
    }

    private void doubleTap() {
        for (int i = 0; i < 2; ++i) {
            requireFixtureWindow();
            long start = SystemClock.uptimeMillis();
            send(start, MotionEvent.ACTION_DOWN, 1, 0);
            SystemClock.sleep(20);
            send(start, MotionEvent.ACTION_UP, 1, 0);
            SystemClock.sleep(55);
        }
    }

    private void pair(float startRadius, float endRadius) {
        requireFixtureWindow();
        long start = SystemClock.uptimeMillis();
        int second = 1 << MotionEvent.ACTION_POINTER_INDEX_SHIFT;
        send(start, MotionEvent.ACTION_DOWN, 1, startRadius);
        SystemClock.sleep(12);
        send(start, MotionEvent.ACTION_POINTER_DOWN | second, 2, startRadius);
        if (startRadius != endRadius) {
            for (int i = 1; i <= 10; ++i) {
                SystemClock.sleep(24);
                send(start, MotionEvent.ACTION_MOVE, 2, startRadius + (endRadius - startRadius) * i / 10);
            }
        }
        SystemClock.sleep(30);
        send(start, MotionEvent.ACTION_POINTER_UP | second, 2, endRadius);
        SystemClock.sleep(12);
        send(start, MotionEvent.ACTION_UP, 1, endRadius);
    }

    private void send(long start, int action, int count, float radius) {
        MotionEvent.PointerProperties[] pointers = new MotionEvent.PointerProperties[count];
        MotionEvent.PointerCoords[] coords = new MotionEvent.PointerCoords[count];
        for (int i = 0; i < count; ++i) {
            pointers[i] = new MotionEvent.PointerProperties();
            pointers[i].id = i;
            pointers[i].toolType = MotionEvent.TOOL_TYPE_FINGER;
            coords[i] = new MotionEvent.PointerCoords();
            coords[i].x = i == 0 ? 590 - radius : 590 + radius;
            coords[i].y = 405;
            coords[i].pressure = 1;
            coords[i].size = 0.05f;
        }
        MotionEvent e = MotionEvent.obtain(start, SystemClock.uptimeMillis(), action, count,
            pointers, coords, 0, 0, 1, 1, 0, 0, InputDevice.SOURCE_TOUCHSCREEN, 0);
        try {
            sendPointerSync(e);
        } finally {
            e.recycle();
        }
    }
}
