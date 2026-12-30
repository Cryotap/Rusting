package dev.rusting.p2p;

import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.IOException;
import java.io.ByteArrayOutputStream;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.GeneralSecurityException;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Text messages between friends, with no server. Each person leaves a sealed
 * box in the DHT for each of the others holding whatever they have not yet
 * confirmed reading, so nothing is lost while both are around.
 */
public final class Messenger {
    public static final int LONGEST = 200;
    public static final int GROUP_SIZE = 8;
    private static final int KEPT = 60;
    private static final int WAITING = 40;
    private static final int TEXT = 1, GROUP = 2, LEAVE = 3;
    /** where the sender can be reached directly; numbered 0 so nothing waits on it */
    private static final int HERE = 5;
    private static final UUID DIRECT = new UUID(0, 0);
    /** What fits in one box once it has been sealed. */
    private static final int BOX = 960;

    /** One line of a conversation. */
    public record Line(long id, UUID from, String name, long time, String text) {
    }

    public record Member(UUID id, String name, byte[] key) {
    }

    /** A friend or a group you can write to. */
    public static final class Chat {
        public final UUID id;
        public String name;
        /** who made the group; null for a friend */
        public UUID owner;
        public final List<Member> members = new ArrayList<>();
        public final List<Line> lines = new ArrayList<>();
        public int unread;

        Chat(UUID id, String name) {
            this.id = id;
            this.name = name;
        }

        public boolean group() {
            return owner != null;
        }
    }

    private record Packet(long seq, int kind, UUID group, long time, byte[] body) {
    }

    private static final class Peer {
        final List<Packet> outbox = new ArrayList<>();
        /** the newest of theirs we have taken */
        long seen;
        boolean dirty;
        long published;
        long visited;
        volatile boolean visiting;
    }

    private final Social social;
    private final Path file;
    private final Map<UUID, Chat> chats = new LinkedHashMap<>();
    private final Map<UUID, Peer> peers = new HashMap<>();
    private final AtomicInteger arrived = new AtomicInteger();
    private final Object wake = new Object();
    private volatile String newest = "";
    private volatile long watchedUntil;
    private boolean nudged;
    private boolean changed;
    private boolean sound = true;
    private long last;
    private volatile Link link;

    public Messenger(Social social, Path root) {
        this.social = social;
        this.file = root.resolve("chat.dat");
        load();
    }

    // what the screen needs

    /** Every friend, then every group, newest talk first. */
    public synchronized List<Chat> chats() {
        for (Map.Entry<UUID, String> friend : social.friends().entrySet()) {
            chats.computeIfAbsent(friend.getKey(), id -> new Chat(id, friend.getValue()));
        }
        chats.values().removeIf(c -> !c.group() && !social.friends().containsKey(c.id));
        List<Chat> list = new ArrayList<>(chats.values());
        list.sort((a, b) -> Long.compare(newest(b), newest(a)));
        return list;
    }

    private static long newest(Chat chat) {
        return chat.lines.isEmpty() ? 0 : chat.lines.get(chat.lines.size() - 1).time();
    }

    public synchronized Chat chat(UUID id) {
        chats();
        return chats.get(id);
    }

    public synchronized List<Line> lines(UUID id) {
        Chat chat = chats.get(id);
        return chat == null ? List.of() : List.copyOf(chat.lines);
    }

    /** Whether everyone has confirmed having this line of yours. */
    public synchronized boolean delivered(long line) {
        return peers.values().stream().noneMatch(p -> p.outbox.stream().anyMatch(k -> k.time == line && k.kind == TEXT));
    }

    public synchronized void read(UUID id) {
        Chat chat = chats.get(id);
        if (chat != null && chat.unread > 0) {
            chat.unread = 0;
            changed = true;
        }
    }

    public synchronized boolean sound() {
        return sound;
    }

    public synchronized void toggleSound() {
        sound = !sound;
        changed = true;
        nudge();
    }

    /** How many messages have come in since last asked. */
    public int takeArrived() {
        return arrived.getAndSet(0);
    }

    /** What to tell the player about the latest arrival. */
    public String newest() {
        return newest;
    }

    /** Called each frame the chat is on screen, so replies are looked for more often. */
    public void watch() {
        long now = System.currentTimeMillis();
        boolean opened = now > watchedUntil;
        watchedUntil = now + 3_000;
        if (opened) {
            nudge();
        }
    }

