package io.github.lanpropro.ddmonitor.gpui;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.os.Handler;
import android.os.Looper;
import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.StandardCopyOption;
import java.time.LocalDateTime;
import java.time.ZoneOffset;
import java.time.format.DateTimeParseException;
import java.util.Arrays;
import java.util.Comparator;
import java.util.UUID;
import java.util.concurrent.ArrayBlockingQueue;
import java.util.concurrent.Callable;
import java.util.concurrent.RejectedExecutionException;
import java.util.concurrent.ThreadPoolExecutor;
import java.util.concurrent.TimeUnit;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

// Anonymous public metadata only. Rust owns the roster and matches asynchronous replies by token.
final class BiliCatalog {
    interface Callback { void result(int token, String json); }
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ThreadPoolExecutor rooms = workers(64), images = workers(32);
    private final File cache;
    private volatile Callback callback;

    BiliCatalog(Context context, Callback callback) {
        cache = new File(context.getCacheDir(), "bili-thumbnails");
        this.callback = callback;
    }

    private static ThreadPoolExecutor workers(int backlog) {
        ThreadPoolExecutor pool = new ThreadPoolExecutor(2, 2, 15, TimeUnit.SECONDS,
            new ArrayBlockingQueue<>(backlog));
        pool.allowCoreThreadTimeOut(true);
        return pool;
    }

    void close() {
        callback = null;
        rooms.shutdownNow();
        images.shutdownNow();
        main.removeCallbacksAndMessages(null);
    }

    private void emit(int token, String json) {
        main.post(() -> {
            Callback c = callback;
            if (c != null) c.result(token, json);
        });
    }

    private void submit(ThreadPoolExecutor pool, int token, Callable<JSONObject> call) {
        if (callback == null) return;
        try {
            pool.execute(() -> {
                try {
                    emit(token, call.call().toString());
                } catch (SecurityException e) {
                    emit(token, "{\"error\":\"denied\"}");
                } catch (Exception e) {
                    emit(token, "{\"error\":\"unavailable\"}");
                }
            });
        } catch (RejectedExecutionException e) {
            emit(token, "{\"error\":\"busy\"}");
        }
    }

    void resolveShare(int token, String key) {
        submit(rooms, token, () -> BiliShare.resolve(key));
    }

    void resolve(int token, long room) {
        submit(rooms, token, () -> lookup(room));
    }

    void audience(int token, long room, long uid) {
        submit(rooms, token, () -> {
            if (room <= 0 || room > 999999999999L || uid <= 0) throw new IOException("Invalid room");
            JSONObject data = BiliSource.request("/xlive/general-interface/v1/rank/getOnlineGoldRank?ruid="
                + uid + "&roomId=" + room + "&page=1&pageSize=1");
            return audienceResult(room, uid, data);
        });
    }

    // Never forward rank entries or ownInfo to the UI.
    static JSONObject audienceResult(long room, long uid, JSONObject data) throws IOException, JSONException {
        String raw = data.optString("onlineNum");
        if (!raw.matches("[0-9]{1,19}")) throw new IOException("Missing audience count");
        long count = Long.parseLong(raw);
        String text = data.optString("onlineNumText");
        if (text.length() > 16 || !text.matches("[0-9]+(?:\\.[0-9]+)?[万亿]?\\+?")) text = Long.toString(count);
        return new JSONObject().put("room", room).put("uid", uid)
            .put("onlineNum", count).put("onlineNumText", text);
    }

    // The same canonical room batch as the desktop client. A bad row cannot
    // discard other rooms' results. Profile pictures are independent of status.
    void refresh(int token, JSONArray ids) {
        submit(rooms, token, () -> batch(ids));
    }

    static JSONObject batch(JSONArray ids) throws Exception {
        return batchResult(ids, rows(ids));
    }

    // Desktop exports may contain short room numbers. Ask only when the
    // user chooses verification and return just the requested ID mapping.
    void identify(int token, JSONArray ids) {
        submit(rooms, token, () -> identities(ids, rows(ids)));
    }

