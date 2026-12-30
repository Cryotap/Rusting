package dev.rusting;

import dev.rusting.p2p.Messenger;
import dev.rusting.p2p.Requests;
import dev.rusting.p2p.Social;

import java.nio.ByteBuffer;
import java.time.Instant;
import java.time.ZoneId;
import java.time.format.DateTimeFormatter;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.stream.Collectors;

/** What the messages page is showing, and what its buttons do. */
public final class ChatView {
    public static final int SEND = 104;
    private static final int NEW_GROUP = 101, CHATS = 102, REQUESTS = 103, SOUND = 105, MAKE_GROUP = 106,
            LEAVE = 107, ADD = 109, FINDABLE = 110;
    private static final int SELECT = 128, PICK = 160, ACCEPT = 192, DECLINE = 208;
    private static final int LINES = 14;
    private static final DateTimeFormatter CLOCK = DateTimeFormatter.ofPattern("HH:mm").withZone(ZoneId.systemDefault());

    private final Social social;
    private final Messenger messenger;
    private final Requests requests;
    private final Share share;
    private int tab;
    private UUID selected;
    private final Set<UUID> picked = new LinkedHashSet<>();
    // the rows as last drawn, so a click means what the player saw
    private List<UUID> chats = List.of();
    private List<UUID> friends = List.of();
    private List<UUID> askers = List.of();

    ChatView(Social social, Messenger messenger, Requests requests, Share share) {
        this.social = social;
        this.messenger = messenger;
        this.requests = requests;
        this.share = share;
    }

    void write(Bridge bridge, boolean allowed) {
        ByteBuffer out = bridge.in;
        List<Messenger.Chat> all = messenger.chats();
        all = all.subList(0, Math.min(all.size(), 16));
        chats = all.stream().map(c -> c.id).toList();
        if (selected == null || !chats.contains(selected)) {
            selected = chats.isEmpty() ? null : chats.get(0);
        }
        out.put((byte) tab);
        out.put((byte) ((messenger.sound() ? 1 : 0) | (social.findable() ? 2 : 0) | (allowed ? 0 : 4)));
        String note = tab != 1 ? "" : social.findable() && share.defaultSkin()
                ? "Adding by name needs a custom skin; the default skins cannot carry it." : requests.note();
        bridge.putString(note);
        Map<UUID, Boolean> online = social.rows().stream()
                .collect(Collectors.toMap(Social.Row::id, r -> r.world() != null));
        out.put((byte) all.size());
        for (Messenger.Chat chat : all) {
            var lines = messenger.lines(chat.id);
            bridge.putString(chat.name);
            out.put((byte) ((chat.group() ? 1 : 0) | (online.getOrDefault(chat.id, false) ? 2 : 0)));
            out.put((byte) Math.min(chat.unread, 99));
            bridge.putString(lines.isEmpty() ? "" : lines.get(lines.size() - 1).text());
        }
        out.put((byte) (selected == null ? 255 : chats.indexOf(selected)));
        Messenger.Chat open = selected == null ? null : messenger.chat(selected);
        bridge.putString(open == null || !open.group() ? ""
                : open.members.stream().map(Messenger.Member::name).collect(Collectors.joining(", ")));
        List<Messenger.Line> lines = open == null ? List.of() : messenger.lines(selected);
        lines = lines.subList(Math.max(0, lines.size() - LINES), lines.size());
        out.put((byte) lines.size());
        for (Messenger.Line line : lines) {
            boolean mine = line.from().equals(social.publicId());
            out.put((byte) ((mine ? 1 : 0) | (mine && messenger.delivered(line.id()) ? 2 : 0)));
            bridge.putString(mine || !open.group() ? "" : line.name());
            bridge.putString(CLOCK.format(Instant.ofEpochMilli(line.time())));
            bridge.putString(line.text());
        }
        List<Social.Row> rows = social.rows().stream().filter(Social.Row::linked).toList();
        friends = rows.stream().map(Social.Row::id).toList();
        picked.retainAll(friends);
        out.put((byte) rows.size());
        for (Social.Row row : rows) {
            bridge.putString(row.name());
            out.put((byte) (picked.contains(row.id()) ? 1 : 0));
        }
        List<Requests.Incoming> asking = requests.incoming();
        askers = asking.stream().map(Requests.Incoming::id).toList();
        out.put((byte) asking.size());
        for (Requests.Incoming who : asking) {
            bridge.putString(who.name());
        }
    }

    /** The page is on screen: what it shows counts as read. */
    void shown() {
        messenger.watch();
        if (tab == 0 && selected != null) {
            messenger.read(selected);
        }
    }

    /**
     * @param typed what is in the text box
     * @return whether the box was used and should be emptied
     */
    public boolean action(int code, String typed) {
        if (code == CHATS || code == REQUESTS) {
            tab = code == CHATS ? 0 : 1;
            return true;
        } else if (code == NEW_GROUP) {
            tab = tab == 2 ? 0 : 2;
            picked.clear();
        } else if (code == SEND) {
            return selected != null && messenger.send(selected, typed);
        } else if (code == SOUND) {
            messenger.toggleSound();
        } else if (code == MAKE_GROUP) {
            UUID made = messenger.createGroup(new ArrayList<>(picked));
            if (made != null) {
                selected = made;
                tab = 0;
                picked.clear();
            }
        } else if (code == LEAVE && selected != null) {
            messenger.leave(selected);
        } else if (code == ADD) {
            requests.add(typed);
            return true;
        } else if (code == FINDABLE) {
            social.findable(!social.findable());
        } else if (code >= SELECT && code < SELECT + chats.size() && code < PICK) {
            selected = chats.get(code - SELECT);
            return true;
        } else if (code >= PICK && code < PICK + friends.size() && code < ACCEPT) {
            UUID id = friends.get(code - PICK);
            if (!picked.remove(id) && picked.size() < Messenger.GROUP_SIZE - 1) {
                picked.add(id);
            }
        } else if (code >= ACCEPT && code < ACCEPT + askers.size() && code < DECLINE) {
            requests.accept(askers.get(code - ACCEPT));
        } else if (code >= DECLINE && code < DECLINE + askers.size()) {
            requests.decline(askers.get(code - DECLINE));
        }
        return false;
    }

    /** Messages that have arrived since last asked. */
    public int takeArrived() {
        return messenger.takeArrived();
    }

    public String newest() {
        return messenger.newest();
    }

    public boolean sound() {
        return messenger.sound();
    }
}
