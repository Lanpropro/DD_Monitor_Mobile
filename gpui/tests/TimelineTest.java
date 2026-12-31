package io.github.lanpropro.ddmonitor.gpui;

import static io.github.lanpropro.ddmonitor.gpui.Timeline.Event.*;

public final class TimelineTest {
    private static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }
    public static void main(String[] args) {
        Timeline t = new Timeline();
        t.record(0,0,0,MARK);
        check(t.report().isEmpty());
        t.begin(100,6,36,true);
        t.record(140,2,1,RESOLVED,1,40,250,1);
        t.playback(150,2,1,"frame");
        t.tap(160,2,1,"Refresh");
        for (String raw : new String[]{"Cookie: SESSDATA=SECRET","https://server/?token=SECRET",
                 "/data/user/0/SECRET", "账号SECRET","frame\nSECRET", "Error\n at SECRET", "Refresh\tSECRET","弹幕SECRET"}) {
            t.playback(170,2,1,raw);
            t.tap(180,2,1,raw);
        }
        t.end(200);
        String r = t.report();
        check(t.size()==4 && !r.contains("SECRET") && r.contains("40\t2\t1\tRESOLVED") && r.contains("TAP_Refresh"));
        check(t.preview()[0].contains("解析用时 40 ms") && t.preview()[1].contains("首帧已送达"));
        t.record(220,0,0,ACTIVE);
        check(r.equals(t.report()));
        t.begin(300,7,36,false);
        for (int i=0;i<Timeline.LIMIT+3;i++) t.record(300+i,1,1,OUTPUT,i);
        check(t.size()==Timeline.LIMIT && t.report().contains("discarded=3") && !t.report().contains("TAP_Refresh"));
        t.clear();
        check(!t.active() && t.report().isEmpty());
        System.out.println("TimelineTest OK");
    }
}
