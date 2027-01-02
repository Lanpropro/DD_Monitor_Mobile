package io.github.lanpropro.ddmonitor.gpui;

import io.flutter.plugin.common.MethodCall;
import io.flutter.plugin.common.MethodChannel;
import java.util.Arrays;
import java.util.List;
import java.util.function.Consumer;

// Preserve the wall's JSON and session IDs without converting them to Dart maps.
final class WallChannel implements MethodChannel.MethodCallHandler {
    static final String NAME = "ddmonitor/platform";
    private final String dataDir;
    private final Consumer<String> apply, command;

    WallChannel(String dataDir, Consumer<String> apply, Consumer<String> command) {
        this.dataDir = dataDir;
        this.apply = apply;
        this.command = command;
    }

    @Override public void onMethodCall(MethodCall call, MethodChannel.Result result) {
        switch (call.method) {
            case "dataDir":
                result.success(dataDir);
                return;
            case "apply":
            case "command":
                if (!(call.arguments instanceof String)) {
                    result.error("invalid_argument", "Expected a string payload", null);
                    return;
                }
                Consumer<String> handler = "apply".equals(call.method) ? apply : command;
                handler.accept((String) call.arguments);
                result.success(null);
                return;
            default:
                result.notImplemented();
        }
    }

    static List<Object> event(long id, int generation, String status) {
        return Arrays.asList(id, generation, status);
    }
}