    // what the player does

    /** Sends to a friend or a group; false if there was nothing to send or nowhere for it to go. */
    public synchronized boolean send(UUID to, String typed) {
        Chat chat = chats.get(to);
        String text = clean(typed, LONGEST);
        if (chat == null || text.isEmpty()) {
            return false;
        }
        List<UUID> others = chat.group()
                ? chat.members.stream().map(Member::id).filter(id -> !id.equals(social.self())).toList()
                : List.of(to);
        if (others.isEmpty() || others.stream().anyMatch(id -> peer(id).outbox.size() >= WAITING)) {
            return false;
        }
        long time = next();
        for (UUID other : others) {
            queue(other, TEXT, chat.group() ? to : DIRECT, time, text.getBytes(StandardCharsets.UTF_8));
        }
        add(chat, new Line(time, social.self(), social.name(), time, text));
        others.forEach(this::push);
        nudge();
        return true;
    }

    /** A new group of you and some friends; null if it cannot be made. */
    public synchronized UUID createGroup(List<UUID> with) {
        Map<UUID, String> friends = social.friends();
        Map<UUID, byte[]> keys = social.keys();
        List<UUID> ids = with.stream().filter(id -> friends.containsKey(id) && keys.containsKey(id)).distinct().toList();
        if (ids.size() < 2 || ids.size() >= GROUP_SIZE) {
            return null;
        }
        String name = social.name();
        for (UUID id : ids) {
            name += ", " + friends.get(id);
        }
        Chat group = new Chat(UUID.randomUUID(), clean(name, 30));
        group.owner = social.self();
        group.members.add(new Member(social.self(), social.name(), social.publicKey()));
        for (UUID id : ids) {
            group.members.add(new Member(id, friends.get(id), keys.get(id)));
        }
        chats.put(group.id, group);
        byte[] description = describe(group);
        long time = next();
        for (UUID id : ids) {
            queue(id, GROUP, group.id, time, description);
        }
        changed = true;
        nudge();
        return group.id;
    }

    /** Leaves a group, or clears the history with a friend. */
    public synchronized void leave(UUID id) {
        Chat chat = chats.get(id);
        if (chat == null) {
            return;
        }
        if (chat.group()) {
            long time = next();
            chat.members.stream().filter(m -> !m.id().equals(social.self()))
                    .forEach(m -> queue(m.id(), LEAVE, id, time, new byte[0]));
            chats.remove(id);
        } else {
            chat.lines.clear();
            chat.unread = 0;
        }
        changed = true;
        nudge();
    }

    /** Something to tell the player about, with the pop. */
    void announce(String what) {
        newest = what;
        arrived.incrementAndGet();
    }

    /** Whether there is a direct line to this friend right now. */
    public boolean direct(UUID friend) {
        Link line = link;
        return line != null && line.up(friend);
    }

    // the network

    /** Opens the direct line beside the DHT. */
    public void connect(List<InetSocketAddress> entry, boolean loopback) throws IOException {
        Link line = new Link(entry, social.identity(), social.self(), id -> reachable().get(id), loopback);
        link = line;
        line.listen((from, box) -> {
            if (take(from, box)) {
                // says it arrived without waiting for the next look
                push(from);
                nudge();
            }
        });
        line.find();
    }

    private void push(UUID to) {
        Link line = link;
        if (line != null) {
            line.push(to, compose(to));
        }
    }

    /** Holds the direct lines open and resends what has not been confirmed. */
    public void tend() {
        Link line = link;
        if (line == null) {
            return;
        }
        line.find();
        for (UUID id : reachable().keySet()) {
            boolean waiting;
            synchronized (this) {
                waiting = !peer(id).outbox.isEmpty();
            }
            line.tend(id, waiting, () -> compose(id));
        }
    }

    public void start(List<InetSocketAddress> entry) {
        try {
            connect(entry, false);
        } catch (IOException e) {
            // messages still go by way of the DHT
        }
        Thread thread = new Thread(() -> run(entry), "rusting-chat");
        thread.setDaemon(true);
        thread.start();
    }

