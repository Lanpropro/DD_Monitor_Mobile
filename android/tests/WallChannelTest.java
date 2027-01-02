package io.github.lanpropro.ddmonitor.gpui;

import io.flutter.plugin.common.MethodCall;
import io.flutter.plugin.common.MethodChannel;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

// JVM-only contract test using the Flutter embedding jar. No Android host or network.
public final class WallChannelTest {
    private static final class Reply implements MethodChannel.Result {
        final List<Object> responses = new ArrayList<>();
        @Override public void success(Object value) { responses.add(value); }
        @Override public void error(String code, String message, Object details) { responses.add(code); }
        @Override public void notImplemented() { responses.add("unknown"); }
    }

    private static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
    }

    public static void main(String[] args) {
        List<String> walls = new ArrayList<>(), commands = new ArrayList<>();
        WallChannel api = new WallChannel("/private/dd", walls::add, commands::add);
        Reply reply = new Reply();
        String wall = "{\"outputs\":[],\"back\":true,\"volumeTarget\":72}";
        api.onMethodCall(new MethodCall("dataDir", null), reply);
        api.onMethodCall(new MethodCall("apply", wall), reply);
        api.onMethodCall(new MethodCall("command", "brightness:0.25"), reply);
        api.onMethodCall(new MethodCall("apply", 42), reply);
        api.onMethodCall(new MethodCall("command", null), reply);
        api.onMethodCall(new MethodCall("other", wall), reply);
        check("ddmonitor/platform".equals(WallChannel.NAME), "channel");
        check(walls.equals(Arrays.asList(wall)), "wall payload");
        check(commands.equals(Arrays.asList("brightness:0.25")), "command payload");
        check(reply.responses.equals(Arrays.asList("/private/dd", null, null,
            "invalid_argument", "invalid_argument", "unknown")), "exactly one reply per call");
        check(WallChannel.event(4294967297L, 9, "chat:消息")
            .equals(Arrays.asList(4294967297L, 9, "chat:消息")), "64-bit room and generation");
        check(WallChannel.event(0, 0, "volume-key:72:up")
            .equals(Arrays.asList(0L, 0, "volume-key:72:up")), "system event");
    }
}
