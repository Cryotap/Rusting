package dev.rusting;

import java.io.IOException;
import java.net.URI;
import java.net.http.HttpClient;
import java.net.http.HttpRequest;
import java.net.http.HttpResponse;
import java.time.Duration;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicReference;

/** Talks to the cosmetics server off the game thread. Failures are silent by design. */
public final class Sync {
    @FunctionalInterface
    public interface Joiner {
        void join(String serverId) throws Exception;
    }

    record Item(String slug, int pence, String url) {}

    record Shop(List<Item> items, int owned) {}

    private final AtomicReference<Shop> shopResult = new AtomicReference<>();
    private final String base;
    private final HttpClient http = HttpClient.newBuilder().connectTimeout(Duration.ofSeconds(5)).build();
    private final ExecutorService worker = Executors.newSingleThreadExecutor(r -> {
        Thread t = new Thread(r, "rusting-sync");
        t.setDaemon(true);
        return t;
    });
    private final AtomicReference<Map<UUID, Integer>> result = new AtomicReference<>();
    private final AtomicBoolean askingShop = new AtomicBoolean();
    private int publishedMask = -1;
    private long publishedAt;

    private Sync(String base) {
        this.base = base;
    }

    static Sync connect(String url) {
        boolean safe = url.startsWith("https://") || url.startsWith("http://127.0.0.1:");
        return safe ? new Sync(url.replaceAll("/+$", "")) : null;
    }

    void publish(String name, int mask, Joiner joiner) {
        worker.execute(() -> {
            long now = System.currentTimeMillis();
            // the server forgets us after an hour
            if (mask == publishedMask && now - publishedAt < 30 * 60_000) {
                return;
            }
            try {
                String id = request("GET", "/challenge?name=" + name);
                if (!id.matches("[0-9a-f]{40}")) {
                    return;
                }
                joiner.join(id);
                request("POST", "/publish?id=" + id + "&mask=" + mask);
                publishedMask = mask;
                publishedAt = now;
            } catch (Exception e) {
                // offline accounts and outages just mean nobody sees the cosmetics
            }
        });
    }

    void lookup(List<UUID> players) {
        if (players.isEmpty()) {
            return;
        }
        String ids = String.join(",", players.stream().limit(64).map(u -> u.toString().replace("-", "")).toList());
        worker.execute(() -> {
            try {
                Map<UUID, Integer> found = new HashMap<>();
                for (String line : request("GET", "/lookup?ids=" + ids).split("\n")) {
                    String[] part = line.split(":");
                    if (part.length == 2 && part[0].length() == 32) {
                        found.put(parse(part[0]), Integer.parseInt(part[1]));
                    }
                }
                result.set(found);
            } catch (Exception e) {
                // keep what we had
            }
        });
    }

    void shop(UUID self) {
        // a slow server must not leave a queue of the same question behind
        if (!askingShop.compareAndSet(false, true)) {
            return;
        }
        worker.execute(() -> {
            try {
                List<Item> items = new ArrayList<>();
                for (String line : request("GET", "/shop").split("\n")) {
                    String[] part = line.split(" ");
                    if (part.length == 3 && items.size() < 16) {
                        items.add(new Item(part[0], Integer.parseInt(part[1]), part[2]));
                    }
                }
                int owned = Integer.parseInt(request("GET", "/owned?id=" + self.toString().replace("-", "")).trim());
                shopResult.set(new Shop(items, owned));
            } catch (Exception e) {
                // the menu says the shop is offline until an answer arrives
            } finally {
                askingShop.set(false);
            }
        });
    }

    Shop pollShop() {
        return shopResult.getAndSet(null);
    }

    Map<UUID, Integer> poll() {
        return result.getAndSet(null);
    }

    private static UUID parse(String hex) {
        return new UUID(Long.parseUnsignedLong(hex.substring(0, 16), 16),
                Long.parseUnsignedLong(hex.substring(16), 16));
    }

    private String request(String method, String path) throws IOException, InterruptedException {
        HttpRequest request = HttpRequest.newBuilder(URI.create(base + path))
                .timeout(Duration.ofSeconds(12))
                .method(method, HttpRequest.BodyPublishers.noBody())
                .build();
        HttpResponse<String> response = http.send(request, HttpResponse.BodyHandlers.ofString());
        if (response.statusCode() != 200) {
            throw new IOException("sync server said " + response.statusCode());
        }
        return response.body();
    }
}
