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
import androidx.media3.exoplayer.DecoderCounters;
import androidx.media3.exoplayer.analytics.AnalyticsListener;
import static io.github.lanpropro.ddmonitor.gpui.Timeline.Event.*;
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory;
import org.json.JSONObject;
import java.util.concurrent.Future;

final class VideoSession implements Player.Listener {
    final long id;
    final int generation;
    final int session;
    int slot;
    private int decoder, rendered, buffered;
    private long sampledAt, lookupMs;
    private final Reconnect reconnect = new Reconnect();
    private final Runnable retry = this::retryIfDue;
    private int request;
    private long requestedAt;
    private final TabletActivity activity;
    private final FrameLayout parent;
    private final FrameLayout clip;
    private final TextureView texture;
    private final RoomChat chat;
    private boolean renderedVideo;
    private final StereoChannel channel = new StereoChannel();
    private final Handler main = new Handler(Looper.getMainLooper());
    private final long started = SystemClock.elapsedRealtime();
    private Future<?> lookup;
    private BiliSource source;
    private ExoPlayer player;
    private boolean closed, paused, pagePause, audioOnly, active;
    private float volume, zoom = 1;
    private String fitMode="Contain";
    private long room;
    long chatRoom;
    private int quality;
    private boolean waiting, preferProgressive;
    private final Runnable checkRoom = () -> {
        if (!closed && active && waiting && !paused && !pagePause) start(room,quality);
    };
    private int x, y, width, height, cdn;
    private final LiveWindowRecovery recovery = new LiveWindowRecovery();
    private boolean waitingForStill, restoreStillWhenVisible;
    private final Runnable recoverLive = this::recoverLiveWindow;
    private float aspect = 16f / 9f;

    VideoSession(TabletActivity activity, FrameLayout parent, long id, int generation, int session, int slot, int outputs) {
        preferProgressive = BiliSource.preferProgressive(outputs);
        this.session = session;
        this.slot = slot;
        this.id = id;
        this.generation = generation;
        this.activity = activity;
        this.parent = parent;
        clip = new FrameLayout(activity);
        texture = new TextureView(activity);
        clip.addView(texture,1,1);
        parent.addView(clip,1,1);
        chat = new RoomChat(activity,clip,id,generation);
        measure(CREATE,generation);
    }

    private void measure(Timeline.Event event, long... values) {
        activity.diagnostics.event(session,slot,event,values);
    }

    JSONObject sample(long now, long previous) {
        JSONObject result = new JSONObject();
        try {
            result.put("slot",slot).put("decoder",decoder).put("lookup",lookupMs);
            if (player == null) return result;
            DecoderCounters counts = player.getVideoDecoderCounters();
            if (counts == null) return result;
            counts.ensureUpdated();
            int frames = counts.renderedOutputBufferCount;
            long elapsed = sampledAt == previous && previous != 0 ? now - previous : 0;
            int delta = frames - rendered;
            int fps = elapsed > 0 && delta >= 0 ? (int)Math.round(delta * 1000.0 / elapsed) : -1;
            VideoSize size = player.getVideoSize();
            long bufferedMs = player.getTotalBufferedDuration();
            measure(OUTPUT,size.width,size.height,decoder,frames,counts.droppedBufferCount,
                buffered,bufferedMs,elapsed,fps,source == null ? 0 : source.current,source != null && source.hls ? 1 : 0);
            result.put("fps",fps).put("width",size.width).put("height",size.height)
                .put("dropped",counts.droppedBufferCount).put("buffer",bufferedMs);
            sampledAt = now;
            rendered = frames;
        } catch (org.json.JSONException ignored) {}
        return result;
    }

    private void trace(String event) {
        Log.i(TabletActivity.TAG,"session="+session+" gen="+generation+" ms="+
            (SystemClock.elapsedRealtime()-started)+" "+event);
    }

    private void emit(String state) {
        if (closed) return;
        trace(state);
        activity.diagnostics.state(session,slot,state);
        try {
            JSONObject event = new JSONObject().put("state",state);
            if ("frame".equals(state)) event.put("aspect",aspect);
            if (source != null) event.put("current",source.current).put("qualities",source.qualities);
            TabletActivity.signal(id,generation,event.toString());
        } catch (org.json.JSONException e) {
            trace("invalid event");
        }
    }

