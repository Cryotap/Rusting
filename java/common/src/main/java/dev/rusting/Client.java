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
    public record Outgoing(String warning, String text) {}

    /** Proves to Mojang that this session really owns the account. */
    @FunctionalInterface
    public interface Joiner {
        void join(String serverId) throws Exception;
    }

    public record Actor(UUID id, double x, double y, double z, float yaw) {}

    private static final int CAPE_BIT = 16;

    private final Bridge bridge = new Bridge();
    private final Map<UUID, Integer> peers = new HashMap<>();
    private final Share share = Share.online();
    private UUID self;
    private int shopSeen;
    private int noticeTicks;
    private boolean sharing;
    private boolean cape;
    private boolean skin;
    private int mask;
    private long ticks;
    private boolean zoomOn;
    private boolean noHurt;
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
        replay(bridge.send(Bridge.HUD), canvas);
        if (noticeTicks > 0) {
            int x = h.width() / 2;
            canvas.text(x, 24, 0xfff3eee9, true, "Rusting added a small code to your skin so others see your cosmetics.");
            canvas.text(x, 35, 0xffb0aaa4, true, "Turn this off under Cosmetics in the Rusting menu.");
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
        // often enough that a purchase shows up while the menu is still open
        refreshShop(30_000);
        bridge.in.putInt(width).putInt(height).putInt(mouseX).putInt(mouseY)
                .putLong(System.currentTimeMillis()).put((byte) (inWorld ? 1 : 0));
        replay(bridge.send(Bridge.MENU), canvas);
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
        } else if (action[0] >= ACTION_BUY) {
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
        ticks++;
        int count = Math.min(actors.size(), 64);
        bridge.in.put((byte) (thirdPerson ? 1 : 0)).put((byte) count);
        for (Actor a : actors.subList(0, count)) {
            putId(a.id());
            bridge.in.putDouble(a.x()).putDouble(a.y()).putDouble(a.z()).putFloat(a.yaw());
        }
        replay(bridge.send(Bridge.TICK), canvas);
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
            share.lookup(actors.stream().map(Actor::id).filter(id -> !id.equals(self)).toList());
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

    public boolean wantsCape(UUID id, boolean self) {
        return self ? cape : (peers.getOrDefault(id, 0) & CAPE_BIT) != 0;
    }

    public boolean wantsSkin() {
        return skin;
    }

    /** RGBA, 64x32. */
    public byte[] capeTexture() {
        ByteBuffer reply = bridge.send(Bridge.CAPE);
        byte[] pixels = new byte[reply.remaining()];
        reply.get(pixels);
        return pixels;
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
        return r.remaining() < 2 ? new Incoming(false, false, "")
                : new Incoming(r.get() != 0, r.get() != 0, takeString(r));
    }

    public Outgoing chatOut(boolean command, String text, double x, double y, double z, boolean inWorld) {
        flag(command);
        putChat(text);
        bridge.in.putDouble(x).putDouble(y).putDouble(z);
        flag(inWorld);
        bridge.in.putLong(System.currentTimeMillis());
        ByteBuffer r = bridge.send(Bridge.CHAT_OUT);
        if (!r.hasRemaining()) {
            return new Outgoing("", text);
        }
        return new Outgoing(takeString(r), takeString(r));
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
        if (reply.remaining() < 7) {
            cape = skin = zoomOn = noHurt = false;
            return;
        }
        cape = reply.get() != 0;
        skin = reply.get() != 0;
        zoomOn = reply.get() != 0;
        noHurt = reply.get() != 0;
        sharing = reply.get() != 0;
        mask = reply.getShort();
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
                case 6 -> c.action(b.get());
                default -> {
                    return;
                }
            }
        }
    }
}
