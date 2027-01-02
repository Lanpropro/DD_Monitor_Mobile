package io.github.lanpropro.ddmonitor.gpui;

// Public destinations only. No credentials, account state, draft or playback URL crosses apps.
final class BiliDestination {
    final String web, deepLink;
    private BiliDestination(String web,String deepLink) {
        this.web=web;
        this.deepLink=deepLink;
    }
    static BiliDestination login() {
        return new BiliDestination("https://passport.bilibili.com/h5-app/passport/login",null);
    }
    static BiliDestination room(long id) {
        if(id<=0 || id>999999999999L) throw new IllegalArgumentException("Invalid room");
        return new BiliDestination("https://live.bilibili.com/"+id,"bilibili://live/"+id);
    }
    static BiliDestination profile(long uid) {
        if(uid<=0) throw new IllegalArgumentException("Invalid profile");
        return new BiliDestination("https://space.bilibili.com/"+uid,"bilibili://space/"+uid);
    }
    interface Launcher {
        boolean open(String packageName,String url);
    }
    boolean openApp(Launcher launcher) {
        for(String app:new String[]{"tv.danmaku.bili","tv.danmaku.bilibilihd"}) {
            if(launcher.open(app,deepLink)) return true;
            if(deepLink!=null && launcher.open(app,web)) return true;
        }
        return false;
    }
}
