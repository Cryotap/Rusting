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

    private static final int CHECKING = 0, SIGNED_IN = 1, REFUSED = 2;

    public record Effect(String name, int seconds, int amplifier) {}

    public record Hud(int width, int height, int fps, int ping, double x, double y, double z, float yaw,
                      int dayTime, int keys, int[] armorLeft, int[] armorMax,
                      float saturation, List<Effect> effects, Vitals vitals) {}

    /** Your own player's condition and pockets. Dimension: 0 overworld, 1 nether, 2 end. */
    public record Vitals(float health, float maxHealth, int food, int air, int maxAir, int dimension, int day,
                         int toolLeft, int toolMax, int totems, int arrows, int freeSlots, int foodItems,
                         boolean fireResistance) {}

    public record Actor(UUID id, double x, double y, double z, float yaw) {}

    private static final int CAPE_BIT = 16;

    private final Bridge bridge = new Bridge();
    private final Map<UUID, Integer> peers = new HashMap<>();
    private Sync sync;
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
        replay(bridge.send(Bridge.HUD), canvas);
    }

    public void menu(int width, int height, int mouseX, int mouseY, boolean inWorld, Canvas canvas) {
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
    public void checkAccount(boolean demo, Sync.Joiner joiner) {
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
     * @param joiner proves account ownership to Mojang, only used when a sync server is configured
     */
    public void tick(boolean thirdPerson, List<Actor> actors, String name, Sync.Joiner joiner, Canvas canvas) {
        if (accountSent != SIGNED_IN) {
            return;
        }
        if (sync != null) {
            syncPeers(actors, name, joiner);
        }
        ticks++;
        int count = Math.min(actors.size(), 64);
        bridge.in.put((byte) (thirdPerson ? 1 : 0)).put((byte) count);
        for (Actor a : actors.subList(0, count)) {
            putId(a.id());
            bridge.in.putDouble(a.x()).putDouble(a.y()).putDouble(a.z()).putFloat(a.yaw());
        }
        replay(bridge.send(Bridge.TICK), canvas);
    }

    private void syncPeers(List<Actor> actors, String name, Sync.Joiner joiner) {
        if (ticks % 200 == 0) {
            sync.publish(name, mask, joiner);
        }
        if (ticks % 600 == 100) {
            sync.lookup(actors.stream().map(Actor::id).toList());
        }
        Map<UUID, Integer> fresh = sync.poll();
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

    public void flush() {
        bridge.send(Bridge.FLUSH);
    }

    private void refreshInfo() {
        ByteBuffer reply = bridge.send(Bridge.INFO);
        if (reply.remaining() < 6) {
            cape = skin = zoomOn = noHurt = false;
            return;
        }
        cape = reply.get() != 0;
        skin = reply.get() != 0;
        zoomOn = reply.get() != 0;
        noHurt = reply.get() != 0;
        mask = reply.getShort();
        if (sync == null) {
            sync = Sync.connect(StandardCharsets.UTF_8.decode(reply).toString());
        }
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
