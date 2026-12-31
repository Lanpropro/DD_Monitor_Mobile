package io.github.lanpropro.ddmonitor.gpui;

import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import android.view.Gravity;
import android.view.TextureView;
import android.widget.FrameLayout;
import androidx.media3.common.C;
import androidx.media3.common.MediaItem;
import androidx.media3.common.MimeTypes;
import androidx.media3.common.PlaybackException;
import androidx.media3.common.Player;
import androidx.media3.common.Tracks;
import androidx.media3.common.VideoSize;
import androidx.media3.datasource.DefaultHttpDataSource;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory;
import org.json.JSONObject;
import java.util.concurrent.Future;

final class VideoSession implements Player.Listener {
    final long id;
    final int generation;
    private final TabletActivity activity;
    private final FrameLayout parent;
    private final FrameLayout clip;
    private final TextureView texture;
    private final StereoChannel channel = new StereoChannel();
    private final Handler main = new Handler(Looper.getMainLooper());
    private final long started = SystemClock.elapsedRealtime();
    private Future<?> lookup;
    private BiliSource source;
    private ExoPlayer player;
    private boolean closed, paused, pagePause, audioOnly, active;
    private float volume, zoom = 1;
    private long room;
    private int quality;
    private boolean waiting;
    private final Runnable checkRoom = () -> {
        if (!closed && active && waiting) start(room,quality);
    };
    private int x, y, width, height, cdn;
    private final LiveWindowRecovery recovery = new LiveWindowRecovery();
    private boolean waitingForStill, restoreStillWhenVisible;
    private final Runnable recoverLive = this::recoverLiveWindow;
    private float aspect = 16f / 9f;

    VideoSession(TabletActivity activity, FrameLayout parent, long id, int generation) {
        this.id = id;
        this.generation = generation;
        this.activity = activity;
        this.parent = parent;
        clip = new FrameLayout(activity);
        texture = new TextureView(activity);
        clip.addView(texture,1,1);
        parent.addView(clip,1,1);
    }

    private void trace(String event) {
        Log.i(TabletActivity.TAG,"session="+id+" gen="+generation+" ms="+
            (SystemClock.elapsedRealtime()-started)+" "+event);
    }

    private void emit(String state) {
        if (closed) return;
        trace(state);
        try {
            JSONObject event = new JSONObject().put("state",state);
            if (source != null) event.put("current",source.current).put("qualities",source.qualities);
            TabletActivity.signal(id,generation,event.toString());
        } catch (org.json.JSONException e) {
            trace("invalid event");
        }
    }

    void start(long room, int qn) {
        waiting = false;
        main.removeCallbacks(checkRoom);
        this.room = room;
        quality = qn;
        emit("checking");
        lookup = activity.resolver.submit(() -> {
            try {
                BiliSource result = BiliSource.resolve(room,qn);
                main.post(() -> {
                    if (closed) return;
                    if (result == null) {
                        source = null;
                        cdn = 0;
                        waiting = true;
                        emit("waiting");
                        if (active) main.postDelayed(checkRoom,60000);
                        activity.syncSound();
                        return;
                    }
                    source = result;
                    trace("resolved qn="+source.current+" hls="+source.hls);
                    play();
                });
            } catch (Exception e) {
                trace("lookup failed "+e.getClass().getSimpleName());
                main.post(() -> emit("error"));
            }
        });
    }

    private void play() {
        if (player == null) {
            DefaultHttpDataSource.Factory http = new DefaultHttpDataSource.Factory().setUserAgent(BiliSource.PLAYER_UA);
            player = new ExoPlayer.Builder(activity,channel.renderers(activity))
                .setMediaSourceFactory(new DefaultMediaSourceFactory(activity).setDataSourceFactory(http)).build();
            player.addListener(this);
            player.setVideoTextureView(texture);
            trace("player="+System.identityHashCode(player));
        }
        emit("loading");
        // No audible output before the saved mix and shared focus are applied.
        player.setVolume(0);
        setTracks();
        player.setMediaItem(new MediaItem.Builder().setUri(source.urls.get(cdn))
            .setMimeType(source.hls ? MimeTypes.APPLICATION_M3U8 : MimeTypes.VIDEO_FLV).build());
        player.prepare();
        foreground(active);
        activity.syncSound();
    }

