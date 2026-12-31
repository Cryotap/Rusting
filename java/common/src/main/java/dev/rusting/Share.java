package dev.rusting;

import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.time.Duration;
import java.util.ArrayList;
import java.util.Base64;
import java.util.HashMap;
import java.util.HexFormat;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.Executor;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;
import java.util.regex.Matcher;
import java.util.regex.Pattern;
import javax.imageio.ImageIO;

/**
 * Shows cosmetics to other players without a server of our own. What you wear is
 * written into three pixels of your skin that the game never draws, and Mojang
 * hands that skin to everyone. Who has bought what is a published list.
 *
 * Everything runs off the game thread. Failures are silent: the worst case is
 * that somebody does not see a hat.
 */
public final class Share {
    /** One HTTPS request. */
    @FunctionalInterface
    public interface Web {
        byte[] call(String method, String url, Map<String, String> headers, byte[] body) throws Exception;
    }

    public record Item(String slug, int pence, String url) {}

    /** A skin's pixels as RGBA bytes. */
    public record Skin(byte[] rgba, boolean slim) {}

    private record Store(List<Item> items, Map<String, Integer> owners) {}

    private record Seen(long at, int code) {}

    private static final String SITE = "https://cryotap.github.io/rusting/";
    private static final String PROFILE = "https://api.minecraftservices.com/minecraft/profile";
    private static final String SESSION = "https://sessionserver.mojang.com/session/minecraft/profile/";
    private static final int FREE = 0x3ff;
    private static final int MAGIC = 0xff525354;

    private final Web web;
    private final Executor worker;
    private final AtomicReference<Store> store = new AtomicReference<>();
    private final AtomicReference<Map<UUID, Integer>> found = new AtomicReference<>();
    private final AtomicBoolean fetching = new AtomicBoolean();
    private final AtomicBoolean looking = new AtomicBoolean();
    private final AtomicBoolean uploading = new AtomicBoolean();
    private final AtomicBoolean notice = new AtomicBoolean();
    /** only the worker touches this */
    private final Map<UUID, Seen> seen = new HashMap<>();
    private final Map<UUID, Skin> skins = new java.util.concurrent.ConcurrentHashMap<>();
    private volatile int version;
    private volatile int published = -1;
    /** the friend key to carry in the skin, if the player wants to be findable */
    private volatile byte[] key;
    private volatile byte[] publishedKey;
    private volatile boolean defaultSkin;
    private long fetchedAt;
    private long triedAt;
    private int wanted = -1;

    public Share(Web web, Executor worker) {
        this.web = web;
        this.worker = worker;
    }

