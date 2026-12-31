package dev.rusting;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HexFormat;
import java.util.List;
import java.util.Locale;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.function.Consumer;
import java.util.zip.GZIPInputStream;

/** Downloads the chat translator and its language packs, checking each file. */
public final class Packs {
    private final AtomicBoolean busy = new AtomicBoolean();

    /** Fetches one language in the background and reports how it went. */
    void fetch(Path dir, String lang, Consumer<String> say) {
        if (!busy.compareAndSet(false, true)) {
            say.accept("Another pack is still downloading, try again when it is done");
            return;
        }
        Thread thread = new Thread(() -> {
            try {
                download(dir, lang);
                say.accept("The " + lang + " pack is ready");
            } catch (IOException e) {
                say.accept("Could not get the " + lang + " pack: " + e.getMessage());
            } catch (InterruptedException e) {
                Thread.currentThread().interrupt();
            } finally {
                busy.set(false);
            }
        }, "rusting-packs");
        thread.setDaemon(true);
        thread.start();
    }

    /** Which engine this computer can run, or null on phones and unusual machines. */
    public static String system(String os, String arch, String runtime) {
        String name = os.toLowerCase(Locale.ROOT);
        boolean x86 = arch.equals("amd64") || arch.equals("x86_64");
        if (runtime.toLowerCase(Locale.ROOT).contains("android")) {
            return null;
        }
        if (name.startsWith("mac")) {
            // Apple's own translation layer runs the Intel build on M chips
            return "macos-x86_64";
        }
        if (name.startsWith("windows")) {
            return "windows-x86_64";
        }
        return name.startsWith("linux") && x86 ? "linux-x86_64" : null;
    }

    private static void download(Path dir, String lang) throws IOException, InterruptedException {
        String system = system(System.getProperty("os.name", ""), System.getProperty("os.arch", ""),
                System.getProperty("java.runtime.name", ""));
        String[] engine = Pins.ENGINE.lines().map(l -> l.trim().split(" "))
                .filter(p -> p[0].equals(system)).findFirst().orElse(null);
        if (engine == null) {
            throw new IOException("translation does not run on this device");
        }
        List<String[]> files = Pins.FILES.lines().map(l -> l.trim().split(" "))
                .filter(p -> p[0].equals(lang)).toList();
        if (files.isEmpty()) {
            throw new IOException("there is no such pack");
        }
        boolean windows = system.startsWith("windows");
        HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(10))
                .followRedirects(HttpClient.Redirect.NORMAL).build();

        Path program = dir.resolve(windows ? "engine.exe" : "engine");
        if (!Files.isRegularFile(program) || !sha256(Files.readAllBytes(program)).equals(engine[1])) {
            String url = Pins.ENGINES + "translator-" + system + (windows ? ".exe" : "");
            write(program, get(http, url, engine[1], Long.parseLong(engine[2])));
            if (!windows && !program.toFile().setExecutable(true, true)) {
                throw new IOException("the translator could not be made runnable");
            }
        }

        Path pack = dir.resolve(lang);
        Path config = pack.resolve("config.yml");
        Files.deleteIfExists(config);
        List<String> names = new ArrayList<>();
        for (String[] file : files) {
            byte[] data = get(http, Pins.MODELS + file[4], file[2], Long.parseLong(file[3]));
            String name = file[4].substring(file[4].lastIndexOf('/') + 1);
            if (name.endsWith(".gz")) {
                name = name.substring(0, name.length() - 3);
                data = new GZIPInputStream(new ByteArrayInputStream(data)).readNBytes(128 << 20);
            }
            write(pack.resolve(name), data);
            names.add(name);
        }
        // written last: its presence is what says the pack is complete
        write(config, config(names.get(0), names.get(1), names.get(2)).getBytes(java.nio.charset.StandardCharsets.UTF_8));
    }

    private static String config(String model, String vocab, String shortlist) {
        return String.join("\n",
                "relative-paths: true",
                "models: [" + model + "]",
                "vocabs: [" + vocab + ", " + vocab + "]",
                "shortlist: [" + shortlist + ", false]",
                "beam-size: 1",
                "normalize: 1.0",
                "word-penalty: 0",
                "max-length-break: 128",
                "mini-batch-words: 1024",
                "workspace: 128",
                "max-length-factor: 2.0",
                "skip-cost: true",
                "cpu-threads: 1",
                "quiet: true",
                "quiet-translation: true",
                "gemm-precision: int8shiftAlphaAll",
                "");
    }

    private static byte[] get(HttpClient http, String url, String sha, long size) throws IOException, InterruptedException {
        HttpRequest request = HttpRequest.newBuilder(URI.create(url)).timeout(Duration.ofMinutes(5)).build();
        HttpResponse<java.io.InputStream> response = http.send(request, HttpResponse.BodyHandlers.ofInputStream());
        try (var body = response.body()) {
            if (response.statusCode() != 200) {
                throw new IOException("the server said " + response.statusCode());
            }
            // never read more than the file is meant to be
            byte[] data = body.readNBytes(Math.toIntExact(size + 1));
            if (data.length != size || !sha256(data).equals(sha)) {
                throw new IOException("a download failed its check");
            }
            return data;
        }
    }

    private static void write(Path file, byte[] data) throws IOException {
        Files.createDirectories(file.getParent());
        Path part = file.resolveSibling(file.getFileName() + ".part");
        Files.write(part, data);
        Files.move(part, file, StandardCopyOption.REPLACE_EXISTING);
    }

    private static String sha256(byte[] data) {
        try {
            return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(data));
        } catch (NoSuchAlgorithmException e) {
            throw new IllegalStateException(e);
        }
    }
}