    void update(JSONObject item, boolean foreground) throws Exception {
        x = item.getInt("x");
        y = item.getInt("y");
        width = item.getInt("w");
        height = item.getInt("h");
        zoom = (float)item.getDouble("zoom");
        fit();
        boolean wasPagePaused = pagePause;
        paused = item.getBoolean("paused");
        pagePause = item.getBoolean("pagePause");
        volume = item.getBoolean("audible") ? item.getInt("volume") / 100f : 0;
        channel.route = item.getString("channel");
        boolean only = item.getBoolean("audioOnly");
        if (only != audioOnly) {
            audioOnly = only;
            if (player != null) setTracks();
        }
        if (wasPagePaused && !pagePause && !paused && player != null && player.isCurrentMediaItemLive()) {
            player.seekToDefaultPosition();
        }
        if (!paused) restoreStillWhenVisible = false;
        if (paused && audioOnly) {
            restoreStillWhenVisible = true;
            waitingForStill = false;
        }
        if (active && width > 0 && restoreStillWhenVisible) restoreStill();
        if (!wantsAudio()) allowSound(false);
        foreground(foreground);
    }

    private void setTracks() {
        player.setTrackSelectionParameters(player.getTrackSelectionParameters().buildUpon()
            .setTrackTypeDisabled(C.TRACK_TYPE_VIDEO,audioOnly).build());
        trace("videoDisabled="+audioOnly);
    }

    boolean wantsAudio() {
        return active && !closed && !pagePause && !paused && volume > 0 &&
            player != null && source != null && player.getPlayerError() == null;
    }

    void allowSound(boolean allowed) {
        if (player == null) return;
        float gain = allowed && wantsAudio() ? volume : 0;
        if (player.getVolume() != gain) player.setVolume(gain);
        trace("output="+player.getVolume()+" channel="+channel.route+" player="+System.identityHashCode(player));
    }

    private void fit() {
        // Hide the output without resizing the SurfaceTexture to a 1x1 buffer.
        // A paused player may have no additional frame to submit when the wall returns.
        if (width <= 0 || height <= 0) {
            clip.setAlpha(0);
            return;
        }
        int w = Math.max(1, Math.round(zoom * Math.min(width, height * aspect)));
        int h = Math.max(1, Math.round(zoom * Math.min(height, width / aspect)));
        FrameLayout.LayoutParams bounds = new FrameLayout.LayoutParams(width,height);
        bounds.leftMargin = x;
        bounds.topMargin = y;
        clip.setAlpha(1);
        clip.setLayoutParams(bounds);
        texture.setLayoutParams(new FrameLayout.LayoutParams(w,h,Gravity.CENTER));
        trace("rect="+x+","+y+","+width+","+height+" image="+w+"x"+h);
    }

    void resumeOutput() {
        if (paused) {
            restoreStillWhenVisible = true;
            if (width > 0) restoreStill();
        }
        foreground(true);
    }

    // Re-enable a still frame after releasing the video track or suspending the Activity.
    // A manual pause must not set playWhenReady, even while restoring a lost buffer.
    private void restoreStill() {
        restoreStillWhenVisible = false;
        if (source != null && player != null && player.isCurrentMediaItemLive()) {
            waitingForStill = true;
            player.seekToDefaultPosition();
            trace("restore paused output");
            main.postDelayed(() -> {
                if (closed || !active || !paused || !waitingForStill || source == null
                    || player.getPlayerError() != null) return;
                if (width == 0 || audioOnly) {
                    restoreStillWhenVisible = true;
                    return;
                }
                trace("rebind paused output");
                waitingForStill = false;
                player.stop();
                player.seekToDefaultPosition();
                player.prepare();
            }, 1300);
        }
    }

