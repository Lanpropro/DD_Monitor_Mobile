package io.github.lanpropro.ddmonitor.gpui;

// Per-session budget. A brief rebuffer is not another live-window failure.
final class LiveWindowRecovery {
    enum Action { NONE, SEEK, NEXT_CDN }
    private Action pending = Action.NONE;
    private long lastFailure, due;
    private int attempts;
    private boolean played;

    void playingChanged(boolean playing) {
        played |= playing;
    }

    long schedule(long now, int cdn, int cdnCount) {
        // A stalled stream must not regain retries just because its network calls took a long time.
        if (played && now - lastFailure >= 30000) attempts = 0;
        lastFailure = now;
        played = false;
        long delay;
        if (attempts < 2) {
            pending = Action.SEEK;
            delay = 300L * ++attempts;
        } else if (cdn + 1 < cdnCount) {
            pending = Action.NEXT_CDN;
            delay = 500L * (cdn + 1);
        } else {
            pending = Action.NONE;
            return 0;
        }
        due = now + delay;
        return delay;
    }

    // Keep a due retry until both the activity and the user's playback intent allow it.
    Action take(long now, boolean active, boolean paused, boolean pagePause) {
        if (now < due || !active || paused || pagePause) return Action.NONE;
        Action result = pending;
        pending = Action.NONE;
        return result;
    }

    void cancel() {
        pending = Action.NONE;
    }
}
