package io.github.lanpropro.ddmonitor.gpui;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import java.io.IOException;
import java.io.OutputStream;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

// Writes only the snapshot approved for the currently open system picker.
final class LocalDocuments {
    private static final int SAVE = 701;
    private final TabletActivity host;
    private final ExecutorService io = Executors.newSingleThreadExecutor();
    private Consumer<String> notify;
    private byte[] payload;

    LocalDocuments(TabletActivity host) { this.host = host; }

    void save(String name, String type, byte[] bytes, Consumer<String> callback) {
        if (notify != null) {
            callback.accept("请先完成上一次保存");
            return;
        }
        payload = bytes;
        notify = callback;
        try {
            Intent intent = new Intent(Intent.ACTION_CREATE_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE).setType(type).putExtra(Intent.EXTRA_TITLE,name);
            host.startActivityForResult(intent,SAVE);
        } catch (RuntimeException unavailable) {
            finish("无法打开系统文件选择器");
        }
    }

    private void finish(String message) {
        Consumer<String> callback = notify;
        payload = null;
        notify = null;
        if (!host.isDestroyed() && callback != null) callback.accept(message);
    }

    boolean result(int code, int outcome, Intent data) {
        if (code != SAVE) return false;
        if (notify == null) return true;
        Uri uri = data == null ? null : data.getData();
        if (outcome != Activity.RESULT_OK || uri == null || !"content".equals(uri.getScheme())) {
            finish("已取消保存");
            return true;
        }
        byte[] bytes = payload;
        io.execute(() -> {
            try (OutputStream stream = host.getContentResolver().openOutputStream(uri,"wt")) {
                if (stream == null) throw new IOException();
                stream.write(bytes);
            } catch (IOException | RuntimeException failed) {
                host.runOnUiThread(() -> finish("未能写入，原记录仍保留"));
                return;
            }
            host.runOnUiThread(() -> finish("已保存到所选位置"));
        });
        return true;
    }

    void close() {
        notify = null;
        payload = null;
        io.shutdown();
    }
}
