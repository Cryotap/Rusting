package dev.rusting;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;
import java.security.SecureRandom;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.function.Supplier;
import java.util.concurrent.atomic.AtomicInteger;

/**
 * Version independent half of the mod. Call it from the render/client thread only.
 */
public final class Client {
    public static final int ACTION_SINGLEPLAYER = 1;
    public static final int ACTION_MULTIPLAYER = 2;
    public static final int ACTION_OPTIONS = 3;
    public static final int ACTION_QUIT = 4;
    public static final int ACTION_CLOSE = 5;
    public static final int ACTION_RETRY_SIGN_IN = 6;
    public static final int ACTION_TOGGLE_SHADERS = 7;

    private static final int ACTION_BUY = 16;
    // same order as cosmetics::PAID in the Rust core
    private static final String[] PAID = {"tophat", "mask", "scarf", "moth", "frost"};

    private static final int CHECKING = 0, SIGNED_IN = 1, REFUSED = 2;

    public record Effect(String name, int seconds, int amplifier) {}

    public record Hud(int width, int height, int fps, int ping, double x, double y, double z, float yaw,
                      int dayTime, int keys, int[] armorLeft, int[] armorMax,
                      float saturation, List<Effect> effects, Vitals vitals) {}

    /** Your own player's condition and pockets. Dimension: 0 overworld, 1 nether, 2 end. */
    public record Vitals(float health, float maxHealth, int food, int air, int maxAir, int dimension, int day,
                         int toolLeft, int toolMax, int totems, int arrows, int freeSlots, int foodItems,
                         boolean fireResistance, Kit kit) {}

    /** Extra facts for the Info mods. Elytra is seconds of glide left, -1 without one. */
    public record Kit(int level, float progress, int held, int torches, int pearls, int rockets, int gapples,
                      int elytra, boolean raining, boolean thundering, boolean sleeping, boolean offhandTotem,
                      int usedMb, int maxMb, String biome) {}

    /** What the game is doing, for the Tweaks mods. */
    public record State(boolean focused, boolean menu, boolean inWorld, float x, float y, float z, float yaw,
                        float pitch, int fps, float health, boolean gliding, boolean riding) {}

    /** Temporary overrides; a false or zero means "use the player's own setting". */
    public record Want(int fpsCap, boolean shorterView, boolean fewerParticles, boolean noClouds, boolean muteAll,
                       boolean muteWeather, boolean muteMusic, boolean thirdPerson) {
        public static final Want NOTHING = new Want(0, false, false, false, false, false, false, false);
    }

    public record Incoming(boolean hide, boolean ping, String warning) {}

    /** {@code warning} is empty when the message may be sent. */
    public record Outgoing(String warning, String text, String reply) {}

    /**
     * Quads fixed to parts of a player, {@link #STRIDE} floats each: part, glow,
     * colour, normal, then four corners in model pixels.
     */
    public static final int STRIDE = 18;

    /** Proves to Mojang that this session really owns the account. */
    @FunctionalInterface
    public interface Joiner {
        void join(String serverId) throws Exception;
    }

    public record Actor(UUID id, double x, double y, double z, float yaw) {}

    private final Bridge bridge = new Bridge();
    private final Map<UUID, Integer> peers = new HashMap<>();
    private final Share share = Share.online();
    private UUID self;
    private int shopSeen;
    private final Map<UUID, Mesh> layers = new HashMap<>();
    private boolean layered;
    private int guards;
    private String flash = "";
    private int flashTicks;

    private record Mesh(Share.Skin skin, float[] quads) {}
    private int noticeTicks;
    private boolean sharing;
    private boolean skin;
    private int mask;
    private long ticks;
    private boolean zoomOn;
    private boolean noHurt;
    private boolean borderless;
    private float zoom = 1;
    private long zoomAt;
    private final AtomicInteger account = new AtomicInteger(CHECKING);
    private boolean accountAsked;
    private int accountSent = CHECKING;

    private Client() {}

    public static Client start(Path gameDir) throws IOException {
        Bridge.load(gameDir);
        Client client = new Client();
        client.bridge.putString(gameDir.toAbsolutePath().toString());
        client.bridge.send(Bridge.INIT);
        client.refreshInfo();
        return client;
    }

