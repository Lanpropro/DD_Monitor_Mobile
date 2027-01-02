package io.github.lanpropro.ddmonitor.gpui;

import androidx.media3.common.audio.AudioProcessor;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;

// Standalone JVM regression test. This directory is outside the APK's Java source set.
public final class StereoChannelTest {
    private static void drain(StereoChannel processor) {
        processor.queueInput(AudioProcessor.EMPTY_BUFFER);
        if (processor.getOutput().hasRemaining()) {
            throw new AssertionError("empty input replayed a previous sample");
        }
    }

    public static void main(String[] args) {
        StereoChannel processor = new StereoChannel();
        // Before the first PCM buffer, BaseAudioProcessor also uses EMPTY_BUFFER as output.
        drain(processor);
        System.out.println("pass initial empty buffer");
        for (String route : new String[]{"stereo", "left", "right"}) {
            processor.route = route;
            ByteBuffer data = ByteBuffer.allocateDirect(8).order(ByteOrder.nativeOrder());
            data.putShort((short)-1000).putShort((short)1234);
            data.putShort(Short.MAX_VALUE).putShort(Short.MIN_VALUE).flip();
            processor.queueInput(data);
            ByteBuffer out = processor.getOutput();
            if (out.remaining() != 8 || data.hasRemaining()) {
                throw new AssertionError(route + " buffer length");
            }
            for (int frame = 0; frame < 2; frame++) {
                int left = frame == 0 ? -1000 : Short.MAX_VALUE;
                int right = frame == 0 ? 1234 : Short.MIN_VALUE;
                if (out.getShort() != ("right".equals(route) ? right : left)
                        || out.getShort() != ("left".equals(route) ? left : right)) {
                    throw new AssertionError(route + " frame " + frame);
                }
            }
            drain(processor);
            System.out.println("pass " + route + " PCM and empty buffer");
        }
    }
}
