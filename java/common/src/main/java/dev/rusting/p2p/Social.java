package dev.rusting.p2p;

import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.GeneralSecurityException;
import java.util.ArrayList;
import java.util.HashSet;
import java.util.HexFormat;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import java.util.Set;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.function.Function;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/**
 * Your friends and who can be joined. The menu reads {@link #rows} every frame;
 * the network work happens on a thread of its own.
 */
public final class Social {
    /** As many as the menu has room and button codes for. */
    public static final int MOST = 16;
    private static final Pattern CODE = Pattern.compile("rusting-friend:([0-9a-f]{32}):(\\w{1,16}):([0-9a-f]{64})");

    /** One friend as the menu shows them. {@code face} is 8 by 8 RGB, or null. */
    public record Row(UUID id, String name, Presence.World world, boolean allowed, boolean linked, byte[] face) {
    }

    private final Path root;
    private final UUID self;
    private final String name;
    private final Keys.Identity me;
    private final Function<UUID, byte[]> faces;
    private final Set<UUID> blocked = ConcurrentHashMap.newKeySet();
    private final Map<UUID, Presence.World> online = new ConcurrentHashMap<>();
    private final Map<UUID, byte[]> pictures = new ConcurrentHashMap<>();
    private final Set<UUID> told = new HashSet<>();
    /** The lists as last read or written; the menu asks for them every frame. */
    private final Map<String, Map<UUID, String>> lists = new ConcurrentHashMap<>();
    private final Object wake = new Object();
    private volatile Presence.World open;
    private volatile String note = "";
    private boolean changed;

    public Social(Path root, UUID self, String name, Function<UUID, byte[]> faces)
            throws IOException, GeneralSecurityException {
        this.root = root;
        this.self = self;
        this.name = name;
        this.faces = faces;
        Files.createDirectories(root);
        Path file = root.resolve("identity");
        if (Files.exists(file)) {
            me = Keys.load(Files.readAllBytes(file));
        } else {
            me = Keys.create();
            Files.write(file, me.stored());
            // the private half: keep other accounts on this computer out
            file.toFile().setReadable(false, false);
            file.toFile().setReadable(true, true);
        }
        read("blocked.txt").keySet().forEach(blocked::add);
    }

    /** Looks for friends until the game exits. */
    public void start(List<java.net.InetSocketAddress> entry) {
        Thread thread = new Thread(() -> {
            while (true) {
                try (Dht dht = new Dht(entry)) {
                    round(dht, System.currentTimeMillis() / 1000);
                } catch (IOException | GeneralSecurityException | RuntimeException e) {
                    note = "Cannot reach the friend network just now.";
                }
                synchronized (wake) {
                    try {
                        if (!changed) {
                            wake.wait(20_000);
                        }
                        changed = false;
                    } catch (InterruptedException stop) {
                        return;
                    }
                }
            }
        }, "rusting-friends");
        thread.setDaemon(true);
        thread.start();
    }

    /** Tells the friends allowed in where we are, and finds out whose worlds are open. */
    public void round(Dht dht, long now) throws IOException, GeneralSecurityException {
        Map<UUID, byte[]> keys = keys();
        for (UUID id : friends().keySet()) {
            if (!pictures.containsKey(id)) {
                byte[] face = faces.apply(id);
                if (face != null) {
                    pictures.put(id, face);
                }
            }
            byte[] key = keys.get(id);
            if (key == null) {
                continue;
            }
            Presence.World world = open;
            if (world != null && !blocked.contains(id)) {
                Presence.announce(dht, me, key, world, now);
                told.add(id);
            } else if (told.remove(id)) {
                Presence.announce(dht, me, key, null, now);
            }
            Presence.World theirs = Presence.look(dht, me, key, now);
            if (theirs == null) {
                online.remove(id);
            } else {
                online.put(id, theirs);
            }
        }
    }

    public List<Row> rows() {
        Map<UUID, byte[]> keys = keys();
        List<Row> rows = new ArrayList<>();
        friends().forEach((id, friend) -> {
            if (rows.size() < MOST) {
                rows.add(new Row(id, friend, online.get(id), !blocked.contains(id), keys.containsKey(id), pictures.get(id)));
            }
        });
        return rows;
    }

    /** What to give a friend so they can add you. */
    public String code() {
        return "rusting-friend:" + plain(self) + ":" + name + ":" + HexFormat.of().formatHex(me.publicKey());
    }

    /** Adds the friend whose code this is; returns what to tell the player. */
    public String add(String code) {
        Matcher m = CODE.matcher(code == null ? "" : code.trim());
        if (!m.matches()) {
            return "Copy your friend's Rusting code first, then press paste.";
        }
        UUID id = id(m.group(1));
        if (id.equals(self)) {
            return "That is your own code. Send it to your friend.";
        }
        Map<UUID, String> friends = friends();
        friends.put(id, m.group(2));
        Map<UUID, String> keys = read("friend-keys.txt");
        keys.put(id, m.group(3));
        try {
            write("friends.txt", friends);
            write("friend-keys.txt", keys);
        } catch (IOException e) {
            return "Could not save your friend list.";
        }
        nudge();
        return "Added " + m.group(2) + ". They need your code too.";
    }

    public void remove(UUID id) {
        Map<UUID, String> friends = friends();
        Map<UUID, String> keys = read("friend-keys.txt");
        friends.remove(id);
        keys.remove(id);
        blocked.remove(id);
        online.remove(id);
        Map<UUID, String> asked = read("asked.txt");
        asked.remove(id);
        save("asked.txt", asked);
        try {
            write("friends.txt", friends);
            write("friend-keys.txt", keys);
            saveBlocked();
        } catch (IOException e) {
            note = "Could not save your friend list.";
        }
    }

