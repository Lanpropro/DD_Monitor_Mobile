package io.github.lanpropro.ddmonitor.gpui;

import static io.github.lanpropro.ddmonitor.gpui.Reconnect.Step.*;

public final class ReconnectTest {
    private static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    public static void main(String[] args) {
        Reconnect r = new Reconnect();
        check(!r.restored(0));
        r.failed(10,false,0,3);
        check(r.take(100,false,true,false,false) == NONE);
        check(r.restored(100));
        check(r.take(101,true,false,false,false) == NONE);
        check(r.take(101,true,true,true,false) == NONE);
        check(r.take(101,true,true,false,true) == NONE);
        check(r.take(102,true,true,false,false) == RESOLVE);
        check(r.take(103,true,true,false,false) == NONE);
        r.failed(200,true,0,2);
        check(r.delay(300) == 400 && r.take(699,true,true,false,false) == NONE);
        check(r.take(701,true,true,false,false) == CDN);
        long now = 1000;
        for (long delay : new long[]{1500,3000,6000}) {
            r.failed(now,true,1,2);
            check(r.delay(now) == delay);
            now += delay;
            check(r.take(now,true,true,false,false) == RESOLVE);
            r.playing(now,true);
            now += 100;
        }
        r.failed(now,true,0,0);
        check(!r.pending());
        check(r.restored(now));
        check(r.take(now,true,true,false,false) == RESOLVE);
        r.failed(now,true,0,0);
        check(r.take(now+1500,true,true,false,false) == RESOLVE);
        r.playing(now+1501,true);
        r.playing(now+32000,false);
        r.failed(now+34000,true,0,0);
        check(r.delay(now+34000) == 1500);
        System.out.println("ReconnectTest OK");
    }
}
