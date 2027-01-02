package io.github.lanpropro.ddmonitor.gpui;

import android.app.Instrumentation;
import android.os.SystemClock;
import androidx.media3.common.Player;
import java.lang.reflect.Field;
import java.util.Map;
import java.util.function.BooleanSupplier;

// Two muted public live rooms in the disposable test AVD. Inject only the end
// event. The subsequent room lookup and frames use the normal streaming path.
final class EndedTest {
    private static Object read(Object target, String name) {
        try {
            Field f = target.getClass().getDeclaredField(name);
            f.setAccessible(true);
            return f.get(target);
        } catch (ReflectiveOperationException e) {
            throw new IllegalStateException(e);
        }
    }

    private static void expect(Instrumentation test, BooleanSupplier check, long ms, String error) {
        long limit = SystemClock.elapsedRealtime() + ms;
        boolean[] ok = {false};
        do {
            test.runOnMainSync(() -> ok[0] = check.getAsBoolean());
            if (ok[0]) return;
            SystemClock.sleep(40);
        } while (SystemClock.elapsedRealtime() < limit);
        throw new IllegalStateException(error);
    }

    static void verify(Instrumentation test, TabletActivity activity) {
        VideoSession[] pair = new VideoSession[2];
        Object[] original = new Object[2];
        expect(test, () -> {
            Map<?,?> sessions = (Map<?,?>)read(activity,"sessions");
            if (sessions.size()!=2) return false;
            int i=0;
            for (Object s : sessions.values()) {
                VideoSession session = (VideoSession)s;
                if (session.wantsAudio() || !session.readyForPicture()) return false;
                pair[i] = session;
                original[i++] = read(session,"player");
            }
            pair[0].onPlaybackStateChanged(Player.STATE_ENDED);
            return true;
        }, 20000, "Two playing silent rooms required");
        expect(test, () -> read(pair[0],"player")==null && !pair[0].readyForPicture()
            && !pair[0].sample(SystemClock.elapsedRealtime(),0).has("fps"),
            850, "Last broadcast player retained while waiting");
        expect(test, () -> pair[0].readyForPicture() && read(pair[0],"player")!=original[0]
            && read(pair[1],"player")==original[1] && pair[1].readyForPicture()
            && !pair[0].wantsAudio() && !pair[1].wantsAudio(),
            20000, "Expected only the ended room to recreate its muted player");
    }
}
