package io.github.lanpropro.ddmonitor.gpui;

// One retry budget per playback session. Only the main thread mutates it.
final class Reconnect {
    enum Step { NONE, CDN, RESOLVE }
    private Step next = Step.NONE;
    private long due;
    private int attempts;
    private long playingSince = -1;
    private boolean exhausted;

    void playing(long now, boolean playing) {
        if (playingSince >= 0 && now - playingSince >= 30000) attempts = 0;
        playingSince = playing ? now : -1;
    }

    void failed(long now, boolean connected, int cdn, int cdnCount) {
        playing(now, false);
        if (!connected) {
            next = Step.RESOLVE;
            due = now;
        } else if (cdn + 1 < cdnCount) {
            next = Step.CDN;
            due = now + (cdn + 1) * 500L;
        } else if (attempts < 3) {
            next = Step.RESOLVE;
            due = now + (1500L << attempts++);
        } else {
            next = Step.NONE;
            exhausted = true;
        }
    }

    // Only a real transition from offline may restart an exhausted session.
    boolean restored(long now) {
        if (next == Step.NONE && !exhausted) return false;
        exhausted = false;
        attempts = 0;
        next = Step.RESOLVE;
        due = now;
        return true;
    }

    boolean pending() { return next != Step.NONE; }

    long delay(long now) { return Math.max(0, due - now); }

    Step take(long now, boolean connected, boolean active, boolean paused, boolean pagePause) {
        if (!connected || !active || paused || pagePause || now < due) return Step.NONE;
        Step result = next;
        next = Step.NONE;
        return result;
    }
}