    private final ByteBuffer hudReply = ByteBuffer.allocate(1024 * 1024).order(java.nio.ByteOrder.LITTLE_ENDIAN);
    private static final int MOST_MOBS = 32;
    private final ByteBuffer mobs = ByteBuffer.allocate(MOST_MOBS * 37).order(java.nio.ByteOrder.LITTLE_ENDIAN);
    private final double[] eye = new double[3];
    private float eyeYaw, eyePitch, eyeFov;
    private int mobCount;
    private boolean damage, fastPlace, bridgeAssist, longReach, tireless, xray, aimAssist, schemView, schemBuild, peek;
    private static final int MOST_GHOSTS = 256;
    private final ByteBuffer ghosts = ByteBuffer.allocate(MOST_GHOSTS * 15).order(java.nio.ByteOrder.LITTLE_ENDIAN);
    private int ghostCount;
    private final Twitch twitch = new Twitch();
    private String channel = "";
    private boolean controller;
    private final int[] padPicks = new int[4];
    private static final int MOST_ORES = 48;
    private final ByteBuffer ores = ByteBuffer.allocate(MOST_ORES * 28).order(java.nio.ByteOrder.LITTLE_ENDIAN);
    private int oreCount;
    private boolean autoSprint, ownCrosshair, goodGame, search, minimap;

    /** Whether containers get a search box. */
    public boolean search() {
        return search;
    }

    public boolean minimap() {
        return minimap;
    }

    /** The ground around the player: a colour and a height per block, north west first. */
    public void map(int[] colours, short[] heights) {
        for (int i = 0; i < colours.length; i++) {
            bridge.in.putInt(colours[i]).putShort(heights[i]);
        }
        bridge.send(Bridge.MAP);
    }

    public boolean fastPlace() {
        return fastPlace;
    }

    public boolean longReach() {
        return longReach;
    }

    public boolean xray() {
        return xray;
    }

    public boolean aimAssist() {
        return aimAssist;
    }

    public void clearOres() {
        oreCount = 0;
        ores.clear();
    }

    /** An ore to mark, at the middle of its block. The first ones given are kept. */
    public void ore(double x, double y, double z, int colour) {
        if (oreCount < MOST_ORES) {
            oreCount++;
            ores.putDouble(x).putDouble(y).putDouble(z).putInt(colour);
        }
    }

    public boolean schemView() {
        return schemView;
    }

    public boolean peek() {
        return peek;
    }

    public boolean schemBuild() {
        return schemBuild;
    }

    /** A block of the schematic, where it goes and which of the palette it is. */
    public record Cell(int x, int y, int z, int kind) {
    }

    public record Plan(String[] palette, Cell[] near) {
    }

    /** The placed schematic around a position, closest blocks first. */
    public Plan schematic(int x, int y, int z, int skip) {
        bridge.in.putInt(x).putInt(y).putInt(z).putInt(skip);
        ByteBuffer reply = bridge.send(Bridge.SCHEMATIC);
        if (reply.remaining() < 4) {
            return new Plan(new String[0], new Cell[0]);
        }
        String[] palette = new String[reply.getShort() & 0xffff];
        for (int i = 0; i < palette.length; i++) {
            byte[] name = new byte[reply.getShort() & 0xffff];
            reply.get(name);
            palette[i] = new String(name, java.nio.charset.StandardCharsets.UTF_8);
        }
        Cell[] near = new Cell[reply.getShort() & 0xffff];
        for (int i = 0; i < near.length; i++) {
            near[i] = new Cell(reply.getInt(), reply.getInt(), reply.getInt(), reply.getShort() & 0xffff);
        }
        return new Plan(palette, near);
    }

    public void clearGhosts() {
        ghostCount = 0;
        ghosts.clear();
    }

    /** A block still to be built, or with the wrong thing in its place. */
    public void ghost(Cell cell, boolean wrong) {
        if (ghostCount < MOST_GHOSTS) {
            ghostCount++;
            ghosts.putInt(cell.x()).putInt(cell.y()).putInt(cell.z()).putShort((short) cell.kind());
            ghosts.put((byte) (wrong ? 1 : 0));
        }
    }