    void start(long room, int qn) {
        waiting = false;
        main.removeCallbacks(checkRoom);
        main.removeCallbacks(retry);
        main.removeCallbacks(recoverLive);
        recovery.cancel();
        source = null;
        cdn = 0;
        int token = ++request;
        renderedVideo = false;
        syncChat();
        requestedAt = SystemClock.elapsedRealtime();
        lookupMs = 0;
        this.room = room;
        quality = qn;
        measure(REQUEST,generation,token,qn);
        if (!activity.connected()) {
            failed(false);
            return;
        }
        emit("checking");
        trace("request="+token+" qn="+qn+" preferFlv="+preferProgressive);
        boolean useProgressive = preferProgressive;
        lookup = activity.resolver.submit(() -> {
            try {
                BiliSource result = BiliSource.resolve(room,qn,useProgressive);
                main.post(() -> {
                    if (closed || token != request) return;
                    trace("lookupMs="+(SystemClock.elapsedRealtime()-requestedAt));
                    if (result == null) {
                        waitForBroadcast(true);
                        return;
                    }
                    source = result;
                    lookupMs = SystemClock.elapsedRealtime()-requestedAt;
                    measure(RESOLVED,token,lookupMs,source.current,source.hls?1:0);
                    trace("resolved qn="+source.current+" hls="+source.hls);
                    play();
                });
            } catch (Exception e) {
                main.post(() -> {
                    if (closed || token != request) return;
                    measure(LOOKUP_FAILED,token,SystemClock.elapsedRealtime()-requestedAt,
                        e instanceof SecurityException?1:e instanceof BiliSource.NoSource?2:e instanceof java.io.IOException?3:4);
                    trace("lookup failed "+e.getClass().getSimpleName());
                    if (e instanceof SecurityException) emit("denied");
                    else if (e instanceof BiliSource.NoSource) emit("unavailable");
                    else failed(false);
                });
            }
        });
    }

    private void failed(boolean tryCdn) {
        reconnect.failed(SystemClock.elapsedRealtime(),activity.connected(),cdn,
            tryCdn && source != null ? Math.min(source.urls.size(),3) : 0);
        emit(!activity.connected() ? "offline" : reconnect.pending() ? "retry" : "error");
        activity.syncSound();
        scheduleRetry();
    }

    void networkChanged(boolean available) {
        syncChat();
        if (!available) {
            if (reconnect.pending()) emit("offline");
        } else if (reconnect.restored(SystemClock.elapsedRealtime())) {
            emit("retry");
            scheduleRetry();
        } else if (waiting) {
            checkRoom.run();
        }
    }

    private void scheduleRetry() {
        main.removeCallbacks(retry);
        if (reconnect.pending() && activity.connected() && active && !paused && !pagePause) {
            main.postDelayed(retry,reconnect.delay(SystemClock.elapsedRealtime()));
        }
    }

    private void retryIfDue() {
        if (closed) return;
        Reconnect.Step step = reconnect.take(SystemClock.elapsedRealtime(),activity.connected(),active,paused,pagePause);
        if (step == Reconnect.Step.RESOLVE) {
            measure(RETRY_SOURCE);
            trace("retry resolve");
            start(room,quality);
        } else if (step == Reconnect.Step.CDN) {
            measure(RETRY_CDN,cdn+1);
            trace("retry CDN");
            cdn++;
            play();
        } else scheduleRetry();
    }

