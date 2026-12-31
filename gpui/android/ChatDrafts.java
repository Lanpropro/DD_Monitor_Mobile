package io.github.lanpropro.ddmonitor.gpui;

import java.util.LinkedHashMap;
import org.json.JSONObject;

// Memory only. Opening the editor does not submit. A different identity must explicitly
// acknowledge the old draft even when the room number has not changed.
final class ChatDrafts {
    interface Sender { boolean post(AccountBook.User user,long room,String text) throws Exception; }
    static final class Draft {
        final long room, source;
        final int generation, revision;
        final long owner;
        String text="";
        boolean check;
        Draft(AccountBook book,long room,long source,int generation) {
            this.room=room;
            this.source=source;
            this.generation=generation;
            revision=book.revision;
            owner=book.current;
        }
    }
    private final LinkedHashMap<Long,Draft> drafts=new LinkedHashMap<>();
    private Draft pending;
    private AccountBook.User author;
    Draft open(AccountBook book,long room,long source,int generation) {
        Draft d=new Draft(book,room,source,generation);
        Draft prev=drafts.get(room);
        if (prev!=null) {
            d.text=prev.text;
            d.check=prev.check || prev.revision!=d.revision || prev.generation!=d.generation || prev.source!=d.source;
        }
        return d;
    }
    void keep(Draft d) {
        drafts.remove(d.room);
        if (!d.text.trim().isEmpty()) drafts.put(d.room,d);
        if (drafts.size()>32) drafts.remove(drafts.keySet().iterator().next());
    }
    boolean begin(Draft d,AccountBook book,long source,int generation,boolean checked) {
        if (pending!=null || book.active()==null || d.owner!=book.current || d.revision!=book.revision ||
                d.source!=source || d.generation!=generation || d.room<=0 || d.text.trim().isEmpty() ||
                d.text.codePointCount(0,d.text.length())>100 || (d.check && !checked)) return false;
        d.check=false;
        keep(d);
        author=book.active();
        pending=d;
        return true;
    }
    boolean submit(Sender sender) throws Exception {
        Draft d=pending;
        return d!=null && sender.post(author,d.room,d.text);
    }
    void finish(boolean success) {
        if (pending!=null && success) {
            drafts.remove(pending.room);
            pending.text="";
        }
        author=null;
        pending=null;
    }
    static boolean accepted(JSONObject result) {
        if (result.optInt("code",-1)!=0 || !empty(result)) return false;
        JSONObject data=result.optJSONObject("data");
        return data==null || empty(data);
    }
    private static boolean empty(JSONObject j) {
        for(String key:new String[]{"message","msg"}) {
            if(j.isNull(key)) continue;
            String s=j.optString(key).trim();
            if (!s.isEmpty() && !"0".equals(s)) return false;
        }
        return true;
    }
}