    /** A world or server has just been joined. */
    public void joined() {
        bridge.send(Bridge.JOINED);
        schemBuild = false;
        clearGhosts();
    }

    public boolean controller() {
        return controller;
    }

    /** How fast a stick turns the view at full push, in degrees a second. */
    public float padSpeed() {
        return new float[] {180, 270, 360, 110}[padPicks[0] & 3];
    }

    public float padDeadZone() {
        float[] zones = {0.15f, 0.2f, 0.25f, 0.3f, 0.05f, 0.1f};
        return zones[Math.min(padPicks[1], zones.length - 1)];
    }

    public boolean padInvert() {
        return padPicks[2] != 0;
    }

    /** 0 off, 1 while using an item, 2 always. */
    public int padGyro() {
        return padPicks[3];
    }

    public boolean tireless() {
        return tireless;
    }

    public boolean bridgeAssist() {
        return bridgeAssist;
    }

    /** Whether health is wanted over the heads of living things. */
    public boolean damage() {
        return damage;
    }

    /** Where this frame is seen from; also forgets the last frame's living things. */
    public void view(double x, double y, double z, float yaw, float pitch, float fov) {
        eye[0] = x;
        eye[1] = y;
        eye[2] = z;
        eyeYaw = yaw;
        eyePitch = pitch;
        eyeFov = fov;
        mobCount = 0;
        mobs.clear();
    }

    /** A living thing in sight, placed just above its head. */
    public void mob(int id, double x, double y, double z, float health, float most, boolean near) {
        if (mobCount < MOST_MOBS) {
            mobCount++;
            mobs.putInt(id).putDouble(x).putDouble(y).putDouble(z).putFloat(health).putFloat(most);
            mobs.put((byte) (near ? 1 : 0));
        }
    }

    public boolean autoSprint() {
        return autoSprint;
    }

    /** Whether the game's crosshair makes way for ours. */
    public boolean ownCrosshair() {
        return ownCrosshair;
    }

    /** True once when a round has just ended and "gg" is wanted. */
    public boolean takeGoodGame() {
        boolean wanted = goodGame;
        goodGame = false;
        return wanted;
    }

    public void hud(Hud h, Canvas canvas) {
        ByteBuffer in = bridge.in;
        in.putInt(h.width()).putInt(h.height()).putLong(System.currentTimeMillis()).putInt(h.fps()).putInt(h.ping());
        in.putDouble(h.x()).putDouble(h.y()).putDouble(h.z()).putFloat(h.yaw()).putInt(h.dayTime()).putShort((short) h.keys());
        for (int i = 0; i < 4; i++) {
            in.putInt(h.armorLeft()[i]).putInt(h.armorMax()[i]);
        }
        int count = Math.min(h.effects().size(), 12);
        in.putFloat(h.saturation()).put((byte) count);
        for (Effect e : h.effects().subList(0, count)) {
            bridge.putString(e.name());
            in.putInt(e.seconds()).put((byte) e.amplifier());
        }
        Vitals v = h.vitals();
        in.putInt(java.time.LocalTime.now().toSecondOfDay());
        in.putFloat(v.health()).putFloat(v.maxHealth()).putInt(v.food()).putInt(v.air()).putInt(v.maxAir());
        in.put((byte) v.dimension()).putInt(v.day()).putInt(v.toolLeft()).putInt(v.toolMax());
        in.putInt(v.totems()).putInt(v.arrows()).putInt(v.freeSlots()).putInt(v.foodItems());
        in.put((byte) (v.fireResistance() ? 1 : 0));
        Kit k = v.kit();
        in.putInt(k.level()).putFloat(k.progress()).putInt(k.held()).putInt(k.torches()).putInt(k.pearls());
        in.putInt(k.rockets()).putInt(k.gapples()).putInt(k.elytra());
        flag(k.raining());
        flag(k.thundering());
        flag(k.sleeping());
        flag(k.offhandTotem());
        in.putInt(k.usedMb()).putInt(k.maxMb());
        bridge.putString(k.biome());
        in.putDouble(eye[0]).putDouble(eye[1]).putDouble(eye[2]).putFloat(eyeYaw).putFloat(eyePitch).putFloat(eyeFov);
        in.put((byte) mobCount).put(mobs.array(), 0, mobs.position());
        in.put((byte) oreCount).put(ores.array(), 0, ores.position());
        in.putShort((short) ghostCount).put(ghosts.array(), 0, ghosts.position());
        // drawing the live model draws cosmetics, which calls back into Rust and
        // reuses the reply buffer, so the list of things to draw is copied first
        ByteBuffer reply = bridge.send(Bridge.HUD);
        hudReply.clear();
        hudReply.put(reply).flip();
        replay(hudReply, canvas);
        if (!channel.isEmpty()) {
            streamChat(h, canvas);
        }
        if (flashTicks > 0) {
            canvas.text(h.width() / 2, h.height() / 2 + 14, 0xffd9a441, true, flash);
        }
        if (noticeTicks > 0) {
            int x = h.width() / 2;
            canvas.text(x, 24, 0xfff3eee9, true, "Rusting added a small code to your skin so others see your cosmetics.");
            canvas.text(x, 35, 0xffb0aaa4, true, "Turn this off under Cosmetics in the Rusting menu.");
        }
    }