    static JSONObject identities(JSONArray ids, JSONObject rows) throws JSONException {
        JSONObject pairs = new JSONObject();
        java.util.Iterator<String> keys = rows.keys();
        while (keys.hasNext()) {
            String key = keys.next();
            JSONObject row = rows.optJSONObject(key);
            if (row == null || row.optLong("uid") <= 0 || row.optLong("short_id", -1) < 0) continue;
            long id = row.optLong("room_id"), alias = row.optLong("short_id", 0);
            if (id <= 0 || id > 999999999999L || !key.equals(Long.toString(id))) continue;
            for (int i = 0; i < ids.length(); i++) {
                long raw = ids.getLong(i);
                if (raw != id && raw != alias) continue;
                String k = String.valueOf(raw);
                // Conflicting mappings must not silently redirect a follow.
                pairs.put(k, pairs.has(k) && pairs.optLong(k) != id ? 0 : id);
            }
        }
        return pairs;
    }

    private static JSONObject rows(JSONArray ids) throws Exception {
        if (ids.length() == 0 || ids.length() > 50) throw new IOException("Invalid batch");
        StringBuilder path = new StringBuilder("/xlive/web-room/v1/index/getRoomBaseInfo?req_biz=web_room_componet");
        for (int i = 0; i < ids.length(); i++) {
            long id = ids.getLong(i);
            if (id <= 0 || id > 999999999999L) throw new IOException("Invalid room");
            path.append("&room_ids=").append(id);
        }
        return BiliSource.request(path.toString()).getJSONObject("by_room_ids");
    }

    static JSONObject batchResult(JSONArray ids, JSONObject rows) throws JSONException {
        JSONObject result = new JSONObject();
        for (int i = 0; i < ids.length(); i++) {
            long id = ids.getLong(i);
            String key = String.valueOf(id);
            JSONObject row = rows.optJSONObject(key);
            if (row == null || row.optLong("room_id") != id) continue;
            try {
                result.put(key, metadata(id, row, row));
            } catch (IOException | JSONException invalid) {
                // Omit only this row. Rust keeps its previous timestamp and marks it stale.
            }
        }
        return result;
    }

    static JSONObject lookup(long room) throws Exception {
        if (room <= 0 || room > 999999999999L) throw new IOException("Invalid room");
        JSONObject init = BiliSource.request("/room/v1/Room/room_init?id=" + room);
        if (Thread.currentThread().isInterrupted()) throw new IOException();
        long uid = init.getLong("uid");
        long id = init.getLong("room_id");
        JSONObject info = batch(new JSONArray().put(id)).getJSONObject(String.valueOf(id));
        if (uid != info.getLong("uid") || (room != id && room != init.optLong("short_id")))
            throw new IOException("Inconsistent room");
        info.put("alias", init.optLong("short_id", info.optLong("alias")));
        if (Thread.currentThread().isInterrupted()) throw new IOException();
        if (info.optString("avatar").isEmpty()) {
            try {
                JSONObject users = BiliSource.request("/room/v1/Room/get_status_info_by_uids?uids%5B%5D=" + uid);
                JSONObject user = users.optJSONObject(String.valueOf(uid));
                if (user != null && user.optLong("room_id") == id && user.optLong("uid") == uid)
                    info.put("avatar", publicImage(user.optString("face")));
            } catch (IOException | JSONException | SecurityException unavailable) {
                // The room identity is already verified. Leave the initial-letter avatar in place.
            }
        }
        return info;
    }

    static long started(JSONObject detail) {
        long epoch = detail.optLong("live_time");
        if (epoch > 0) return epoch;
        try {
            LocalDateTime local = LocalDateTime.parse(detail.optString("live_time").replace(' ', 'T'));
            return Math.max(0, local.toEpochSecond(ZoneOffset.ofHours(8)));
        } catch (DateTimeParseException unknown) {
            return 0;
        }
    }

    static JSONObject metadata(long requested, JSONObject init, JSONObject detail) throws IOException, JSONException {
        long id = init.getLong("room_id"), uid = init.getLong("uid");
        long alias = init.optLong("short_id", 0);
        String name = detail.optString("uname").trim();
        if (id <= 0 || uid <= 0 || alias < 0 || requested <= 0 || (requested != id && requested != alias)
                || detail.getLong("room_id") != id || detail.getLong("uid") != uid
                || detail.optLong("short_id", alias) != alias || name.isEmpty() || detail.isNull("uname")) {
            throw new IOException("Inconsistent room");
        }
        Object state = detail.opt("live_status");
        int status = state instanceof Integer ? (int) state : -1;
        Object live = status == 1 ? Boolean.TRUE : status == 0 || status == 2 ? Boolean.FALSE : JSONObject.NULL;
        String cover = publicImage(detail.optString("cover_from_user"));
        if (cover.isEmpty()) cover = publicImage(detail.optString("cover"));
        if (cover.isEmpty()) cover = publicImage(detail.optString("keyframe"));
        return new JSONObject()
            .put("platform", "bilibili").put("id", id).put("alias", alias).put("uid", uid)
            .put("name", name).put("title", detail.isNull("title") ? "" : detail.optString("title"))
            .put("avatar", publicImage(detail.optString("face"))).put("cover", cover).put("live", live)
            .put("started", status == 1 ? started(detail) : 0)
            .put("updated", System.currentTimeMillis() / 1000);
    }

