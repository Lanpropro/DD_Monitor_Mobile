package io.github.lanpropro.ddmonitor.gpui;

import org.json.JSONObject;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.zip.DeflaterOutputStream;

public final class BiliPacketsTest implements BiliPackets.Sink {
    private int ok, count, beat;
    private BiliPackets.Message last;
    private static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }
    public void heartbeat() { beat++; }
    public void authenticated(boolean accepted) { ok = accepted ? 1 : -1; }
    public void message(BiliPackets.Message m) { count++; last = m; }

    private static byte[] zip(byte[] src) throws IOException {
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        try (DeflaterOutputStream stream=new DeflaterOutputStream(output)) { stream.write(src); }
        int n=output.size()+16;
        return ByteBuffer.allocate(n).putInt(n).putShort((short)16).putShort((short)2)
            .putInt(5).putInt(1).put(output.toByteArray()).array();
    }
    private void bad(byte[] bytes) {
        try { BiliPackets.read(bytes,this); throw new AssertionError("accepted malformed data"); }
        catch (IOException expected) {}
    }
    public static void main(String[] args) throws Exception {
        BiliPacketsTest t = new BiliPacketsTest();
        BiliPackets.read(BiliPackets.packet(8,"{\"code\":-101}"),t);
        check(t.ok==-1);
        BiliPackets.read(BiliPackets.packet(8,"{\"code\":0}"),t);
        BiliPackets.read(BiliPackets.packet(3,""),t);
        check(t.ok==1 && t.beat==1);
        String msg = "{\"cmd\":\"DANMU_MSG:variant\",\"info\":[[],\"测试AbC\",[42,\"用户\",1],[3],[8]]}";
        ByteArrayOutputStream batch = new ByteArrayOutputStream();
        for (String s:new String[]{"{}",msg,"..",msg}) batch.write(BiliPackets.packet(5,s));
        BiliPackets.read(zip(batch.toByteArray()),t);
        check(t.count==2 && t.last.uid==42 && t.last.level==8 && t.last.medal==3 && t.last.moderator);
        t.bad(new byte[16]);
        t.bad(Arrays.copyOf(BiliPackets.packet(5,msg),20));
        t.bad(zip(zip(batch.toByteArray())));
        t.bad(zip(new byte[1024*1024+1]));
        for (String config:new String[]{"{\"level\":10}","{\"medal\":4}","{\"users\":\"76，42\"}",
             "{\"users\":\"用户\"}","{\"words\":\"abc\"}"})
            check(!new ChatFilter(new JSONObject(config)).accept(t.last,0));
        ChatFilter filter=new ChatFilter(new JSONObject("{\"highlights\":\"42\",\"plain\":true}"));
        check(filter.highlight(t.last) && filter.accept(t.last,1) && !filter.accept(t.last,2) && filter.accept(t.last,10001));
        check(!filter.accept(new BiliPackets.Message("图","",0,0,0,1,false),10002));
        check(new ChatFilter(new JSONObject("{\"level\":10}")).accept(
            new BiliPackets.Message("可见","",0,-1,-1,0,false),10002));
        System.out.println("BiliPacketsTest OK");
    }
}