    static Share online() {
        HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(5)).build();
        return new Share((method, url, headers, body) -> {
            HttpRequest.Builder request = HttpRequest.newBuilder(URI.create(url))
                    .timeout(Duration.ofSeconds(12))
                    .method(method, body == null ? HttpRequest.BodyPublishers.noBody()
                            : HttpRequest.BodyPublishers.ofByteArray(body));
            headers.forEach(request::header);
            HttpResponse<byte[]> response = http.send(request.build(), HttpResponse.BodyHandlers.ofByteArray());
            if (response.statusCode() != 200) {
                throw new IOException("got " + response.statusCode());
            }
            return response.body();
        }, Executors.newSingleThreadExecutor(r -> {
            Thread t = new Thread(r, "rusting-share");
            t.setDaemon(true);
            return t;
        }));
    }

    /** Fetches the shop and buyer lists again if they are older than {@code maxAge}. */
    public void refresh(long maxAge) {
        long now = System.currentTimeMillis();
        if (now - fetchedAt < maxAge || !fetching.compareAndSet(false, true)) {
            return;
        }
        fetchedAt = now;
        worker.execute(() -> {
            try {
                String fresh = "?t=" + System.currentTimeMillis() / 60_000;
                List<Item> items = new ArrayList<>();
                for (String line : text(SITE + "shop.txt" + fresh).split("\n")) {
                    String[] part = line.trim().split(" +");
                    if (part.length >= 3 && items.size() < 16 && part[1].matches("\\d{1,5}")
                            && part[2].startsWith("https://buy.stripe.com/")) {
                        items.add(new Item(part[0], Integer.parseInt(part[1]), part[2]));
                    }
                }
                Map<String, Integer> owners = new HashMap<>();
                for (String line : text(SITE + "owned.txt" + fresh).split("\n")) {
                    String[] part = line.trim().split(" ");
                    if (part.length == 2 && part[1].matches("\\d{1,5}")) {
                        owners.put(part[0], Integer.parseInt(part[1]));
                    }
                }
                store.set(new Store(List.copyOf(items), owners));
                version++;
            } catch (Exception e) {
                // keep what we had
            } finally {
                fetching.set(false);
            }
        });
    }

    public boolean loaded() {
        return store.get() != null;
    }

    public int version() {
        return version;
    }

    public List<Item> items() {
        Store s = store.get();
        return s == null ? List.of() : s.items();
    }

    public int ownedBy(UUID player) {
        Store s = store.get();
        if (s == null) {
            return 0;
        }
        try {
            byte[] id = player.toString().replace("-", "").getBytes(StandardCharsets.US_ASCII);
            String key = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(id));
            return s.owners().getOrDefault(key, 0);
        } catch (java.security.NoSuchAlgorithmException e) {
            throw new AssertionError(e);
        }
    }

    /**
     * Puts {@code mask} into the player's own skin when it differs from what is
     * there. Nothing is uploaded until something has been worn.
     */
    public void publish(String token, int mask) {
        long now = System.currentTimeMillis();
        if (mask != wanted) {
            // someone flicking through the menu should cost one upload, not ten
            wanted = mask;
            triedAt = now - 55_000;
            return;
        }
        byte[] carried = key;
        boolean same = mask == published && java.util.Arrays.equals(carried, publishedKey);
        if (token.isEmpty() || same || now - triedAt < 60_000 || !uploading.compareAndSet(false, true)) {
            return;
        }
        triedAt = now;
        worker.execute(() -> {
            try {
                write(token, mask, carried);
                published = mask;
                publishedKey = carried;
            } catch (Throwable e) {
                // tried again later; Throwable because some phone runtimes lack java.desktop
            } finally {
                uploading.set(false);
            }
        });
    }

    /** True once, after the code has first been added to a skin. */
    public boolean takeNotice() {
        return notice.getAndSet(false);
    }

    private void write(String token, int mask, byte[] carried) throws Exception {
        Map<String, String> auth = Map.of("Authorization", "Bearer " + token);
        String profile = new String(web.call("GET", PROFILE, auth, null), StandardCharsets.UTF_8);
        int capes = profile.indexOf("\"capes\"");
        String skins = capes < 0 ? profile : profile.substring(0, capes);
        for (String skin : skins.split("\\{")) {
            String url = field(skin, "url");
            if (!skin.contains("\"ACTIVE\"") || url == null) {
                continue;
            }
            BufferedImage image = skin(url);
            defaultSkin = false;
            int had = decode(image);
            if (had == mask && java.util.Arrays.equals(decodeKey(image), carried)) {
                return;
            }
            encode(image, mask);
            encodeKey(image, carried);
            ByteArrayOutputStream png = new ByteArrayOutputStream();
            ImageIO.write(image, "png", png);
            String edge = "rusting" + Long.toHexString(System.nanoTime());
            ByteArrayOutputStream body = new ByteArrayOutputStream();
            String variant = "SLIM".equalsIgnoreCase(field(skin, "variant")) ? "slim" : "classic";
            body.write(("--" + edge + "\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n" + variant
                    + "\r\n--" + edge + "\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\""
                    + "\r\nContent-Type: image/png\r\n\r\n").getBytes(StandardCharsets.US_ASCII));
            body.write(png.toByteArray());
            body.write(("\r\n--" + edge + "--\r\n").getBytes(StandardCharsets.US_ASCII));
            web.call("POST", PROFILE + "/skins", Map.of("Authorization", "Bearer " + token,
                    "Content-Type", "multipart/form-data; boundary=" + edge), body.toByteArray());
            if (had == 0 && mask != 0) {
                notice.set(true);
            }
            return;
        }
        defaultSkin = true;
        // a default skin has no file of its own to write into
    }

    /** Reads the codes of nearby players, a few at a time. */
    public void lookup(List<UUID> players) {
        if (!loaded() || !looking.compareAndSet(false, true)) {
            return;
        }
        List<UUID> nearby = players.stream().limit(63).toList();
        worker.execute(() -> {
            try {
                long now = System.currentTimeMillis();
                Map<UUID, Integer> result = new HashMap<>();
                int asked = 0;
                // a long stay on a big server must not keep every player ever seen
                if (seen.size() > 512) {
                    seen.clear();
                    skins.keySet().retainAll(nearby);
                }
                for (UUID id : nearby) {
                    Seen known = seen.get(id);
                    // offline-mode servers make up their own ids, which Mojang cannot answer
                    if (id.version() == 4 && (known == null || now - known.at() > 300_000) && asked < 6) {
                        asked++;
                        known = new Seen(now, read(id));
                        seen.put(id, known);
                    }
                    if (known != null && known.code() != 0) {
                        result.put(id, known.code() & (FREE | ownedBy(id)));
                    }
                }
                found.set(result);
            } finally {
                looking.set(false);
            }
        });
    }

    /** The skin of someone already looked up, if it is the full 64 by 64. */
    public Skin skinOf(UUID player) {
        return skins.get(player);
    }

    /** The front of someone's head, hat included, as 8 by 8 RGB. Blocks. */
    public byte[] face(UUID player) {
        if (!skins.containsKey(player)) {
            read(player);
        }
        Skin skin = skins.get(player);
        if (skin == null) {
            return null;
        }
        byte[] face = new byte[8 * 8 * 3];
        for (int y = 0; y < 8; y++) {
            for (int x = 0; x < 8; x++) {
                int under = ((8 + y) * 64 + 8 + x) * 4;
                int hat = ((8 + y) * 64 + 40 + x) * 4;
                int from = (skin.rgba()[hat + 3] & 0xff) > 127 ? hat : under;
                System.arraycopy(skin.rgba(), from, face, (y * 8 + x) * 3, 3);
            }
        }
        return face;
    }

    public Map<UUID, Integer> poll() {
        return found.getAndSet(null);
    }

    private int read(UUID id) {
        try {
            String reply = text(SESSION + id.toString().replace("-", ""));
            String value = field(reply, "value");
            if (value == null) {
                return 0;
            }
            String textures = new String(Base64.getDecoder().decode(value), StandardCharsets.UTF_8);
            Matcher url = Pattern.compile("\"SKIN\"\\s*:\\s*\\{\\s*\"url\"\\s*:\\s*\"([^\"]+)\"").matcher(textures);
            if (!url.find()) {
                return 0;
            }
            BufferedImage image = skin(url.group(1));
            keep(id, image, textures.contains("\"slim\""));
            return decode(image);
        } catch (Throwable e) {
            return 0;
        }
    }

    private void keep(UUID id, BufferedImage image, boolean slim) {
        if (image.getHeight() != 64) {
            return;
        }
        byte[] rgba = new byte[64 * 64 * 4];
        for (int i = 0; i < 64 * 64; i++) {
            int argb = image.getRGB(i % 64, i / 64);
            rgba[i * 4] = (byte) (argb >> 16);
            rgba[i * 4 + 1] = (byte) (argb >> 8);
            rgba[i * 4 + 2] = (byte) argb;
            rgba[i * 4 + 3] = (byte) (argb >>> 24);
        }
        Skin old = skins.get(id);
        // keep the same object while nothing changed, so it is not rebuilt
        if (old == null || old.slim() != slim || !java.util.Arrays.equals(old.rgba(), rgba)) {
            skins.put(id, new Skin(rgba, slim));
        }
    }

    private BufferedImage skin(String url) throws Exception {
        Matcher m = Pattern.compile("https?://textures\\.minecraft\\.net/texture/([0-9a-f]+)").matcher(url);
        if (!m.matches()) {
            throw new IOException("not a Mojang texture");
        }
        byte[] png = web.call("GET", "https://textures.minecraft.net/texture/" + m.group(1), Map.of(), null);
        if (png.length > 200_000) {
            throw new IOException("too big for a skin");
        }
        ImageIO.setUseCache(false);
        BufferedImage read = ImageIO.read(new ByteArrayInputStream(png));
        if (read == null || read.getWidth() != 64 || (read.getHeight() != 64 && read.getHeight() != 32)) {
            throw new IOException("not a skin");
        }
        BufferedImage copy = new BufferedImage(64, read.getHeight(), BufferedImage.TYPE_INT_ARGB);
        boolean grey = read.getColorModel().getNumColorComponents() == 1
                && !(read.getColorModel() instanceof java.awt.image.IndexColorModel);
        for (int y = 0; y < read.getHeight(); y++) {
            for (int x = 0; x < 64; x++) {
                if (grey) {
                    // getRGB would gamma-shift grey images and wash the skin out
                    int v = read.getRaster().getSample(x, y, 0);
                    int a = read.getColorModel().hasAlpha() ? read.getRaster().getSample(x, y, 1) : 255;
                    copy.setRGB(x, y, a << 24 | v << 16 | v << 8 | v);
                } else {
                    copy.setRGB(x, y, read.getRGB(x, y));
                }
            }
        }
        return copy;
    }

    /** The worn mask written in a skin, or 0. */
    public static int decode(BufferedImage skin) {
        if (skin.getRGB(0, 0) != MAGIC) {
            return 0;
        }
        int mask = skin.getRGB(1, 0) & 0xffff;
        return (skin.getRGB(2, 0) & 0xffff) == (~mask & 0xffff) ? mask : 0;
    }

    /** The top left corner of a skin is never drawn. A zero mask clears it. */
    public static void encode(BufferedImage skin, int mask) {
        skin.setRGB(0, 0, mask == 0 ? 0 : MAGIC);
        skin.setRGB(1, 0, mask == 0 ? 0 : 0xff000000 | mask & 0xffff);
        skin.setRGB(2, 0, mask == 0 ? 0 : 0xff000000 | ~mask & 0xffff);
    }

    /** Includes this key in your skin from the next upload, or takes it out. */
    public void carry(byte[] friendKey) {
        if (!java.util.Arrays.equals(key, friendKey)) {
            key = friendKey;
            triedAt = 0;
        }
    }

    /** Set when the skin has no file to write into, as with the default ones. */
    public boolean defaultSkin() {
        return defaultSkin;
    }

    /** Looks up a player by username; null if there is none. Blocks. */
    public dev.rusting.p2p.Requests.Profile byName(String name) {
        try {
            String reply = text("https://api.minecraftservices.com/minecraft/profile/lookup/name/" + name);
            String id = field(reply, "id");
            String proper = field(reply, "name");
            return id == null || !id.matches("[0-9a-f]{32}") || proper == null || !proper.matches("\\w{1,16}") ? null
                    : new dev.rusting.p2p.Requests.Profile(new UUID(Long.parseUnsignedLong(id.substring(0, 16), 16),
                            Long.parseUnsignedLong(id.substring(16), 16)), proper);
        } catch (Exception e) {
            return null;
        }
    }

    /** A player's name as Mojang has it now. Blocks. */
    public dev.rusting.p2p.Requests.Profile byId(UUID id) {
        try {
            String name = field(text(SESSION + id.toString().replace("-", "")), "name");
            return name == null || !name.matches("\\w{1,16}") ? null
                    : new dev.rusting.p2p.Requests.Profile(id, name);
        } catch (Exception e) {
            return null;
        }
    }

    private volatile List<java.security.PublicKey> issuers = List.of();

    /** The keys Mojang signs player certificates with. Blocks the first time. */
    public List<java.security.PublicKey> certificateKeys() {
        if (issuers.isEmpty()) {
            try {
                String reply = text("https://api.minecraftservices.com/publickeys");
                Matcher list = Pattern.compile("\"playerCertificateKeys\"\\s*:\\s*\\[([^\\]]*)\\]").matcher(reply);
                List<java.security.PublicKey> found = new java.util.ArrayList<>();
                if (list.find()) {
                    Matcher key = Pattern.compile("\"publicKey\"\\s*:\\s*\"([^\"]+)\"").matcher(list.group(1));
                    while (key.find()) {
                        found.add(java.security.KeyFactory.getInstance("RSA").generatePublic(
                                new java.security.spec.X509EncodedKeySpec(
                                        Base64.getMimeDecoder().decode(key.group(1).replace("\\/", "/")))));
                    }
                }
                issuers = List.copyOf(found);
            } catch (Exception e) {
                return List.of();
            }
        }
        return issuers;
    }

    // a corner of the skin that is never drawn, below the cosmetics code
    private static final int KEY_MARK = 0xff524b31;

    /** The friend key written in a skin, or null. */
    public static byte[] decodeKey(BufferedImage skin) {
        if (skin.getRGB(0, 1) != KEY_MARK) {
            return null;
        }
        byte[] out = new byte[32];
        for (int i = 0; i < 32; i++) {
            int pixel = 1 + i / 3;
            out[i] = (byte) (skin.getRGB(pixel % 8, 1 + pixel / 8) >> (16 - 8 * (i % 3)));
        }
        return out;
    }

    /** Writes a 32 byte key, or clears it when null. */
    public static void encodeKey(BufferedImage skin, byte[] friendKey) {
        if (friendKey == null && skin.getRGB(0, 1) != KEY_MARK) {
            return;
        }
        for (int pixel = 0; pixel <= 11; pixel++) {
            int argb = 0;
            if (friendKey != null && pixel == 0) {
                argb = KEY_MARK;
            } else if (friendKey != null) {
                argb = 0xff000000;
                for (int i = 0; i < 3; i++) {
                    int at = (pixel - 1) * 3 + i;
                    argb |= (at < 32 ? friendKey[at] & 0xff : 0) << (16 - 8 * i);
                }
            }
            skin.setRGB(pixel % 8, 1 + pixel / 8, argb);
        }
    }

    private String text(String url) throws Exception {
        return new String(web.call("GET", url, Map.of(), null), StandardCharsets.UTF_8);
    }

    private static String field(String json, String name) {
        Matcher m = Pattern.compile("\"" + name + "\"\\s*:\\s*\"([^\"]*)\"").matcher(json);
        return m.find() ? m.group(1) : null;
    }
}