    // Download only public Bilibili image paths. Never forward query parameters or follow redirects.
    private static final Pattern IMAGE = Pattern.compile(
        "(?:https?:)?//(i[0-9]+\\.hdslb\\.com/bfs/[A-Za-z0-9_/-]+\\.(?:jpg|jpeg|png|webp|gif|avif))(?:[?#].*)?",
        Pattern.CASE_INSENSITIVE);

    static String publicImage(String value) {
        if (value == null || value.length() > 1024) return "";
        Matcher match = IMAGE.matcher(value);
        return match.matches() ? "https://" + match.group(1) : "";
    }

    void image(int token, String url, boolean avatar) {
        submit(images, token, () -> {
            String source = publicImage(url);
            if (source.isEmpty()) throw new IOException("Invalid thumbnail");
            int w = avatar ? 120 : 480, h = avatar ? 120 : 270;
            String resized = source + "@" + w + "w_" + h + "h_1c.jpg";
            String key = UUID.nameUUIDFromBytes(resized.getBytes(StandardCharsets.UTF_8)).toString();
            File file = new File(cache, key + ".bgra");
            if (file.length() == w * h * 4L) {
                file.setLastModified(System.currentTimeMillis());
            } else {
                byte[] jpeg = BiliSource.download(resized);
                save(file, decode(jpeg, w, h));
            }
            return new JSONObject().put("path", file.getAbsolutePath()).put("width", w).put("height", h);
        });
    }

    // Small source images can arrive a few pixels short. Accept only bounded
    // thumbnails within one pixel of the requested crop's aspect ratio.
    static boolean fitsThumbnail(int width, int height, int w, int h) {
        return width > 0 && height > 0 && width <= w && height <= h
            && Math.abs(width * h - height * w) <= Math.max(w, h);
    }

    private static byte[] decode(byte[] encoded, int w, int h) throws IOException {
        BitmapFactory.Options bounds = new BitmapFactory.Options();
        bounds.inJustDecodeBounds = true;
        BitmapFactory.decodeByteArray(encoded, 0, encoded.length, bounds);
        if (!fitsThumbnail(bounds.outWidth, bounds.outHeight, w, h)) throw new IOException("Invalid thumbnail size");
        bounds.inJustDecodeBounds = false;
        Bitmap bitmap = BitmapFactory.decodeByteArray(encoded, 0, encoded.length, bounds);
        if (bitmap == null) throw new IOException("Invalid image");
        try {
            Bitmap scaled = Bitmap.createScaledBitmap(bitmap, w, h, true);
            try {
                int[] pixels = new int[w * h];
                scaled.getPixels(pixels, 0, w, 0, 0, w, h);
                return bgra(pixels);
            } finally {
                if (scaled != bitmap) scaled.recycle();
            }
        } finally {
            bitmap.recycle();
        }
    }

    static byte[] bgra(int[] argb) {
        ByteBuffer bytes = ByteBuffer.allocate(argb.length * 4).order(ByteOrder.LITTLE_ENDIAN);
        bytes.asIntBuffer().put(argb);
        return bytes.array();
    }

    // Publish complete files only. A cache miss is safe even if Android evicts files independently.
    static synchronized void save(File file, byte[] bytes) throws IOException {
        File dir = file.getParentFile();
        if (!dir.mkdirs() && !dir.isDirectory()) throw new IOException("Thumbnail cache unavailable");
        File tmp = File.createTempFile("img", ".tmp", dir);
        try {
            Files.write(tmp.toPath(), bytes);
            Files.move(tmp.toPath(), file.toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING);
        } finally {
            tmp.delete();
        }
        File[] files = dir.listFiles();
        if (files == null) return;
        Arrays.sort(files, Comparator.comparingLong(File::lastModified).reversed());
        long used = file.length();
        for (File entry : files) {
            if (entry.equals(file)) continue;
            if (entry.getName().endsWith(".tmp")) {
                entry.delete();
            } else {
                used += entry.length();
                if (used > 32L * 1024 * 1024) entry.delete();
            }
        }
    }
}
