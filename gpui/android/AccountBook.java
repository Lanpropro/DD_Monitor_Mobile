package io.github.lanpropro.ddmonitor.gpui;

import java.io.IOException;
import java.util.ArrayList;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

// Credentials live only on the Android side. The wall gets the public display names.
final class AccountBook {
    static final class User {
        final long id;
        final String name, session, csrf, device;
        User(long id, String name, String session, String csrf, String device) throws IOException {
            if (id <= 0 || name.trim().isEmpty() || name.length() > 128 ||
                !safe(session) || !safe(csrf) || (!device.isEmpty() && !safe(device)))
                throw new IOException("Invalid account");
            this.id=id;
            this.name=name;
            this.session=session;
            this.csrf=csrf;
            this.device=device;
        }
        private static boolean safe(String value) {
            return value.length() <= 4096 && value.matches("[\\x21-\\x7e&&[^;,]]+");
        }
        String header() {
            return "SESSDATA="+session+"; bili_jct="+csrf+(device.isEmpty()?"":"; buvid3="+device);
        }
    }
    interface Storage { void save(AccountBook book) throws Exception; }

    final ArrayList<User> users = new ArrayList<>();
    long current, primary;
    int revision;
    private final java.util.HashMap<Long,Long> preferred=new java.util.HashMap<>();
    long preference(long room) { return preferred.getOrDefault(room,0L); }
    AccountBook prefer(Storage store,long room,long user) throws Exception {
        if (room<=0 || (user!=0 && find(user)==null)) throw new IOException("Missing identity");
        AccountBook result=change(b->{},null,0,current,primary);
        if(user==0) result.preferred.remove(room); else result.preferred.put(room,user);
        store.save(result);
        return result;
    }
    User find(long id) {
        for (User u : users) if (u.id==id) return u;
        return null;
    }
    User active() { return find(current); }
    User display() { return find(primary==0?current:primary); }
    JSONObject view() throws JSONException {
        User a=active(), d=display();
        return new JSONObject().put("current",a==null?"":a.name).put("display",d==null?"":d.name)
            .put("count",users.size()).put("revision",revision);
    }
    JSONObject encode() throws JSONException {
        JSONArray rows=new JSONArray();
        for (User u:users) rows.put(new JSONObject().put("id",u.id).put("name",u.name)
            .put("session",u.session).put("csrf",u.csrf).put("device",u.device));
        JSONArray rules=new JSONArray();
        for(Long room:preferred.keySet()) rules.put(new JSONArray().put(room).put(preferred.get(room)));
        return new JSONObject().put("version",1).put("current",current).put("primary",primary).put("users",rows).put("rules",rules);
    }
    static AccountBook decode(JSONObject d) throws Exception {
        if (d.getInt("version")!=1) throw new IOException("Unknown account file");
        AccountBook b=new AccountBook();
        b.current=d.getLong("current");
        b.primary=d.getLong("primary");
        JSONArray rows=d.getJSONArray("users");
        for (int i=0;i<rows.length();i++) {
            JSONObject j=rows.getJSONObject(i);
            long id=j.getLong("id");
            if (b.find(id)!=null) throw new IOException("Duplicate identity");
            b.users.add(new User(id,j.getString("name"),j.getString("session"),j.getString("csrf"),j.getString("device")));
        }
        if ((b.current!=0 && b.active()==null) || (b.primary!=0 && b.find(b.primary)==null))
            throw new IOException("Missing identity");
        JSONArray rules=d.optJSONArray("rules");
        if(rules!=null) for(int i=0;i<rules.length();i++) {
            JSONArray row=rules.getJSONArray(i);
            b.preferred.put(row.getLong(0),row.getLong(1));
        }
        return b;
    }

    // The original stays authoritative until verification and atomic storage both succeed.
    AccountBook change(Storage storage, User login, long remove, long selected, long shown) throws Exception {
        AccountBook next=new AccountBook();
        for (User u:users) if (u.id!=remove && (login==null || u.id!=login.id)) next.users.add(u);
        if (login!=null) next.users.add(login);
        next.current=selected;
        next.primary=shown;
        if ((selected!=0 && next.active()==null) || (shown!=0 && next.find(shown)==null))
            throw new IOException("Missing identity");
        next.revision=revision+(selected!=current || login!=null?1:0);
        for(Long room:preferred.keySet()){
            long id=preferred.get(room);
            // Keep only an unavailable marker after logout, never a reference to the old account.
            next.preferred.put(room,id==remove?-1L:id);
        }
        storage.save(next);
        return next;
    }
}
