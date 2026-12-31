import dev.rusting.Canvas;
import dev.rusting.Client;

import java.awt.Color;
import java.awt.Font;
import java.awt.GradientPaint;
import java.awt.Graphics2D;
import java.awt.image.BufferedImage;
import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;
import java.util.UUID;
import javax.imageio.ImageIO;

/** Drives the real native library through the real Java bridge, without Minecraft. */
public class Smoke {
    static final int W = 427, H = 240, SCALE = 3;

    static final class Picture implements Canvas {
        final BufferedImage image = new BufferedImage(W * SCALE, H * SCALE, BufferedImage.TYPE_INT_RGB);
        final Graphics2D g = image.createGraphics();
        int drawn;

        Picture() {
            g.scale(SCALE, SCALE);
            g.setFont(new Font(Font.MONOSPACED, Font.PLAIN, 9));
        }

        public void rect(int x, int y, int w, int h, int argb) {
            g.setColor(new Color(argb, true));
            g.fillRect(x, y, w, h);
            drawn++;
        }

        public void gradient(int x, int y, int w, int h, int top, int bottom) {
            g.setPaint(new GradientPaint(x, y, new Color(top, true), x, y + h, new Color(bottom, true)));
            g.fillRect(x, y, w, h);
        }

        public void text(int x, int y, int argb, boolean centered, String text) {
            g.setColor(new Color(argb, true));
            g.drawString(text, centered ? x - g.getFontMetrics().stringWidth(text) / 2 : x, y + 8);
        }
    }

    static void check(boolean ok, String what) {
        if (!ok) throw new AssertionError(what);
        System.out.println("ok   " + what);
    }

