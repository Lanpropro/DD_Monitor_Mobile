package io.github.lanpropro.ddmonitor.gpui;

import android.app.Instrumentation;
import android.net.TrafficStats;
import android.os.Bundle;
import android.os.Process;
import android.os.SystemClock;

// Opt-in test APK only. Forward the numeric diagnostic timeline to the attached
// test runner without retaining an unbounded history or reading private files.
final class SoakTest {
    static void measure(Instrumentation runner, TabletActivity activity, int minutes) {
        Diagnostics diag = activity.diagnostics;
        runner.runOnMainSync(() -> diag.command("begin"));
        try {
            long start = SystemClock.elapsedRealtime();
            long previous = -1;
            for (int step = 0; step <= minutes * 2; step++) {
                long remaining = start + step * 30000L - SystemClock.elapsedRealtime();
                if (remaining > 0) SystemClock.sleep(remaining);
                String[] snapshot = {null};
                runner.runOnMainSync(() -> {
                    if (activity.hasWindowFocus() && !activity.isDestroyed()) {
                        diag.command("mark");
                        snapshot[0] = diag.report();
                    }
                });
                if (snapshot[0] == null) throw new IllegalStateException("Test window lost focus");
                long newest = previous;
                int count = 0;
                StringBuilder lines = new StringBuilder("\n");
                for (String row : snapshot[0].split("\n")) {
                    int end = row.indexOf('\t');
                    if (end < 1 || !Character.isDigit(row.charAt(0))) continue;
                    long time = Long.parseLong(row.substring(0, end));
                    if (time <= previous) continue;
                    if (row.contains("\tSYSTEM\t")) count = Integer.parseInt(row.split("\t")[6]);
                    newest = Math.max(newest, time);
                    lines.append(row).append('\n');
                }
                if (count != 4) throw new IllegalStateException("Expected four sessions");
                lines.append("SAMPLE ").append(step).append(' ').append(newest)
                    .append(' ').append(Process.getElapsedCpuTime())
                    .append(' ').append(TrafficStats.getUidRxBytes(Process.myUid()))
                    .append(' ').append(TrafficStats.getUidTxBytes(Process.myUid())).append('\n');
                Bundle b = new Bundle();
                b.putString("stream",lines.toString());
                runner.sendStatus(0,b);
                previous = newest;
            }
        } finally {
            runner.runOnMainSync(() -> diag.command("stop"));
        }
    }
}