    /** Twitch chat, low on the right; it is only drawn, so clicks pass straight through. */
    private void streamChat(Hud h, Canvas canvas) {
        java.util.List<String> rows = new java.util.ArrayList<>();
        for (String line : twitch.lines()) {
            for (int at = 0; at < line.length(); at += 30) {
                rows.add(line.substring(at, Math.min(line.length(), at + 30)));
            }
        }
        rows = rows.subList(Math.max(0, rows.size() - 10), rows.size());
        int left = h.width() - 188;
        int top = h.height() - 52 - 10 * (rows.size() + 1);
        canvas.rect(left - 4, top - 3, 188, 10 * (rows.size() + 1) + 5, 0x80161210);
        canvas.text(left, top, 0xffa970ff, false, "Twitch: " + channel);
        for (int i = 0; i < rows.size(); i++) {
            canvas.text(left, top + 10 * (i + 1), 0xfff3eee9, false, rows.get(i));
        }
    }

    private void flag(boolean on) {
        bridge.in.put((byte) (on ? 1 : 0));
    }

    /** Who the shop should look up. */
    public void identify(UUID player) {
        self = player;
    }

    private void refreshShop(long maxAge) {
        share.refresh(maxAge);
        if (self == null || share.version() == shopSeen) {
            return;
        }
        shopSeen = share.version();
        List<Share.Item> items = share.items();
        bridge.in.putShort((short) share.ownedBy(self)).put((byte) items.size());
        for (Share.Item item : items) {
            bridge.putString(item.slug());
            bridge.in.putInt(item.pence());
        }
        bridge.send(Bridge.SHOP);
        refreshInfo();
    }

    private String checkout(int index) {
        if (self == null || index < 0 || index >= PAID.length) {
            return null;
        }
        return share.items().stream()
                .filter(i -> i.slug().equals(PAID[index]))
                .map(i -> i.url() + "?client_reference_id=" + self.toString().replace("-", ""))
                .findFirst().orElse(null);
    }

    public void menu(int width, int height, int mouseX, int mouseY, boolean inWorld, Canvas canvas) {
        sendFriends();
        sendChat();
        // often enough that a purchase shows up while the menu is still open
        refreshShop(30_000);
        bridge.in.putInt(width).putInt(height).putInt(mouseX).putInt(mouseY)
                .putLong(System.currentTimeMillis()).put((byte) (inWorld ? 1 : 0));
        replay(bridge.send(Bridge.MENU), canvas);
    }

    private dev.rusting.p2p.Social social;

    /** Starts looking for friends, once the player is known. */
    public dev.rusting.p2p.Social friends(Path gameDir, UUID player, String name) {
        if (social == null) {
            try {
                Path root = gameDir.toAbsolutePath().getParent();
                social = new dev.rusting.p2p.Social(root, player, name, share::face);
                social.start(dev.rusting.p2p.Dht.PUBLIC);
                var messenger = new dev.rusting.p2p.Messenger(social, root);
                var requests = new dev.rusting.p2p.Requests(social, messenger, new dev.rusting.p2p.Requests.Directory() {
                    @Override
                    public dev.rusting.p2p.Requests.Profile byName(String wanted) {
                        return share.byName(wanted);
                    }

                    @Override
                    public dev.rusting.p2p.Requests.Profile byId(UUID id) {
                        return share.byId(id);
                    }
                }, new dev.rusting.p2p.Certificates(() -> playerKeys.get(), share::certificateKeys));
                messenger.start(dev.rusting.p2p.Dht.PUBLIC);
                requests.start(dev.rusting.p2p.Dht.PUBLIC);
                dev.rusting.p2p.Beacon.start(dev.rusting.p2p.Dht.PUBLIC);
                chat = new ChatView(social, messenger, requests);
            } catch (IOException | java.security.GeneralSecurityException e) {
                return null;
            }
        }
        return social;
    }

