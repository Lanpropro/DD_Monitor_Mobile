package io.github.lanpropro.ddmonitor.gpui;

import java.util.HashSet;
import java.util.LinkedHashMap;
import java.util.Locale;
import java.util.Set;
import org.json.JSONObject;

final class ChatFilter {
    private final Set<String> words = new HashSet<>(), blocked = new HashSet<>(), marked = new HashSet<>();
    private final LinkedHashMap<String, Long> recent = new LinkedHashMap<>();
    private final boolean dedup, plain;
    private final int level, medal;

    ChatFilter(JSONObject config) {
        split(words,config.optString("words"));
        split(blocked,config.optString("users"));
        split(marked,config.optString("highlights"));
        dedup = config.optBoolean("dedup",true);
        plain = config.optBoolean("plain");
        level = config.optInt("level");
        medal = config.optInt("medal");
    }

    private static void split(Set<String> into,String list) {
        for (String s : list.toLowerCase(Locale.ROOT).split("[,，;；\n]")) {
            if (!s.trim().isEmpty()) into.add(s.trim());
        }
    }

    private boolean matches(Set<String> terms, BiliPackets.Message m) {
        return (m.uid>0 && terms.contains(Long.toString(m.uid))) || terms.contains(m.name.toLowerCase(Locale.ROOT));
    }

    boolean highlight(BiliPackets.Message m) { return matches(marked,m); }

    boolean accept(BiliPackets.Message m, long now) {
        if (plain && m.type!=0 || matches(blocked,m)) return false;
        if (m.level>=0 && m.level<level || m.medal>=0 && m.medal<medal) return false;
        String text = m.text.toLowerCase(Locale.ROOT);
        for (String term : words) if (text.contains(term)) return false;
        if (dedup) {
            Long previous = recent.get(text);
            if (previous != null && now-previous<10000) return false;
            recent.remove(text);
            recent.put(text,now);
            if (recent.size()>128) recent.remove(recent.keySet().iterator().next());
        }
        return true;
    }
}
