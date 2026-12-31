import java.io.File;
import java.nio.charset.StandardCharsets;
import java.nio.file.Path;

/** Downloads packs as the game would and translates with them. Needs the internet. */
public class PackTest {
    public static void main(String[] args) throws Exception {
        Path dir = Path.of("packs-test").toAbsolutePath();
        var download = Class.forName("dev.rusting.Packs").getDeclaredMethod("download", Path.class, String.class);
        download.setAccessible(true);
        String[][] cases = { { "es", "hola, necesito ayuda", "help" }, { "ru", "привет, мне нужна помощь", "help" },
                { "ja", "こんにちは、助けてください", "help" }, { "zh", "你好，请帮帮我", "help" } };
        boolean windows = System.getProperty("os.name").startsWith("Windows");
        for (String[] one : cases) {
            download.invoke(null, dir, one[0]);
            File pack = dir.resolve(one[0]).toFile();
            Process engine = new ProcessBuilder(dir.resolve(windows ? "engine.exe" : "engine").toString(),
                    "--model-config-paths", "config.yml").directory(pack).redirectError(ProcessBuilder.Redirect.INHERIT).start();
            engine.getOutputStream().write((one[1] + "\n").getBytes(StandardCharsets.UTF_8));
            engine.getOutputStream().close();
            String english = new String(engine.getInputStream().readAllBytes(), StandardCharsets.UTF_8).trim();
            System.out.println(one[0] + ": " + english);
            if (engine.waitFor() != 0 || !english.toLowerCase().contains(one[2])) {
                throw new AssertionError(one[0] + " did not translate");
            }
        }
    }
}