    private void run(List<InetSocketAddress> entry) {
        ExecutorService pool = Executors.newFixedThreadPool(4, task -> {
            Thread t = new Thread(task, "rusting-chat-net");
            t.setDaemon(true);
            return t;
        });
        // one socket each, kept, so that the way to a box is only found once
        ThreadLocal<Dht> own = ThreadLocal.withInitial(() -> {
            try {
                return new Dht(entry);
            } catch (IOException e) {
                throw new java.io.UncheckedIOException(e);
            }
        });
        while (true) {
            try {
                tend();
                long now = System.currentTimeMillis();
                long every = now < watchedUntil ? 1_500 : 6_000;
                // each friend on their own, so a slow look never holds up another's message
                reachable().forEach((id, key) -> {
                    Peer peer;
                    synchronized (this) {
                        peer = peer(id);
                        if (peer.visiting || !peer.dirty && now - peer.visited < every) {
                            return;
                        }
                        peer.visiting = true;
                        peer.visited = now;
                    }
                    pool.execute(() -> {
                        try {
                            visit(own.get(), id, key);
                        } finally {
                            peer.visiting = false;
                        }
                    });
                });
                save();
            } catch (IOException | RuntimeException e) {
                // tried again shortly
            }
            synchronized (wake) {
                try {
                    wake.wait(500);
                } catch (InterruptedException stop) {
                    return;
                }
            }
        }
    }

    /** One look in every box and one delivery to whoever needs it. */
    public void round(Dht dht) throws IOException, GeneralSecurityException {
        for (Map.Entry<UUID, byte[]> peer : reachable().entrySet()) {
            visit(dht, peer.getKey(), peer.getValue());
        }
        save();
    }

    /** Friends and group members. */
    private synchronized Map<UUID, byte[]> reachable() {
        Map<UUID, byte[]> out = new LinkedHashMap<>();
        chats.values().forEach(c -> c.members.forEach(m -> out.put(m.id(), m.key())));
        out.putAll(social.keys());
        out.remove(social.self());
        return out;
    }

    private void visit(Dht dht, UUID id, byte[] key) {
        try {
            // ours goes out first: whatever was just typed should not wait on a look
            leave(dht, id, key);
            Keys.Channel theirs = Keys.channel(social.identity(), key, label(key));
            Dht.Note note = dht.get(theirs.publicKey());
            byte[] plain = note == null ? null : Keys.open(theirs.seal(), note.value());
            if (plain != null) {
                take(id, plain);
                leave(dht, id, key);
            }
        } catch (IOException | GeneralSecurityException | RuntimeException e) {
            // this one can wait for the next round
        }
    }

    private void leave(Dht dht, UUID id, byte[] key) throws IOException, GeneralSecurityException {
        byte[] box = box(id);
        if (box == null) {
            return;
        }
        Keys.Channel mine = Keys.channel(social.identity(), key, label(social.publicKey()));
        if (dht.put(mine, next(), Keys.seal(mine.seal(), box)) == 0) {
            synchronized (this) {
                // nobody took it: owed still, but give the network ten seconds
                peer(id).published = System.currentTimeMillis() - 110_000;
            }
        }
    }

    private static byte[] label(byte[] sender) {
        return Keys.join("chat".getBytes(StandardCharsets.US_ASCII), sender);
    }

    /** The box to leave for this person now, or null if theirs is up to date. */
    private synchronized byte[] box(UUID id) {
        Peer peer = peer(id);
        long now = System.currentTimeMillis();
        // the DHT forgets after a while, and our addresses change
        boolean stale = now - peer.published > 120_000;
        if (!peer.dirty && !stale) {
            return null;
        }
        peer.dirty = false;
        peer.published = now;
        return compose(id);
    }

    private synchronized byte[] compose(UUID id) {
        Peer peer = peer(id);
        ByteBuffer out = ByteBuffer.allocate(BOX);
        out.putLong(peer.seen);
        Link line = link;
        if (line != null) {
            put(out, new Packet(0, HERE, DIRECT, 0, line.addresses()));
        }
        for (Packet p : peer.outbox) {
            if (out.remaining() < 35 + p.body.length) {
                break;
            }
            put(out, p);
        }
        return java.util.Arrays.copyOf(out.array(), out.position());
    }

    private static void put(ByteBuffer out, Packet p) {
        out.putLong(p.seq).put((byte) p.kind).putLong(p.group.getMostSignificantBits())
                .putLong(p.group.getLeastSignificantBits()).putLong(p.time).putShort((short) p.body.length).put(p.body);
    }

