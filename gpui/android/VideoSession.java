package io.github.lanpropro.ddmonitor.gpui;

import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Log;
import android.view.TextureView;
import android.widget.FrameLayout;
import androidx.media3.common.MediaItem;
import androidx.media3.common.MimeTypes;
import androidx.media3.common.PlaybackException;
import androidx.media3.common.Player;
import androidx.media3.common.VideoSize;
import androidx.media3.datasource.DefaultHttpDataSource;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory;
import org.json.JSONObject;
import java.util.concurrent.Future;

final class VideoSession implements Player.Listener {
    final int id, generation;
    private final TabletActivity activity;
    private final FrameLayout parent;
    private final TextureView texture;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final long started = SystemClock.elapsedRealtime();
    private Future<?> lookup;
    private BiliSource source;
    private ExoPlayer player;
    private boolean closed, paused, audible, active;
    private int x, y, width, height, cdn;
    private int liveRecoveries;
    private boolean waitingForStill;
    private final Runnable clearRecoveryCount = () -> liveRecoveries = 0;
    private float aspect = 16f / 9f;

    VideoSession(TabletActivity activity, FrameLayout parent, int id, int generation) {
        this.id = id;
        this.generation = generation;
        this.activity = activity;
        this.parent = parent;
        texture = new TextureView(activity);
        parent.addView(texture,1,1);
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
        emit("checking");
        lookup = activity.resolver.submit(() -> {
            try {
                BiliSource result = BiliSource.resolve(room,qn);
                main.post(() -> {
                    if (closed) return;
                    if (result == null) {
                        emit("waiting");
                        main.postDelayed(() -> start(room,qn),60000);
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
            player = new ExoPlayer.Builder(activity)
                .setMediaSourceFactory(new DefaultMediaSourceFactory(activity).setDataSourceFactory(http)).build();
            player.addListener(this);
            player.setVideoTextureView(texture);
            trace("player="+System.identityHashCode(player));
        }
        emit("loading");
        player.setVolume(audible ? 1 : 0);
        player.setMediaItem(new MediaItem.Builder().setUri(source.urls.get(cdn))
            .setMimeType(source.hls ? MimeTypes.APPLICATION_M3U8 : MimeTypes.VIDEO_FLV).build());
        player.prepare();
        foreground(active);
    }

    void update(JSONObject item, boolean foreground) throws Exception {
        x = item.getInt("x");
        y = item.getInt("y");
        width = item.getInt("w");
        height = item.getInt("h");
        fit();
        paused = item.getBoolean("paused");
        audible = item.getBoolean("audible");
        if (player != null) player.setVolume(audible ? 1 : 0);
        foreground(foreground);
    }

    private void fit() {
        int w = Math.max(1,Math.min(width,Math.round(height * aspect)));
        int h = Math.max(1,Math.min(height,Math.round(width / aspect)));
        FrameLayout.LayoutParams bounds = new FrameLayout.LayoutParams(w,h);
        bounds.leftMargin = x+(width-w)/2;
        bounds.topMargin = y+(height-h)/2;
        texture.setAlpha(width > 0 && height > 0 ? 1 : 0);
        texture.setLayoutParams(bounds);
        trace("rect="+bounds.leftMargin+","+bounds.topMargin+","+w+","+h);
    }

    void resumeOutput() {
        // TextureView can lose its last buffer while the Activity is stopped.
        // Seek without setting playWhenReady for a manually paused live room.
        if (paused && player != null && player.isCurrentMediaItemLive()) {
            waitingForStill = true;
            player.seekToDefaultPosition();
            trace("restore paused output");
            main.postDelayed(() -> {
                if (closed || !active || !paused || !waitingForStill || player.getPlayerError()!=null) return;
                // Re-prepare a stalled output without resuming audio or video playback.
                trace("rebind paused output");
                waitingForStill = false;
                player.stop();
                player.seekToDefaultPosition();
                player.prepare();
            }, 1300);
        }
        foreground(true);
    }

    void foreground(boolean value) {
        boolean resume = !active && value && !paused;
        active = value;
        if (!active || !paused) waitingForStill = false;
        if (player == null) return;
        if (resume && player.isCurrentMediaItemLive()) player.seekToDefaultPosition();
        player.setPlayWhenReady(active && !paused);
        trace("foreground="+active+" paused="+paused+" audible="+audible);
    }

    @Override public void onVideoSizeChanged(VideoSize size) {
        if (size.width>0 && size.height>0) {
            aspect = size.width*size.pixelWidthHeightRatio/size.height;
            trace("video="+size.width+"x"+size.height);
            fit();
        }
    }

    @Override public void onRenderedFirstFrame() { waitingForStill = false; emit("frame"); }
    @Override public void onIsPlayingChanged(boolean playing) {
        main.removeCallbacks(clearRecoveryCount);
        if (playing) main.postDelayed(clearRecoveryCount,30000);
        trace("playing="+playing+" audio="+(player.getAudioFormat()!=null)+" volume="+player.getVolume());
    }
    @Override public void onPlaybackStateChanged(int state) {
        if (state==Player.STATE_ENDED) emit("error");
    }
    @Override public void onPlayerError(PlaybackException error) {
        if (closed) return;
        trace("media error="+error.getErrorCodeName());
        if (error.errorCode==PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW && liveRecoveries++ < 2) {
            main.postDelayed(() -> {
                if (closed) return;
                player.seekToDefaultPosition();
                player.prepare();
            }, 300L * liveRecoveries);
        } else if (++cdn < Math.min(source.urls.size(),3)) {
            main.postDelayed(() -> { if (!closed) play(); }, 500L * cdn);
        }
        else emit("error");
    }

    void release() {
        closed = true;
        if (lookup != null) lookup.cancel(true);
        main.removeCallbacksAndMessages(null);
        if (player != null) {
            player.removeListener(this);
            player.clearVideoTextureView(texture);
            player.release();
        }
        parent.removeView(texture);
        trace("released");
    }
}
