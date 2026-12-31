import dev.rusting.Share;
import java.awt.image.BufferedImage;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.Base64;
import java.util.HexFormat;
import java.util.List;
import java.util.UUID;
import javax.imageio.ImageIO;

/** Two players and a pretend Mojang: what one wears, the other should see. */
public class ShareTest {
    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
        System.out.println("ok   " + what);
    }

    static byte[] png(BufferedImage i) throws Exception {
        var out = new ByteArrayOutputStream();
        ImageIO.write(i, "png", out);
        return out.toByteArray();
    }

    static byte[] utf(String s) {
        return s.getBytes(StandardCharsets.UTF_8);
    }

    public static void main(String[] args) throws Exception {
        var start = new BufferedImage(64, 64, BufferedImage.TYPE_INT_ARGB);
        start.setRGB(20, 20, 0xff123456);
        byte[][] skin = {png(start)};
        int[] uploads = {0};
        UUID wearer = UUID.randomUUID(), viewer = UUID.randomUUID();
        String[] owners = {""};
        Share.Web web = (method, url, headers, body) -> {
            if (url.contains("shop.txt")) return utf("# none\ntophat 149 https://buy.stripe.com/x plink_1\n");
            if (url.contains("owned.txt")) return utf(owners[0]);
            if (url.endsWith("/minecraft/profile")) {
                return utf("{\"skins\":[{\"state\":\"ACTIVE\",\"url\":\"http://textures.minecraft.net/texture/ab\","
                        + "\"variant\":\"SLIM\"}],\"capes\":[]}");
            }
            if (url.endsWith("/skins")) {
                String head = new String(body, StandardCharsets.ISO_8859_1);
                int from = head.indexOf("image/png\r\n\r\n") + 13, to = head.lastIndexOf("\r\n--");
                if (!head.contains("\r\nslim\r\n")) throw new AssertionError("variant");
                skin[0] = Arrays.copyOfRange(body, from, to);
                uploads[0]++;
                return utf("{}");
            }
            if (url.contains("sessionserver")) {
                String t = "{\"textures\":{\"SKIN\":{\"url\":\"http://textures.minecraft.net/texture/ab\"}}}";
                return utf("{\"properties\":[{\"name\":\"textures\",\"value\":\""
                        + Base64.getEncoder().encodeToString(utf(t)) + "\"}]}");
            }
            return skin[0];
        };
        var share = new Share(web, Runnable::run);
        share.refresh(0);
        check(share.loaded() && share.items().size() == 1, "shop list read");
        // nothing worn: the skin is left alone
        share.publish("t", 0);
        share.publish("t", 0);
        check(uploads[0] == 0, "no upload for nothing");

        int worn = 1 | 1 << 10; // halo and the paid top hat
        var mine = new Share(web, Runnable::run);
        mine.publish("t", worn);
        Thread.sleep(5100);
        mine.publish("t", worn);
        check(uploads[0] == 1 && mine.takeNotice(), "code uploaded once, with a notice");
        var after = ImageIO.read(new ByteArrayInputStream(skin[0]));
        check(after.getRGB(20, 20) == 0xff123456 && Share.decode(after) == worn, "skin kept, code added");

        var other = new Share(web, Runnable::run);
        other.refresh(0);
        other.lookup(List.of(wearer));
        check(other.poll().get(wearer) == 1, "unpaid item is not shown to others");

        byte[] id = utf(wearer.toString().replace("-", ""));
        owners[0] = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(id)) + " 1024\n";
        var later = new Share(web, Runnable::run);
        later.refresh(0);
        later.lookup(List.of(wearer, viewer));
        check(later.poll().get(wearer) == worn, "bought item is shown");
    }
}