    private ChatView chat;
    private volatile Supplier<dev.rusting.p2p.Certificates.Own> playerKeys = () -> null;

    /** The key pair Mojang certified for this account, as the game holds it. */
    public void playerKeys(Supplier<dev.rusting.p2p.Certificates.Own> keys) {
        playerKeys = keys;
    }
    private boolean chatAllowed = true;

    /** The messages page and everything behind it; null until the player is known. */
    public ChatView chat() {
        return chat;
    }

    /** Whether the account is allowed to chat at all, as Minecraft sees it. */
    public void chatAllowed(boolean allowed) {
        chatAllowed = allowed;
    }

    private void sendChat() {
        if (chat != null) {
            chat.write(bridge, chatAllowed);
            ByteBuffer reply = bridge.send(Bridge.MESSAGES);
            if (reply.hasRemaining() && reply.get() != 0) {
                chat.shown();
            }
        }
    }

    public void openChat() {
        sendShaders();
        bridge.in.put((byte) 3);
        bridge.send(Bridge.OPEN);
    }

    private void sendFriends() {
        if (social == null) {
            return;
        }
        var rows = social.rows();
        flag(social.isOpen());
        putChat(social.note());
        bridge.in.put((byte) rows.size());
        for (var row : rows) {
            var world = row.world();
            bridge.putString(row.name());
            bridge.in.put((byte) ((world != null ? 1 : 0) | (row.allowed() ? 2 : 0) | (row.linked() ? 4 : 0)
                    | (row.face() != null ? 8 : 0)));
            bridge.putString(world == null ? "" : world.name());
            bridge.putString(world == null ? "" : world.version());
            if (row.face() != null) {
                bridge.in.put(row.face());
            }
        }
        bridge.send(Bridge.FRIENDS);
    }

    public void click(int x, int y, boolean inWorld, Canvas canvas) {
        bridge.in.putInt(x).putInt(y).put((byte) (inWorld ? 1 : 0));
        // actions may call back into the core, so finish with the reply buffer first
        int[] action = {0};
        replay(bridge.send(Bridge.CLICK), new Canvas() {
            @Override
            public void action(int code) {
                action[0] = code;
            }
        });
        refreshInfo();
        if (action[0] == ACTION_RETRY_SIGN_IN) {
            accountAsked = false;
        } else if (action[0] == ACTION_TOGGLE_SHADERS) {
            Shaders.toggle();
            sendShaders();
        } else if (action[0] >= ACTION_BUY && action[0] < 32) {
            String url = checkout(action[0] - ACTION_BUY);
            if (url != null) {
                canvas.link(url);
            }
        } else if (action[0] != 0) {
            canvas.action(action[0]);
        }
    }

    public void openSettings(boolean settings) {
        sendShaders();
        bridge.in.put((byte) (settings ? 1 : 0));
        bridge.send(Bridge.OPEN);
    }

    public void openFriends() {
        sendShaders();
        bridge.in.put((byte) 2);
        bridge.send(Bridge.OPEN);
    }

    private void sendShaders() {
        bridge.in.put((byte) Shaders.state());
        bridge.send(Bridge.SHADERS);
    }

