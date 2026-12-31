package io.github.lanpropro.ddmonitor.gpui;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import java.io.IOException;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.function.Consumer;

// Writes only the snapshot approved for the currently open system picker.
final class LocalDocuments {
    private static final int SAVE = 701, OPEN = 702;
    private static final int LIMIT = 16 * 1024 * 1024;
    private static final String INPUT = "transfer-in.tmp", OUTPUT = "transfer-out.tmp";
    private final TabletActivity host;
    private final ExecutorService io = Executors.newSingleThreadExecutor();
    private Consumer<String> notify;
    private byte[] payload;
    private boolean opening;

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

    // Use fixed app-private temporary files. Only the system picker supplies the
    // document URI. No external filename or JSON is passed to JNI.
    void backup(boolean read) {
        if (notify != null) {
            TabletActivity.signal(0,0,"transfer:请先完成上一次文件操作");
            return;
        }
        opening = read;
        notify = message -> {
            if (!read) new File(host.getFilesDir(), OUTPUT).delete();
            TabletActivity.signal(0,0,"transfer:"+message);
        };
        try {
            Intent intent = new Intent(read ? Intent.ACTION_OPEN_DOCUMENT : Intent.ACTION_CREATE_DOCUMENT)
                .addCategory(Intent.CATEGORY_OPENABLE).setType(read ? "*/*" : "application/json");
            if (!read) intent.putExtra(Intent.EXTRA_TITLE,"DDMonitor-Mobile-"+java.time.LocalDate.now()+".json");
            host.startActivityForResult(intent,read ? OPEN : SAVE);
        } catch (RuntimeException unavailable) {
            finish("无法打开系统文件选择器");
        }
    }

    private static void copy(InputStream in, OutputStream target) throws IOException {
        byte[] bytes = new byte[32768];
        int total = 0;
        for (int count; (count = in.read(bytes)) != -1;) {
            total += count;
            if (Thread.currentThread().isInterrupted() || count == 0) throw new IOException();
            if (total > LIMIT) throw new TooLarge();
            target.write(bytes,0,count);
        }
    }

    private static final class TooLarge extends IOException {}

    private void open(Uri uri) {
        File target = new File(host.getFilesDir(),INPUT);
        try (InputStream in = host.getContentResolver().openInputStream(uri);
             OutputStream out = new FileOutputStream(target)) {
            if (in == null) throw new IOException();
            copy(in,out);
        } catch (IOException | RuntimeException failed) {
            target.delete();
            host.runOnUiThread(() -> finish(failed instanceof TooLarge ? "文件超过 16 MiB，未导入" : "无法读取文件，未导入"));
            return;
        }
        host.runOnUiThread(() -> {
            if (host.isDestroyed() || notify == null) target.delete();
            else finish("preview");
        });
    }

    private void finish(String message) {
        Consumer<String> callback = notify;
        payload = null;
        opening = false;
        notify = null;
        if (!host.isDestroyed() && callback != null) callback.accept(message);
    }

    boolean result(int code, int outcome, Intent data) {
        if (code != SAVE && code != OPEN) return false;
        if (notify == null || (code == OPEN) != opening) return true;
        Uri uri = data == null ? null : data.getData();
        if (outcome != Activity.RESULT_OK || uri == null || !"content".equals(uri.getScheme())) {
            finish(opening ? "已取消导入" : "已取消保存");
            return true;
        }
        if (opening) {
            io.execute(() -> open(uri));
            return true;
        }
        byte[] bytes = payload;
        io.execute(() -> {
            try (OutputStream stream = host.getContentResolver().openOutputStream(uri,"wt")) {
                if (stream == null) throw new IOException();
                if (bytes != null) stream.write(bytes);
                else try (InputStream in = new FileInputStream(new File(host.getFilesDir(),OUTPUT))) {
                    copy(in,stream);
                }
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
        io.shutdownNow();
    }
}
