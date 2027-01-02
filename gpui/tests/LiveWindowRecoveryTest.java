package io.github.lanpropro.ddmonitor.gpui;

import static io.github.lanpropro.ddmonitor.gpui.LiveWindowRecovery.Action.*;

// Offline JVM regression. Times in milliseconds use the session's monotonic clock.
public final class LiveWindowRecoveryTest {
    private static void check(boolean ok, String label) {
        if (!ok) throw new AssertionError(label);
    }

    private static void observedTimeline() {
        // T01, room 30468649, generation 4. Six short buffers followed the CDN change.
        LiveWindowRecovery r = new LiveWindowRecovery();
        r.playingChanged(true);
        check(r.schedule(29091, 0, 2) == 300 && r.take(29391, true, false, false) == SEEK, "first seek");
        r.playingChanged(true);
        check(r.schedule(39970, 0, 2) == 600 && r.take(40570, true, false, false) == SEEK, "second seek");
        r.playingChanged(true);
        check(r.schedule(64185, 0, 2) == 500 && r.take(64687, true, false, false) == NEXT_CDN, "CDN fallback");
        r.playingChanged(true);
        for (int i = 0; i < 6; i++) {
            r.playingChanged(false);
            r.playingChanged(true);
        }
        check(r.schedule(97399, 1, 2) == 300 && r.take(97699, true, false, false) == SEEK,
            "recovered stream may seek again despite brief buffers");
        System.out.println("pass T01 timeline, 29091/39970/64185/97399 ms");
    }

    private static void limits() {
        LiveWindowRecovery r = new LiveWindowRecovery();
        check(r.schedule(0, 0, 1) == 300, "first retry");
        r.playingChanged(true);
        check(r.schedule(29999, 0, 1) == 600, "not yet 30 seconds");
        r.playingChanged(true);
        check(r.schedule(59998, 0, 1) == 0, "two tries exhausted");
        check(r.take(61000, true, false, false) == NONE, "no pending work after exhaustion");
        check(r.schedule(100000, 0, 1) == 0, "no playback, no new budget");
        r.playingChanged(true);
        r.playingChanged(false);
        check(r.schedule(130000, 0, 1) == 300, "exactly 30 seconds after previous failure");
        System.out.println("pass bounded retries and 30-second boundary");
    }

    private static void pausedAndClosed() {
        LiveWindowRecovery r = new LiveWindowRecovery();
        r.schedule(100, 0, 2);
        check(r.take(399, true, false, false) == NONE, "backoff");
        check(r.take(400, false, false, false) == NONE, "background");
        check(r.take(500, true, true, false) == NONE, "manual pause");
        check(r.take(600, true, false, true) == NONE, "page pause");
        check(r.take(700, true, false, false) == SEEK, "resume");
        check(r.take(800, true, false, false) == NONE, "only once");
        r.schedule(900, 0, 2);
        r.take(1500, true, false, false);
        r.schedule(1600, 0, 2);
        check(r.take(2100, false, false, false) == NONE, "no CDN restart in background");
        r.cancel();
        check(r.take(3100, true, false, false) == NONE, "released session");
        System.out.println("pass pause, background, resumption and cancellation");
    }

    public static void main(String[] args) {
        observedTimeline();
        limits();
        pausedAndClosed();
    }
}