    private void play() {
        if (player == null) {
            DefaultHttpDataSource.Factory http = new DefaultHttpDataSource.Factory().setUserAgent(BiliSource.PLAYER_UA);
            player = new ExoPlayer.Builder(activity,channel.renderers(activity))
                .setMediaSourceFactory(new DefaultMediaSourceFactory(activity).setDataSourceFactory(http)).build();
            player.addListener(this);
            ExoPlayer owner = player;
            player.addAnalyticsListener(new AnalyticsListener() {
                @Override public void onVideoDecoderInitialized(EventTime time,String name,long timestamp,long duration) {
                    if (closed || player != owner) return;
                    // Classify only known codec families. Do not export vendor names.
                    decoder = name.startsWith("c2.android.") || name.startsWith("OMX.google.") ? 1 :
                        name.startsWith("c2.goldfish.") ? 2 : 3;
                    sampledAt = 0;
                    measure(VIDEO,decoder,duration);
                }
                @Override public void onAudioDecoderInitialized(EventTime time,String name,long timestamp,long duration) {
                    if (!closed && player == owner) measure(AUDIO,duration);
                }
            });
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

    void update(JSONObject item, JSONObject chatOptions, boolean foreground) throws Exception {
        chatRoom=item.getLong("chatRoom");
        int next = item.getInt("slot");
        if (next != slot || width != item.getInt("w") || height != item.getInt("h")) {
            slot = next;
            measure(BIND,item.getInt("w"),item.getInt("h"));
        }
        x = item.getInt("x");
        y = item.getInt("y");
        width = item.getInt("w");
        height = item.getInt("h");
        zoom = (float)item.getDouble("zoom");
        fitMode=item.optString("fit","Contain");
        fit();
        boolean wasPaused = paused;
        boolean wasPagePaused = pagePause;
        paused = item.getBoolean("paused");
        pagePause = item.getBoolean("pagePause");
        volume = item.getBoolean("audible") ? item.getInt("volume") / 100f : 0;
        channel.route = item.getString("channel");
        boolean only = item.getBoolean("audioOnly");
        if (paused != wasPaused || pagePause != wasPagePaused || only != audioOnly) {
            measure(INTENT,paused?1:0,pagePause?1:0,only?1:0);
        }
        if (only != audioOnly) {
            audioOnly = only;
            if (player != null) setTracks();
        }
        boolean resumed = (wasPagePaused || wasPaused) && !pagePause && !paused;
        if (resumed && waiting) checkRoom.run();
        if (resumed && active && !waiting) resumeLive();
        if (!paused) restoreStillWhenVisible = false;
        if (paused && audioOnly) {
            restoreStillWhenVisible = true;
            waitingForStill = false;
        }
        if (active && width > 0 && restoreStillWhenVisible) restoreStill();
        chat.update(item,chatOptions);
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

    private boolean picture, hiddenInPicture;

    boolean readyForPicture() {
        return !closed && !paused && !pagePause && !audioOnly && renderedVideo && source != null
            && player!=null && player.getPlayWhenReady() && player.getPlayerError()==null && width>0 && height>0;
    }

    void pictureMode(boolean open,boolean selected) {
        boolean show=open && selected;
        boolean hide=open && !selected;
        if (picture==show && hiddenInPicture==hide) return;
        picture=show;
        hiddenInPicture=hide;
        fit();
        syncChat();
    }

    void resizePicture() {
        if (!closed && picture) fit();
    }

    private void fit() {
        int width=picture ? parent.getWidth() : this.width;
        int height=picture ? parent.getHeight() : this.height;
        int x=picture ? 0 : this.x, y=picture ? 0 : this.y;
        float zoom=picture ? 1 : this.zoom;
        String fitMode=picture ? "Contain" : this.fitMode;
        // Hide the output without resizing the SurfaceTexture to a 1x1 buffer.
        // A paused player may have no additional frame to submit when the wall returns.
        if (hiddenInPicture || width <= 0 || height <= 0) {
            clip.setAlpha(0);
            return;
        }
        boolean cover="Cover".equals(fitMode), stretch="Stretch".equals(fitMode);
        float imageWidth=stretch?width:cover?Math.max(width,height*aspect):Math.min(width,height*aspect);
        float imageHeight=stretch?height:cover?Math.max(height,width/aspect):Math.min(height,width/aspect);
        int w = Math.max(1, Math.round(zoom * imageWidth));
        int h = Math.max(1, Math.round(zoom * imageHeight));
        FrameLayout.LayoutParams bounds = new FrameLayout.LayoutParams(width,height);
        bounds.leftMargin = x;
        bounds.topMargin = y;
        clip.setAlpha(1);
        clip.setLayoutParams(bounds);
        texture.setLayoutParams(new FrameLayout.LayoutParams(w,h,Gravity.CENTER));
        chat.fit(width,height,w,h);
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

    private void syncChat() {
        if (!closed) chat.sync(!picture && !hiddenInPicture && active && !paused && !pagePause && width>0 && height>0 && renderedVideo,
            activity.connected());
    }

    private void resumeLive() {
        if (player == null || source == null || reconnect.pending() || player.getPlayerError() != null) return;
        if (source.hls) {
            if (player.isCurrentMediaItemLive()) player.seekToDefaultPosition();
        } else {
            // A progressive FLV stream has no seekable live edge. Do not play old audio
            // when returning after a manual pause, a paused page or backgrounding.
            player.stop();
            player.clearMediaItems();
            start(room,quality);
        }
    }

    void foreground(boolean value) {
        boolean resumed = !active && value;
        active = value;
        syncChat();
        if (!active) main.removeCallbacks(checkRoom);
        if (resumed && waiting) checkRoom.run();
        if (!active || !paused) waitingForStill = false;
        scheduleRetry();
        if (player == null) return;
        if (resumed && !paused && !pagePause && !waiting) resumeLive();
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
            float previous = aspect;
            aspect = size.width*size.pixelWidthHeightRatio/size.height;
            if (renderedVideo && aspect != previous) emit("frame");
            trace("video="+size.width+"x"+size.height);
            fit();
        }
    }

    @Override public void onRenderedFirstFrame() {
        waitingForStill = false;
        trace("surface="+texture.isAvailable()+" view="+texture.getWidth()+"x"+texture.getHeight()
            +" player="+System.identityHashCode(player));
        renderedVideo = true;
        syncChat();
        emit("frame");
    }
    @Override public void onIsPlayingChanged(boolean playing) {
        recovery.playingChanged(playing);
        reconnect.playing(SystemClock.elapsedRealtime(),playing);
        measure(PLAYING,playing?1:0,player.getVolume()>0?1:0);
        trace("playing="+playing+" audio="+(player.getAudioFormat()!=null)+" volume="+player.getVolume());
    }
    @Override public void onPlaybackStateChanged(int state) {
        if (state==Player.STATE_BUFFERING && !closed) measure(BUFFERING,++buffered);
        if (state==Player.STATE_ENDED && !closed) {
            waitForBroadcast(false);
        }
    }
    // Keep room, mix and user intent, but not the decoder of a finished stream.
    // STATE_ENDED can be a transient end-of-playlist, so verify it before
    // reporting an offline room. Leave the Media3 callback before releasing.
    private void waitForBroadcast(boolean confirmed) {
        recovery.cancel();
        main.removeCallbacks(recoverLive);
        main.removeCallbacks(checkRoom);
        renderedVideo = waitingForStill = false;
        source = null;
        cdn = 0;
        waiting = true;
        syncChat();
        emit(confirmed ? "waiting" : "checking");
        activity.syncSound();
        if (player != null) main.post(() -> {
            if (!closed && waiting) releasePlayer();
        });
        if (active) main.postDelayed(checkRoom,confirmed ? 60000 : 1000);
    }

    private void recoverLiveWindow() {
        if (closed || source == null) return;
        LiveWindowRecovery.Action action = recovery.take(SystemClock.elapsedRealtime(),active,paused,pagePause);
        if (action == LiveWindowRecovery.Action.SEEK) {
            measure(RECOVER_LIVE,cdn);
            trace("live recovery seek");
            player.seekToDefaultPosition();
            player.prepare();
            activity.syncSound();
        } else if (action == LiveWindowRecovery.Action.NEXT_CDN) {
            measure(RETRY_CDN,cdn+1);
            trace("live recovery next CDN");
            cdn++;
            play();
        }
    }

    @Override public void onPlayerError(PlaybackException error) {
        if (closed || source == null) return;
        renderedVideo = false;
        syncChat();
        measure(PLAYER_ERROR,error.errorCode);
        trace("media error="+error.getErrorCodeName());
        main.removeCallbacks(recoverLive);
        int cdnCount = Math.min(source.urls.size(),3);
        if (error.errorCode >= PlaybackException.ERROR_CODE_DECODER_INIT_FAILED && error.errorCode < 5000) {
            emit("decoder");
            activity.syncSound();
            return;
        }
        if (error.errorCode==PlaybackException.ERROR_CODE_BEHIND_LIVE_WINDOW && activity.connected()) {
            long delay = recovery.schedule(SystemClock.elapsedRealtime(),cdn,cdnCount);
            if (delay > 0) {
                trace("live recovery delay="+delay);
                main.postDelayed(recoverLive,delay);
                return;
            }
            // All bounded HLS edge seeks and available CDN switches failed.
            // Keep the existing resolve budget and select the alternate AVC transport.
            preferProgressive = true;
            trace("live window exhausted");
        } else {
            recovery.cancel();
            if (!source.hls) preferProgressive = false;
            failed(true);
            return;
        }
        failed(false);
    }

    private void releasePlayer() {
        if (player == null) return;
        player.removeListener(this);
        player.clearVideoTextureView(texture);
        player.release();
        player = null;
        decoder = rendered = 0;
        sampledAt = 0;
        trace("player released");
    }

    void release() {
        closed = true;
        chat.release();
        recovery.cancel();
        if (lookup != null) lookup.cancel(true);
        main.removeCallbacksAndMessages(null);
        releasePlayer();
        parent.removeView(clip);
        measure(RELEASE);
        trace("released");
    }
}