    /**
     * Call every client tick. Asks Mojang once whether the session is genuine; the
     * core keeps everything locked until it says yes.
     */
    public void checkAccount(boolean demo, Joiner joiner) {
        if (!accountAsked) {
            accountAsked = true;
            account.set(demo ? REFUSED : CHECKING);
            if (!demo) {
                Thread check = new Thread(() -> {
                    byte[] random = new byte[20];
                    new SecureRandom().nextBytes(random);
                    try {
                        joiner.join(java.util.HexFormat.of().formatHex(random));
                        account.set(SIGNED_IN);
                    } catch (Exception e) {
                        account.set(REFUSED);
                    }
                }, "rusting-account");
                check.setDaemon(true);
                check.start();
            }
        }
        int now = account.get();
        if (now != accountSent) {
            accountSent = now;
            bridge.in.put((byte) now);
            bridge.send(Bridge.AUTH);
            refreshInfo();
        }
    }

    public boolean refused() {
        return accountSent == REFUSED;
    }

    /** How much to divide the field of view by, eased so it does not snap. */
    public float zoomDivisor(boolean held) {
        long now = System.nanoTime();
        float step = Math.min((now - zoomAt) / 1e9f, 0.1f);
        zoomAt = now;
        float target = held && zoomOn ? 4 : 1;
        zoom += (target - zoom) * Math.min(1, step * 14);
        return zoom;
    }

    public boolean borderless() {
        return borderless;
    }

    public boolean noHurtShake() {
        return noHurt;
    }

    /**
     * @param actors the local player first, then visible players nearby
     * @param token the game's session token; it is only ever sent to Minecraft services
     */
    public void tick(boolean thirdPerson, List<Actor> actors, Supplier<String> token, Canvas canvas) {
        if (accountSent != SIGNED_IN) {
            return;
        }
        syncPeers(actors, token);
        noticeTicks = Math.max(0, noticeTicks - 1);
        flashTicks = Math.max(0, flashTicks - 1);
        ticks++;
        int count = Math.min(actors.size(), 64);
        bridge.in.put((byte) (thirdPerson ? 1 : 0)).put((byte) count);
        for (Actor a : actors.subList(0, count)) {
            putId(a.id());
            bridge.in.putDouble(a.x()).putDouble(a.y()).putDouble(a.z()).putFloat(a.yaw());
        }
        replay(bridge.send(Bridge.TICK), canvas);
        if (ticks % 10 == 0) {
            ByteBuffer r = bridge.send(Bridge.TRANSLATED);
            while (r.remaining() >= 2) {
                String line = takeString(r);
                String[] wanted = line.split("\u0001", 3);
                if (line.startsWith("\u0001") && wanted.length == 3) {
                    packs.fetch(Path.of(wanted[2]), wanted[1], translated::add);
                } else {
                    translated.add(line);
                }
            }
        }
    }

    private final java.util.List<String> translated = new java.util.concurrent.CopyOnWriteArrayList<>();
    private final Packs packs = new Packs();

    /** Chat lines in English, and answers about language packs, not yet shown. */
    public java.util.List<String> takeTranslations() {
        java.util.List<String> lines = java.util.List.copyOf(translated);
        // not clear(): a download may add a line in between
        translated.subList(0, lines.size()).clear();
        return lines;
    }

    private void syncPeers(List<Actor> actors, Supplier<String> token) {
        refreshShop(120_000);
        if (ticks % 20 == 0 && self != null) {
            // wait for the buyer list, or bought items would drop off the skin for a moment
            if (share.loaded()) {
                share.publish(token.get(), sharing ? mask : 0);
            }
            if (share.takeNotice()) {
                noticeTicks = 300;
            }
        }
        if (ticks % 100 == 40) {
            // our own skin is only needed to raise its layers
            share.lookup(actors.stream().map(Actor::id).filter(id -> layered || !id.equals(self)).toList());
        }
        Map<UUID, Integer> fresh = share.poll();
        if (fresh == null) {
            return;
        }
        peers.clear();
        fresh.entrySet().stream().limit(64).forEach(e -> peers.put(e.getKey(), e.getValue()));
        bridge.in.put((byte) peers.size());
        peers.forEach((id, worn) -> {
            putId(id);
            bridge.in.putShort(worn.shortValue());
        });
        bridge.send(Bridge.PEERS);
    }

    private void putId(UUID id) {
        // network byte order, so the bytes match the textual UUID
        bridge.in.putLong(Long.reverseBytes(id.getMostSignificantBits()));
        bridge.in.putLong(Long.reverseBytes(id.getLeastSignificantBits()));
    }


    public boolean wantsSkin() {
        return skin;
    }


