package io.github.lanpropro.ddmonitor.gpui;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.content.pm.ResolveInfo;
import android.net.Uri;
import java.util.LinkedHashSet;

final class BiliLinks {
    private final Activity host;
    BiliLinks(Activity host) { this.host=host; }

    private static Intent view(String url) {
        return new Intent(Intent.ACTION_VIEW,Uri.parse(url)).addCategory(Intent.CATEGORY_BROWSABLE);
    }
    private boolean start(Intent intent) {
        if(intent==null) return false;
        try {
            host.startActivity(intent);
            return true;
        } catch (ActivityNotFoundException | SecurityException unavailable) {
            return false;
        }
    }
    boolean app(BiliDestination target) {
        return target.openApp((name,url)->{
            if(url!=null) return start(view(url).setPackage(name));
            return start(host.getPackageManager().getLaunchIntentForPackage(name));
        });
    }
    boolean browser(BiliDestination target) {
        // Resolve generic HTTPS handlers without launching the probe or following app links.
        PackageManager pm=host.getPackageManager();
        Intent probe=view("https://example.invalid/");
        LinkedHashSet<String> browsers=new LinkedHashSet<>();
        for(ResolveInfo item:pm.queryIntentActivities(probe,PackageManager.MATCH_DEFAULT_ONLY)) {
            if(item.activityInfo!=null && item.activityInfo.exported) browsers.add(item.activityInfo.packageName);
        }
        if(browsers.isEmpty()) return false;
        ResolveInfo preferred=pm.resolveActivity(probe,PackageManager.MATCH_DEFAULT_ONLY);
        if(preferred!=null && preferred.activityInfo!=null && browsers.contains(preferred.activityInfo.packageName))
            return start(view(target.web).setPackage(preferred.activityInfo.packageName));
        java.util.Iterator<String> names=browsers.iterator();
        Intent first=view(target.web).setPackage(names.next());
        if(!names.hasNext()) return start(first);
        Intent chooser=Intent.createChooser(first,"选择浏览器");
        java.util.ArrayList<Intent> others=new java.util.ArrayList<>();
        while(names.hasNext()) others.add(view(target.web).setPackage(names.next()));
        return start(chooser.putExtra(Intent.EXTRA_INITIAL_INTENTS,others.toArray(new Intent[0])));
    }
}
