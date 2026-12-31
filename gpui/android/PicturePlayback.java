package io.github.lanpropro.ddmonitor.gpui;

import android.app.KeyguardManager;
import android.app.PictureInPictureParams;
import android.content.pm.PackageManager;
import android.os.PowerManager;
import android.util.Log;
import android.util.Rational;
import android.widget.Toast;
import java.util.Map;

// The system owns the mini window. Keep the same session and TextureView.
// Never write the temporary size, mute state or page state into the saved wall.
final class PicturePlayback {
    private final TabletActivity host;
    private final Map<Long,VideoSession> sessions;
    private VideoSession showing;
    long candidate;
    private boolean pendingFailure;

    PicturePlayback(TabletActivity host, Map<Long,VideoSession> sessions) {
        this.host=host;
        this.sessions=sessions;
    }

    boolean unlocked() {
        return host.getSystemService(PowerManager.class).isInteractive()
            && !host.getSystemService(KeyguardManager.class).isKeyguardLocked();
    }

    boolean open() { return showing!=null; }
    boolean permits(VideoSession s) { return showing==null || showing==s; }

    void request() {
        VideoSession s=sessions.get(candidate);
        if (pendingFailure || open() || s==null || !s.readyForPicture() || !unlocked()) return;
        boolean allowed=false;
        try {
            if (host.getPackageManager().hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)) {
                PictureInPictureParams params=new PictureInPictureParams.Builder()
                    .setAspectRatio(new Rational(16,9)).build();
                allowed=host.enterPictureInPictureMode(params);
            }
        } catch (RuntimeException unavailable) {
            Log.i(TabletActivity.TAG,"pip unavailable "+unavailable.getClass().getSimpleName());
        }
        if (allowed) enter(s);
        else {
            pendingFailure=true;
            Log.i(TabletActivity.TAG,"pip refused; pause on background");
        }
    }

    private void enter(VideoSession selected) {
        if (showing==selected) return;
        showing=selected;
        Log.i(TabletActivity.TAG,"pip enter session="+selected.session);
        TabletActivity.signal(0,0,"picture:enter");
        host.updatePlayback();
    }

    void changed(boolean inPicture) {
        if (inPicture) {
            VideoSession s=sessions.get(candidate);
            if (!open() && s!=null && s.readyForPicture()) enter(s);
        } else if (open()) {
            Log.i(TabletActivity.TAG,"pip exit session="+showing.session);
            showing=null;
            TabletActivity.signal(0,0,"picture:exit");
            host.updatePlayback();
        }
    }

    void resume() {
        if (!host.isInPictureInPictureMode()) changed(false);
        if (pendingFailure) {
            Toast.makeText(host,"系统未允许画中画，退到后台时已暂停",Toast.LENGTH_LONG).show();
            pendingFailure=false;
        }
    }

    void layout() {
        if (showing!=null) showing.resizePicture();
    }
}