    /** Reads a box left for us. Its sender is known to be who the key says. */
    private synchronized boolean take(UUID from, byte[] plain) {
        Peer peer = peer(from);
        ByteBuffer in = ByteBuffer.wrap(plain);
        long read = in.getLong();
        boolean fresh = false;
        if (peer.outbox.removeIf(p -> p.seq <= read)) {
            changed = true;
            // send on whatever did not fit last time
            peer.dirty |= !peer.outbox.isEmpty();
        }
        while (in.remaining() >= 35) {
            long seq = in.getLong();
            int kind = in.get();
            UUID group = new UUID(in.getLong(), in.getLong());
            long time = in.getLong();
            byte[] body = new byte[Math.min(in.getShort() & 0xffff, in.remaining())];
            in.get(body);
            Link line = link;
            if (kind == HERE && line != null) {
                line.learn(from, body);
            }
            if (seq <= peer.seen) {
                continue;
            }
            peer.seen = seq;
            peer.dirty = true;
            fresh = true;
            changed = true;
            handle(from, kind, group, time, body);
        }
        return fresh;
    }

    private void handle(UUID from, int kind, UUID group, long time, byte[] body) {
        Map<UUID, String> friends = social.friends();
        if (kind == TEXT) {
            chats();
            Chat chat = chats.get(group.equals(DIRECT) ? from : group);
            // groups take words from their members only, direct chats from friends only
            String name = chat == null ? null : !chat.group() ? friends.get(from)
                    : chat.members.stream().filter(m -> m.id().equals(from)).map(Member::name).findFirst().orElse(null);
            String text = clean(new String(body, StandardCharsets.UTF_8), LONGEST);
            if (name == null || group.equals(DIRECT) == chat.group() || text.isEmpty()) {
                return;
            }
            add(chat, new Line(next(), from, name, Math.min(time, System.currentTimeMillis()), text));
            chat.unread++;
            newest = "New message from " + name;
            arrived.incrementAndGet();
        } else if (kind == GROUP && friends.containsKey(from)) {
            join(from, group, body);
        } else if (kind == LEAVE) {
            Chat chat = chats.get(group);
            if (chat != null) {
                chat.members.removeIf(m -> m.id().equals(from));
            }
        }
    }

    private void join(UUID from, UUID id, byte[] body) {
        Chat known = chats.get(id);
        if (known != null && !from.equals(known.owner) || id.equals(DIRECT) || social.friends().containsKey(id)) {
            return;
        }
        try {
            ByteBuffer in = ByteBuffer.wrap(body);
            Chat group = new Chat(id, take(in, 30));
            group.owner = from;
            int count = in.get();
            for (int i = 0; i < count && i < GROUP_SIZE; i++) {
                UUID member = new UUID(in.getLong(), in.getLong());
                byte[] key = new byte[32];
                in.get(key);
                group.members.add(new Member(member, take(in, 16), key));
            }
            boolean both = group.members.stream().anyMatch(m -> m.id().equals(social.self()))
                    && group.members.stream().anyMatch(m -> m.id().equals(from));
            if (both) {
                chats.put(id, group);
            }
        } catch (RuntimeException broken) {
            // not a group we can use
        }
    }

    private static byte[] describe(Chat group) {
        ByteBuffer out = ByteBuffer.allocate(700);
        put(out, group.name);
        out.put((byte) group.members.size());
        for (Member m : group.members) {
            out.putLong(m.id().getMostSignificantBits()).putLong(m.id().getLeastSignificantBits()).put(m.key());
            put(out, m.name());
        }
        return java.util.Arrays.copyOf(out.array(), out.position());
    }

    private static void put(ByteBuffer out, String text) {
        byte[] bytes = text.getBytes(StandardCharsets.UTF_8);
        out.put((byte) bytes.length).put(bytes);
    }

    private static String take(ByteBuffer in, int longest) {
        byte[] bytes = new byte[in.get() & 0xff];
        in.get(bytes);
        return clean(new String(bytes, StandardCharsets.UTF_8), longest);
    }

    /** Words from someone else: no control or colour codes, and not too long. */
    public static String clean(String text, int longest) {
        if (text == null) {
            return "";
        }
        String plain = text.replaceAll("[\\p{Cntrl}\\p{Cf}\u00a7]", " ").strip();
        return plain.codePointCount(0, plain.length()) <= longest ? plain
                : plain.substring(0, plain.offsetByCodePoints(0, longest));
    }