    void foreground(boolean value) {
        boolean resumed = !active && value;
        active = value;
        if (!active) main.removeCallbacks(checkRoom);
        if (resumed && waiting) checkRoom.run();
        if (!active || !paused) waitingForStill = false;
        if (player == null) return;
        if (resumed && source != null && !paused && !pagePause && player.isCurrentMediaItemLive()) player.seekToDefaultPosition();
        player.setPlayWhenReady(active && !paused && !pagePause);
        recoverLiveWindow();
        trace("foreground="+active+" paused="+paused+" pagePause="+pagePause+" audioOnly="+audioOnly);
    }

    @Override public void onTracksChanged(Tracks tracks) {
        trace("tracks audio="+tracks.isTypeSelected(C.TRACK_TYPE_AUDIO)
            +" video="+tracks.isTypeSelected(C.TRACK_TYPE_VIDEO)+" player="+System.identityHashCode(player));
    }
    @Override public void onVideoSizeChanged(VideoSize size) {
        if (size.width>0 && size.height>0) {
            aspect = size.width*size.pixelWidthHeightRatio/size.height;
            trace("video="+size.width+"x"+size.height);
            fit();
        }
    }

    @Override public void onRenderedFirstFrame() {
        waitingForStill = false;
        trace("surface="+texture.isAvailable()+" view="+texture.getWidth()+"x"+texture.getHeight()
            +" player="+System.identityHashCode(player));
        emit("frame");
    }
    @Override public void onIsPlayingChanged(boolean playing) {
        recovery.playingChanged(playing);
        trace("playing="+playing+" audio="+(player.getAudioFormat()!=null)+" volume="+player.getVolume());
    }
    @Override public void onPlaybackStateChanged(int state) {
        if (state==Player.STATE_ENDED && !closed) {
            recovery.cancel();
            // Only an authoritative offline response may display the waiting state.
            source = null;
            cdn = 0;
            waiting = true;
            emit("checking");
            activity.syncSound();
            if (active) main.postDelayed(checkRoom, 1000);
        }
    }
    private void recoverLiveWindow() {
        if (closed || source == null) return;
        LiveWindowRecovery.Action action = recovery.take(SystemClock.elapsedRealtime(),active,paused,pagePause);
        if (action == LiveWindowRecovery.Action.SEEK) {
            trace("live recovery seek");
            player.seekToDefaultPosition();
            player.prepare();
            activity.syncSound();
        } else if (action == LiveWindowRecovery.Action.NEXT_CDN) {
            trace("live recovery next CDN");
            cdn++;
            play();
        }
    }

    @Override public void onPlayerError(PlaybackException error) {
        if (closed || source == null) return;
        trace("media error="+error.getErrorCodeName());
        main.removeCallbacks(recoverLive);
        int cdnCount = Math.min(source.urls.size(),3);
        if (error.errorCode==PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW) {
            long delay = recovery.schedule(SystemClock.elapsedRealtime(),cdn,cdnCount);
            if (delay > 0) {
                trace("live recovery delay="+delay);
                main.postDelayed(recoverLive,delay);
                return;
            }
        } else {
            recovery.cancel();
            if (++cdn < cdnCount) {
                main.postDelayed(() -> { if (!closed) play(); }, 500L * cdn);
                return;
            }
        }
        emit("error");
        activity.syncSound();
    }

    void release() {
        closed = true;
        recovery.cancel();
        if (lookup != null) lookup.cancel(true);
        main.removeCallbacksAndMessages(null);
        if (player != null) {
            player.removeListener(this);
            player.clearVideoTextureView(texture);
            player.release();
        }
        parent.removeView(clip);
        trace("released");
    }
}