    public Want behave(State s) {
        bridge.in.putLong(System.currentTimeMillis());
        flag(s.focused());
        flag(s.menu());
        flag(s.inWorld());
        bridge.in.putFloat(s.x()).putFloat(s.y()).putFloat(s.z()).putFloat(s.yaw()).putFloat(s.pitch());
        bridge.in.putInt(s.fps()).putFloat(s.health());
        flag(s.gliding());
        flag(s.riding());
        ByteBuffer r = bridge.send(Bridge.BEHAVE);
        if (r.remaining() < 11) {
            return Want.NOTHING;
        }
        return new Want(r.getInt(), r.get() != 0, r.get() != 0, r.get() != 0, r.get() != 0, r.get() != 0,
                r.get() != 0, r.get() != 0);
    }

    /** @param key translation key of a system message, empty for player chat */
    public Incoming chatIn(String key, String line, String myName, String clicks) {
        putChat(key);
        putChat(line);
        putChat(myName);
        putChat(clicks);
        ByteBuffer r = bridge.send(Bridge.CHAT_IN);
        if (r.remaining() < 2) {
            return new Incoming(false, false, "");
        }
        Incoming in = new Incoming(r.get() != 0, r.get() != 0, takeString(r));
        goodGame |= r.hasRemaining() && r.get() != 0;
        return in;
    }

    public Outgoing chatOut(boolean command, String text, double x, double y, double z, boolean inWorld) {
        flag(command);
        putChat(text);
        bridge.in.putDouble(x).putDouble(y).putDouble(z);
        flag(inWorld);
        bridge.in.putLong(System.currentTimeMillis());
        ByteBuffer r = bridge.send(Bridge.CHAT_OUT);
        if (!r.hasRemaining()) {
            return new Outgoing("", text, "");
        }
        return new Outgoing(takeString(r), takeString(r), takeString(r));
    }

    // chat comes from the server, so keep it well inside the buffer
    private void putChat(String s) {
        bridge.putString(s.length() > 1000 ? s.substring(0, 1000) : s);
    }

    private static String takeString(ByteBuffer b) {
        byte[] bytes = new byte[b.getShort()];
        b.get(bytes);
        return new String(bytes, StandardCharsets.UTF_8);
    }

    public void flush() {
        bridge.send(Bridge.FLUSH);
    }

    private void refreshInfo() {
        ByteBuffer reply = bridge.send(Bridge.INFO);
        if (reply.remaining() < 9) {
            layered = skin = zoomOn = noHurt = borderless = autoSprint = ownCrosshair = search = minimap = damage = fastPlace = bridgeAssist = longReach = tireless = xray = aimAssist = schemView = schemBuild = peek = false;
            guards = 0;
            Mask.active = false;
            controller = false;
            channel = "";
            twitch.follow("");
            return;
        }
        layered = reply.get() != 0;
        skin = reply.get() != 0;
        zoomOn = reply.get() != 0;
        noHurt = reply.get() != 0;
        sharing = reply.get() != 0;
        guards = reply.get();
        borderless = reply.get() != 0;
        autoSprint = reply.get() != 0;
        ownCrosshair = reply.get() != 0;
        search = reply.get() != 0;
        minimap = reply.get() != 0;
        damage = reply.get() != 0;
        fastPlace = reply.get() != 0;
        bridgeAssist = reply.get() != 0;
        longReach = reply.get() != 0;
        tireless = reply.get() != 0;
        xray = reply.get() != 0;
        aimAssist = reply.get() != 0;
        schemView = reply.get() != 0;
        schemBuild = reply.get() != 0;
        peek = reply.get() != 0;
        mask = reply.getShort();
        String channel = "";
        boolean hide = false;
        if (reply.remaining() >= 2) {
            hide = reply.get() != 0;
            byte[] name = new byte[reply.get() & 0xff];
            reply.get(name);
            channel = new String(name, java.nio.charset.StandardCharsets.US_ASCII);
        }
        Mask.active = hide;
        controller = false;
        if (reply.remaining() >= 5) {
            controller = reply.get() != 0;
            for (int i = 0; i < padPicks.length; i++) {
                padPicks[i] = reply.get() & 0xff;
            }
        }
        this.channel = channel;
        twitch.follow(channel);
    }