    private Peer peer(UUID id) {
        return peers.computeIfAbsent(id, k -> new Peer());
    }

    private void queue(UUID to, int kind, UUID group, long time, byte[] body) {
        Peer peer = peer(to);
        peer.outbox.add(new Packet(next(), kind, group, time, body));
        peer.dirty = true;
        changed = true;
    }

    private void add(Chat chat, Line line) {
        chat.lines.add(line);
        while (chat.lines.size() > KEPT) {
            chat.lines.remove(0);
        }
        changed = true;
    }

    /** A number that only goes up, even across restarts. */
    private synchronized long next() {
        last = Math.max(System.currentTimeMillis(), last + 1);
        return last;
    }

    private void nudge() {
        synchronized (wake) {
            nudged = true;
            wake.notifyAll();
        }
    }

    // keeping it between games

    private synchronized void save() throws IOException {
        if (!changed) {
            return;
        }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (DataOutputStream out = new DataOutputStream(bytes)) {
            out.writeInt(1);
            out.writeBoolean(sound);
            out.writeInt(chats.size());
            for (Chat c : chats.values()) {
                uuid(out, c.id);
                out.writeUTF(c.name);
                out.writeBoolean(c.group());
                if (c.group()) {
                    uuid(out, c.owner);
                }
                out.writeInt(c.unread);
                out.writeInt(c.members.size());
                for (Member m : c.members) {
                    uuid(out, m.id());
                    out.writeUTF(m.name());
                    out.write(m.key());
                }
                out.writeInt(c.lines.size());
                for (Line l : c.lines) {
                    out.writeLong(l.id());
                    uuid(out, l.from());
                    out.writeUTF(l.name());
                    out.writeLong(l.time());
                    out.writeUTF(l.text());
                }
            }
            out.writeInt(peers.size());
            for (Map.Entry<UUID, Peer> p : peers.entrySet()) {
                uuid(out, p.getKey());
                out.writeLong(p.getValue().seen);
                out.writeInt(p.getValue().outbox.size());
                for (Packet k : p.getValue().outbox) {
                    out.writeLong(k.seq);
                    out.writeByte(k.kind);
                    uuid(out, k.group);
                    out.writeLong(k.time);
                    out.writeShort(k.body.length);
                    out.write(k.body);
                }
            }
        }
        Path fresh = file.resolveSibling("chat.dat.new");
        Files.write(fresh, bytes.toByteArray());
        Files.move(fresh, file, StandardCopyOption.REPLACE_EXISTING);
        changed = false;
    }

    private void load() {
        try (DataInputStream in = new DataInputStream(Files.newInputStream(file))) {
            if (in.readInt() != 1) {
                return;
            }
            sound = in.readBoolean();
            for (int n = in.readInt(); n > 0; n--) {
                Chat c = new Chat(uuid(in), in.readUTF());
                if (in.readBoolean()) {
                    c.owner = uuid(in);
                }
                c.unread = in.readInt();
                for (int m = in.readInt(); m > 0; m--) {
                    UUID id = uuid(in);
                    String name = in.readUTF();
                    c.members.add(new Member(id, name, in.readNBytes(32)));
                }
                for (int m = in.readInt(); m > 0; m--) {
                    c.lines.add(new Line(in.readLong(), uuid(in), in.readUTF(), in.readLong(), in.readUTF()));
                }
                chats.put(c.id, c);
            }
            for (int n = in.readInt(); n > 0; n--) {
                Peer p = peer(uuid(in));
                p.seen = in.readLong();
                for (int m = in.readInt(); m > 0; m--) {
                    long seq = in.readLong();
                    int kind = in.readByte();
                    UUID group = uuid(in);
                    long time = in.readLong();
                    p.outbox.add(new Packet(seq, kind, group, time, in.readNBytes(in.readUnsignedShort())));
                }
                p.dirty = !p.outbox.isEmpty();
            }
        } catch (IOException none) {
            // nothing saved yet
        }
    }

    private static void uuid(DataOutputStream out, UUID id) throws IOException {
        out.writeLong(id.getMostSignificantBits());
        out.writeLong(id.getLeastSignificantBits());
    }

    private static UUID uuid(DataInputStream in) throws IOException {
        return new UUID(in.readLong(), in.readLong());
    }
}