    /** Switches whether this friend may join you; everyone may until switched off. */
    public void toggleAllowed(UUID id) {
        if (!blocked.remove(id)) {
            blocked.add(id);
        }
        try {
            saveBlocked();
        } catch (IOException e) {
            note = "Could not save who may join.";
        }
        nudge();
    }

    public Set<UUID> allowed() {
        Set<UUID> allowed = new HashSet<>(friends().keySet());
        allowed.removeAll(blocked);
        return allowed;
    }

    // shared with chat and friend requests

    public UUID publicId() {
        return self;
    }

    UUID self() {
        return self;
    }

    String name() {
        return name;
    }

    Keys.Identity identity() {
        return me;
    }

    byte[] publicKey() {
        return me.publicKey();
    }

    void addFriend(UUID id, String friend, byte[] key) {
        Map<UUID, String> friends = friends();
        friends.put(id, friend);
        Map<UUID, String> keys = read("friend-keys.txt");
        keys.put(id, HexFormat.of().formatHex(key));
        Map<UUID, String> asked = read("asked.txt");
        asked.remove(id);
        Map<UUID, String> ignored = read("ignored.txt");
        ignored.remove(id);
        try {
            write("friends.txt", friends);
            write("friend-keys.txt", keys);
            write("asked.txt", asked);
            write("ignored.txt", ignored);
        } catch (IOException e) {
            note = "Could not save your friend list.";
        }
        nudge();
    }

    /** People you have asked, by name, who have not answered: "key:name". */
    Map<UUID, byte[]> asked() {
        Map<UUID, byte[]> keys = new LinkedHashMap<>();
        read("asked.txt").forEach((id, line) -> {
            if (line.length() > 65 && line.charAt(64) == ':') {
                keys.put(id, HexFormat.of().parseHex(line.substring(0, 64)));
            }
        });
        return keys;
    }

    void ask(UUID id, String friend, byte[] key) {
        Map<UUID, String> asked = read("asked.txt");
        asked.put(id, HexFormat.of().formatHex(key) + ":" + friend);
        save("asked.txt", asked);
    }

    /** They said yes; only counts if you did ask. */
    void accepted(UUID id) {
        String line = read("asked.txt").get(id);
        byte[] key = asked().get(id);
        if (key != null) {
            addFriend(id, line.substring(65), key);
        }
    }

    boolean ignored(UUID id) {
        return read("ignored.txt").containsKey(id);
    }

    void ignore(UUID id) {
        Map<UUID, String> ignored = read("ignored.txt");
        ignored.put(id, "no");
        save("ignored.txt", ignored);
    }

    private void save(String file, Map<UUID, String> lines) {
        try {
            write(file, lines);
        } catch (IOException e) {
            note = "Could not save that.";
        }
    }

    /** Whether others may add you by username, which puts your key in your skin. */
    public boolean findable() {
        return read("findable.txt").containsKey(self);
    }

    public void findable(boolean on) {
        Map<UUID, String> list = new LinkedHashMap<>();
        if (on) {
            list.put(self, "yes");
        }
        save("findable.txt", list);
    }

    /** The key to write into your skin, or null to leave it out. */
    public byte[] published() {
        return findable() ? me.publicKey().clone() : null;
    }

    /** The world to offer friends, or null to stop offering it. */
    public void open(Presence.World world) {
        open = world;
        nudge();
    }

    public boolean isOpen() {
        return open != null;
    }

    public String note() {
        return note;
    }

    public void note(String text) {
        note = text;
    }

    private void nudge() {
        synchronized (wake) {
            changed = true;
            wake.notifyAll();
        }
    }

    private void saveBlocked() throws IOException {
        Map<UUID, String> list = new LinkedHashMap<>();
        blocked.forEach(id -> list.put(id, "no"));
        write("blocked.txt", list);
    }

    Map<UUID, String> friends() {
        return read("friends.txt");
    }

    Map<UUID, byte[]> keys() {
        Map<UUID, byte[]> keys = new LinkedHashMap<>();
        read("friend-keys.txt").forEach((id, hex) -> {
            if (hex.length() == 64) {
                keys.put(id, HexFormat.of().parseHex(hex));
            }
        });
        return keys;
    }

    /** "id, tab, value" lines; friends.txt is shared with the launcher. */
    private Map<UUID, String> read(String file) {
        return new LinkedHashMap<>(lists.computeIfAbsent(file, this::load));
    }

    private Map<UUID, String> load(String file) {
        Map<UUID, String> out = new LinkedHashMap<>();
        try {
            for (String line : Files.readAllLines(root.resolve(file), StandardCharsets.UTF_8)) {
                int tab = line.indexOf('\t');
                if (tab == 32 && line.substring(0, 32).matches("[0-9a-f]{32}")) {
                    out.put(id(line.substring(0, 32)), line.substring(33));
                }
            }
        } catch (IOException | IllegalArgumentException none) {
            // not written yet, or unreadable: an empty list
        }
        return out;
    }

    private synchronized void write(String file, Map<UUID, String> lines) throws IOException {
        StringBuilder text = new StringBuilder();
        lines.forEach((id, value) -> text.append(plain(id)).append('\t').append(value).append('\n'));
        // written aside and swapped in, so a crash cannot leave half a list
        Path fresh = root.resolve(file + ".new");
        Files.writeString(fresh, text);
        Files.move(fresh, root.resolve(file), StandardCopyOption.REPLACE_EXISTING);
        lists.put(file, new LinkedHashMap<>(lines));
    }

    private static String plain(UUID id) {
        return id.toString().replace("-", "");
    }

    private static UUID id(String plain) {
        return new UUID(Long.parseUnsignedLong(plain.substring(0, 16), 16), Long.parseUnsignedLong(plain.substring(16), 16));
    }
}