    /** Everything to draw on one player this frame. */
    public float[] outfit(UUID id) {
        if (accountSent != SIGNED_IN) {
            return null;
        }
        int worn = id.equals(self) ? mask : peers.getOrDefault(id, 0);
        float[] raised = layered ? layersFor(id) : null;
        if (worn == 0) {
            return raised;
        }
        // the animations repeat every 160 ticks of 50 ms
        bridge.in.putShort((short) worn).putFloat((float) (System.nanoTime() / 1_000_000 % 8000) / 50f);
        float[] models = quads(bridge.send(Bridge.MODEL));
        if (raised == null) {
            return models;
        }
        float[] all = java.util.Arrays.copyOf(models, models.length + raised.length);
        System.arraycopy(raised, 0, all, models.length, raised.length);
        return all;
    }

    private float[] layersFor(UUID id) {
        Share.Skin skin = share.skinOf(id);
        if (skin == null) {
            return null;
        }
        Mesh known = layers.get(id);
        if (known == null || known.skin() != skin) {
            if (layers.size() > 64) {
                layers.clear();
            }
            bridge.in.put((byte) (skin.slim() ? 1 : 0)).put(skin.rgba());
            known = new Mesh(skin, quads(bridge.send(Bridge.SKIN)));
            layers.put(id, known);
        }
        return known.quads();
    }

    private static float[] quads(ByteBuffer reply) {
        float[] out = new float[reply.remaining() / 32 * STRIDE];
        for (int at = 0; at + STRIDE <= out.length; at += STRIDE) {
            out[at] = reply.get();
            out[at + 1] = reply.get();
            out[at + 2] = (reply.get() & 255) << 16 | (reply.get() & 255) << 8 | reply.get() & 255;
            for (int k = 3; k < 6; k++) {
                out[at + k] = reply.get() / 127f;
            }
            for (int k = 6; k < STRIDE; k++) {
                out[at + k] = reply.getShort() / 256f;
            }
        }
        return out;
    }

    /** Which careless clicks to stop: tool, pet, villager, crop, chest. */
    public boolean guarding(int which) {
        return (guards & 1 << which) != 0;
    }

    private boolean shared;

    /** Whether other people share the world. Anything that could get you banned stops while they do. */
    public void shared(boolean now) {
        if (now != shared) {
            shared = now;
            flag(now);
            bridge.send(Bridge.SHARED);
            refreshInfo();
        }
    }

    public void scroll(int notches) {
        bridge.in.put((byte) 0).putInt(notches);
        bridge.send(Bridge.SCROLL);
    }

    public void drag(int x, int y) {
        bridge.in.put((byte) 1).putInt(x).putInt(y);
        bridge.send(Bridge.SCROLL);
    }

    /** A short note under the crosshair. */
    public void flash(String text) {
        flash(text, 60);
    }

    public void flash(String text, int ticks) {
        flash = text;
        flashTicks = ticks;
    }

    private static void replay(ByteBuffer b, Canvas c) {
        while (b.hasRemaining()) {
            switch (b.get()) {
                case 1 -> c.rect(b.getShort(), b.getShort(), b.getShort(), b.getShort(), b.getInt());
                case 2 -> {
                    int x = b.getShort(), y = b.getShort(), color = b.getInt();
                    boolean centered = b.get() != 0;
                    byte[] text = new byte[b.getShort()];
                    b.get(text);
                    c.text(x, y, color, centered, new String(text, StandardCharsets.UTF_8));
                }
                case 3 -> c.gradient(b.getShort(), b.getShort(), b.getShort(), b.getShort(), b.getInt(), b.getInt());
                case 4 -> c.item(b.get(), b.getShort(), b.getShort());
                case 5 -> c.particle(b.getDouble(), b.getDouble(), b.getDouble(), b.getInt(), b.getFloat());
                case 6 -> c.action(b.get() & 255);
                case 9 -> c.zoom(b.getShort());
                case 7 -> c.field(b.get(), b.getShort(), b.getShort(), b.getShort());
                case 8 -> c.model(b.getShort(), b.getShort(), b.getShort(), b.getShort());
                default -> {
                    return;
                }
            }
        }
    }
}