    public static void main(String[] args) throws Exception {
        Path dir = Files.createTempDirectory("rusting");
        Client client = Client.start(dir);

        Picture checking = new Picture();
        client.menu(W, H, 0, 0, false, checking);
        ImageIO.write(checking.image, "png", new File(args[0], "signin.png"));
        Client.Hud sample = new Client.Hud(W, H, 240, 23, 10.5, 64, -3, 90, 6000, 1,
                new int[] {5, 0, 0, 0}, new int[] {100, 0, 0, 0}, 5, List.of(new Client.Effect("Speed", 90, 1)),
                new Client.Vitals(4, 20, 5, 300, 300, 0, 11, 3, 100, 1, 8, 4, 12, false, new Client.Kit(30, 0.5f, 64, 12, 3, 20, 2, 400, false, false, false, false, 900, 2048, "dark_forest")));
        Picture locked = new Picture();
        client.hud(sample, locked);
        check(locked.drawn == 0, "nothing works before sign-in");

        client.checkAccount(false, id -> { throw new Exception("bad session"); });
        Thread.sleep(200);
        client.checkAccount(false, id -> {});
        check(client.refused(), "bad session is refused");
        // press "try again", then succeed
        client.menu(W, H, 0, 0, false, new Picture());
        client.click(W / 2 - 12, Math.max(H / 2 - 68, 10) + 90, false, new Canvas() {});
        client.checkAccount(false, id -> {});
        Thread.sleep(200);
        client.checkAccount(false, id -> {});
        check(!client.refused(), "genuine session unlocks");

        Picture title = new Picture();
        client.menu(W, H, W / 2, 110, false, title);
        check(title.drawn > 100, "title screen draws");
        ImageIO.write(title.image, "png", new File(args[0], "title.png"));

        int[] action = {0};
        Canvas capture = new Canvas() {
            public void action(int code) {
                action[0] = code;
            }
        };
        client.click(W / 2, Math.max(H / 2 - 68, 10) + 54, false, capture);
        check(action[0] == Client.ACTION_SINGLEPLAYER, "singleplayer button");

        client.openSettings(true);
        client.menu(W, H, 0, 0, false, new Picture());
        // six centred tabs; the last one is the Java mod list
        client.click(W / 2 + 140, 16, false, capture);
        Picture mods = new Picture();
        client.menu(W, H, 0, 0, false, mods);
        ImageIO.write(mods.image, "png", new File(args[0], "mods.png"));

        Picture hud = new Picture();
        client.hud(sample, hud);
        check(hud.drawn > 0, "hud draws");

        List<Client.Actor> me = List.of(new Client.Actor(UUID.randomUUID(), 0, 64, 0, 0));
        client.tick(true, me, () -> "", new Canvas() {});
        client.hud(new Client.Hud(W, H, 240, 23, 10.5, 64, -3, 90, 13000, 0, new int[4], new int[4], 0, List.of(),
                new Client.Vitals(0, 20, 20, 300, 300, 1, 11, 0, 0, 0, 0, 30, 0, false, new Client.Kit(30, 0.5f, 64, 12, 3, 20, 2, 400, false, false, false, false, 900, 2048, "dark_forest"))), new Picture());
        Picture ready = new Picture();
        client.hud(sample, new Picture());
        client.hud(new Client.Hud(W, H, 240, 23, 2, 64, 1, 90, 13000, 0, new int[4], new int[4], 0, List.of(),
                new Client.Vitals(18, 20, 20, 300, 300, 1, 11, 0, 0, 1, 0, 30, 9, true, new Client.Kit(30, 0.5f, 64, 12, 3, 20, 2, 400, false, false, false, false, 900, 2048, "dark_forest"))), ready);
        ImageIO.write(ready.image, "png", new File(args[0], "ready.png"));
        client.openSettings(true);
        client.menu(W, H, 0, 0, false, new Picture());
        client.click(W / 2 - 24, 16, false, capture);
        client.menu(W, H, 0, 0, false, new Picture());
        client.click(W / 2 - 150, 72, false, capture);
        Client.Want want = client.behave(new Client.State(false, false, false, 0, 0, 0, 0, 0, 60, 20, false, false));
        check(want.fpsCap() == 10, "background fps saver");
        check(!client.chatIn("", "hello", "Steve", "").hide(), "chat passes through");
        check(dev.rusting.Pad.stick(0.1f, 0.05f, 0, 0, 0.15f)[0] == 0, "stick dead zone");
        check(Math.abs(dev.rusting.Pad.stick(1, 0, 0, 0, 0.15f)[0] - 1) < 1e-5f, "stick reaches full");
        check(dev.rusting.Pad.stick(0.2f, 0, 0.2f, 0, 0.05f)[0] == 0, "drift calibrated out");
        check(dev.rusting.Pad.slice(0, -1, 8) == 0 && dev.rusting.Pad.slice(1, 0, 8) == 2
                && dev.rusting.Pad.slice(-0.7f, -0.7f, 8) == 7 && dev.rusting.Pad.slice(0, 0, 8) == -1, "radial wheel");
        check(dev.rusting.Mask.cover("Sending you to mini12A!").equals("Sending you to ***!"), "lobby code covered");
        check(dev.rusting.Mask.cover("\u00a7712/31/26 m1\u00a7724BC").equals("12/31/26 ***"), "scoreboard code covered");
        check(dev.rusting.Mask.cover("join 81.2.69.142:25565 or play.example.net").equals("join *** or ***"), "addresses covered");
        check(dev.rusting.Mask.cover("gg, that was 100 to 3.5") == null, "ordinary talk kept");
        check("Ann: see (link)".equals(dev.rusting.Twitch.said(
                "@badges=;display-name=Ann :ann!ann@ann.tmi.twitch.tv PRIVMSG #me :see https://bad.example/x")), "twitch line read");
        check(dev.rusting.Packs.system("Linux", "aarch64", "OpenJDK Runtime Environment") == null, "no engine on arm linux");
        check("windows-x86_64".equals(dev.rusting.Packs.system("Windows 11", "amd64", "OpenJDK")), "windows engine");
        check(dev.rusting.Twitch.said(":tmi.twitch.tv 001 justinfan1 :Welcome") == null, "twitch notice ignored");
        check(client.chatOut(false, ".twitch a b", 0, 0, 0, true).reply().startsWith("Type .twitch"), "bad channel refused");
        check(client.chatOut(false, "hi :heart:", 0, 0, 0, true).text().equals("hi :heart:"), "shorthand off by default");
        check(!client.chatIn("", "free nitro here", "Steve", "").warning().isEmpty(), "scam warning");
        check(!client.chatOut(false, "mail me a@example.com", 0, 0, 0, true).warning().isEmpty(), "contact guard");
        client.flush();
        check(Files.list(dir.resolve("chronicle")).findAny().isPresent(), "chronicle written");
        client.openSettings(true);
        client.menu(W, H, 0, 0, false, new Picture());
        client.click(W / 2 - 150, 36, false, capture);
        check(Files.exists(dir.resolve("rusting.json")), "toggle saved without restart");
        check(client.outfit(java.util.UUID.randomUUID()) == null, "nothing to draw on a stranger");

        long start = System.nanoTime();
        for (int i = 0; i < 2000; i++) client.menu(W, H, 0, 0, false, new Canvas() {});
        System.out.printf("menu frame: %.3f ms%n", (System.nanoTime() - start) / 2000 / 1e6);
    }
}
