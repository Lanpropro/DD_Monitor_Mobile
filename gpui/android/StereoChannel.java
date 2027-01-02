package io.github.lanpropro.ddmonitor.gpui;

import android.content.Context;
import androidx.media3.common.C;
import androidx.media3.common.audio.AudioProcessor;
import androidx.media3.common.audio.BaseAudioProcessor;
import androidx.media3.exoplayer.DefaultRenderersFactory;
import androidx.media3.exoplayer.audio.AudioSink;
import androidx.media3.exoplayer.audio.DefaultAudioSink;
import java.nio.ByteBuffer;

// One processor per player. Read the selection once per decoded PCM buffer.
// A mono source has no independent L/R samples and passes through unchanged.
final class StereoChannel extends BaseAudioProcessor {
    volatile String route = "stereo";

    DefaultRenderersFactory renderers(Context context) {
        return new DefaultRenderersFactory(context) {
            @Override protected AudioSink buildAudioSink(Context app, boolean floats, boolean playbackParams) {
                return new DefaultAudioSink.Builder(app)
                    .setAudioProcessors(new AudioProcessor[]{StereoChannel.this})
                    .build();
            }
        };
    }

    @Override protected AudioFormat onConfigure(AudioFormat input) {
        return input.encoding == C.ENCODING_PCM_16BIT && input.channelCount == 2
            ? input : AudioFormat.NOT_SET;
    }

    @Override public void queueInput(ByteBuffer input) {
        // Media3 can pass the shared EMPTY_BUFFER while draining the pipeline.
        if (!input.hasRemaining()) return;
        String selected = route;
        ByteBuffer output = replaceOutputBuffer(input.remaining());
        if ("stereo".equals(selected) || input.remaining() % 4 != 0) {
            output.put(input);
        } else {
            boolean left = "left".equals(selected);
            while (input.remaining() >= 4) {
                short l = input.getShort();
                short r = input.getShort();
                short sample = left ? l : r;
                output.putShort(sample).putShort(sample);
            }
        }
        output.flip();
    }
}
