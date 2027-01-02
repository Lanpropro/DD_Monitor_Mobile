package io.github.lanpropro.ddmonitor.gpui;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.zip.InflaterInputStream;
import org.json.JSONArray;
import org.json.JSONObject;
import org.json.JSONException;

// Bilibili binary frames. Version 2 requests zlib, not Brotli.
final class BiliPackets {
    private static final int MAX = 1024 * 1024;
    private static final int MAX_RECORDS = 256;
    private int remaining = MAX, records;

    interface Sink {
        void authenticated(boolean ok);
        void message(Message message);
        void heartbeat();
    }

    static final class Message {
        final String text, name;
        final long uid;
        final int level, medal, type;
        final boolean moderator;

        Message(String text, String name, long uid, int level, int medal, int type, boolean moderator) {
            this.text = text;
            this.name = name;
            this.uid = uid;
            this.level = level;
            this.medal = medal;
            this.type = type;
            this.moderator = moderator;
        }
    }

    static byte[] packet(int operation, String payload) {
        byte[] data = payload.getBytes(StandardCharsets.UTF_8);
        int size = data.length + 16;
        return ByteBuffer.allocate(size).putInt(size).putShort((short)16).putShort((short)1)
            .putInt(operation).putInt(1).put(data).array();
    }

    static void read(byte[] packet, Sink sink) throws IOException {
        if (packet.length > MAX) throw new IOException();
        new BiliPackets().read(ByteBuffer.wrap(packet),sink,false);
    }

    private void read(ByteBuffer input, Sink sink, boolean nested) throws IOException {
        while (input.hasRemaining()) {
            if (input.remaining() < 16 || ++records > MAX_RECORDS) throw new IOException();
            int start = input.position();
            int length = input.getInt();
            int header = Short.toUnsignedInt(input.getShort());
            int version = Short.toUnsignedInt(input.getShort());
            int op = input.getInt();
            if (header < 16 || header > length || length > input.limit()-start) throw new IOException();
            int bytes = length-header;
            input.position(start+header);
            if (version == 2) {
                if (nested) throw new IOException();
                try (InflaterInputStream in = new InflaterInputStream(new ByteArrayInputStream(input.array(),input.position(),bytes));
                     ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                    byte[] buf = new byte[4096];
                    int n;
                    while ((n=in.read(buf))!=-1) {
                        if ((remaining-=n)<0) throw new IOException();
                        out.write(buf,0,n);
                    }
                    read(ByteBuffer.wrap(out.toByteArray()),sink,true);
                }
            } else if (op == 3) sink.heartbeat();
            else if ((op == 5 || op == 8) && version <= 1 && bytes <= 65536) {
                try {
                    JSONObject data = new JSONObject(new String(input.array(),input.position(),bytes,StandardCharsets.UTF_8));
                    if (op == 8) sink.authenticated(data.optInt("code",-1)==0);
                    else {
                        Message message = parse(data);
                        if (message != null) sink.message(message);
                    }
                } catch (JSONException ignored) {
                    // One malformed event must not discard other messages in this packet.
                }
            }
            input.position(start+length);
        }
    }

    private static String clean(String s, int limit) {
        String v = s.replace('\n',' ').replace('\r',' ').replace('\t',' ').trim();
        if (v.length() <= limit) return v;
        int cut = Character.isHighSurrogate(v.charAt(limit-1)) ? limit-1 : limit;
        return v.substring(0,cut) + "…";
    }

    static Message parse(JSONObject data) {
        String cmd = data.optString("cmd");
        if (!cmd.equals("DANMU_MSG") && !cmd.startsWith("DANMU_MSG:")) return null;
        JSONArray info = data.optJSONArray("info");
        if (info == null || !(info.opt(1) instanceof String)) return null;
        String text = clean(info.optString(1),120);
        if (text.isEmpty()) return null;
        JSONArray sender = info.optJSONArray(2), medal = info.optJSONArray(3);
        JSONArray level = info.optJSONArray(4), meta = info.optJSONArray(0);
        return new Message(text, sender == null ? "" : clean(sender.optString(1),24),
            sender == null ? 0 : Math.max(0,sender.optLong(0)),
            level == null ? -1 : level.optInt(0,-1),
            medal == null ? -1 : medal.optInt(0,0),
            meta == null ? 0 : meta.optInt(12),sender != null && sender.optInt(2)==1);
    }
}
