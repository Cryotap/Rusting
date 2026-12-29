import dev.rusting.p2p.Bencode;
import dev.rusting.p2p.Dht;
import dev.rusting.p2p.Keys;
import dev.rusting.p2p.Presence;

import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/** Two friends find each other through a stand-in DHT node on this machine. */
public final class P2pTest {
    private static void check(boolean ok, String what) {
        if (!ok) {
            throw new AssertionError(what);
        }
    }

    public static void main(String[] args) throws Exception {
        DatagramSocket node = new DatagramSocket(0, InetAddress.getLoopbackAddress());
        Map<String, Map<?, ?>> held = new TreeMap<>();
        Thread server = new Thread(() -> serve(node, held));
        server.setDaemon(true);
        server.start();
        List<InetSocketAddress> entry = List.of((InetSocketAddress) node.getLocalSocketAddress());

        Keys.Identity ann = Keys.load(Keys.create().stored());
        Keys.Identity ben = Keys.create();
        Keys.Identity eve = Keys.create();
        check(Arrays.equals(Keys.channel(ann, ben.publicKey(), ann.publicKey()).publicKey(),
                Keys.channel(ben, ann.publicKey(), ann.publicKey()).publicKey()), "both sides meet in one place");

        var world = new Presence.World("Ann's base", "26.4", InetAddress.getByName("81.2.69.142"), 25565);
        try (Dht dht = new Dht(entry)) {
            check(Presence.look(dht, ben, ann.publicKey(), 1000) == null, "nothing yet");
            check(Presence.announce(dht, ann, ben.publicKey(), world, 1000) == 1, "stored");
            check(world.equals(Presence.look(dht, ben, ann.publicKey(), 1010)), "friend reads it");
            check(Presence.look(dht, eve, ann.publicKey(), 1010) == null, "stranger cannot");
            check(Presence.look(dht, ben, ann.publicKey(), 2000) == null, "goes stale");
            Presence.announce(dht, ann, ben.publicKey(), null, 1020);
            check(Presence.look(dht, ben, ann.publicKey(), 1021) == null, "closed");
        }
        // the friends page: swap codes, open, be seen as joinable
        var root = java.nio.file.Files.createTempDirectory("social");
        var annId = java.util.UUID.randomUUID();
        var benId = java.util.UUID.randomUUID();
        var a = new dev.rusting.p2p.Social(root.resolve("a"), annId, "Ann", id -> null);
        var b = new dev.rusting.p2p.Social(root.resolve("b"), benId, "Ben", id -> null);
        a.add(b.code());
        b.add(a.code());
        check(a.add(a.code()).startsWith("That is your own"), "not yourself");
        check(a.add("rusting-friend:nonsense").startsWith("Copy"), "refuses junk");
        try (Dht dht = new Dht(entry)) {
            long now = System.currentTimeMillis() / 1000;
            a.open(world);
            a.round(dht, now);
            b.round(dht, now);
            check(world.equals(b.rows().get(0).world()), "friends see the world by default");
            a.toggleAllowed(benId);
            check(a.allowed().isEmpty(), "switched off");
            a.round(dht, now);
            b.round(dht, now);
            check(b.rows().get(0).world() == null, "no longer offered");
            a.toggleAllowed(benId);
            a.round(dht, now + 1);
            b.round(dht, now + 1);
            check(world.equals(b.rows().get(0).world()), "allowed again");
            a.open(null);
            a.round(dht, now + 2);
            b.round(dht, now + 2);
            check(b.rows().get(0).world() == null, "closed again");
        }
        check(Bencode.decode("d1:ai1ee".getBytes()) != null, "decodes");
        for (String bad : new String[] {"", "i1", "99999:a", "d1:a", "llllllllllllllllllee", "i1ei2e"}) {
            check(Bencode.decode(bad.getBytes()) == null, "refuses " + bad);
        }
        node.close();
        System.out.println("p2p ok");
    }

    private static void serve(DatagramSocket node, Map<String, Map<?, ?>> held) {
        byte[] buffer = new byte[2048];
        while (!node.isClosed()) {
            try {
                DatagramPacket packet = new DatagramPacket(buffer, buffer.length);
                node.receive(packet);
                Map<?, ?> message = (Map<?, ?>) Bencode.decode(Arrays.copyOf(buffer, packet.getLength()));
                Map<?, ?> asked = (Map<?, ?>) message.get("a");
                Map<String, Object> reply = new TreeMap<>();
                reply.put("id", new byte[20]);
                if (new String((byte[]) message.get("q")).equals("put")) {
                    byte[] target = java.security.MessageDigest.getInstance("SHA-1").digest((byte[]) asked.get("k"));
                    held.put(Arrays.toString(target), asked);
                } else {
                    reply.put("token", new byte[] {1});
                    Map<?, ?> note = held.get(Arrays.toString((byte[]) asked.get("target")));
                    if (note != null) {
                        for (String key : new String[] {"v", "seq", "sig"}) {
                            reply.put(key, note.get(key));
                        }
                    }
                }
                byte[] out = Bencode.encode(Map.of("t", message.get("t"), "y", "r", "r", reply));
                node.send(new DatagramPacket(out, out.length, packet.getSocketAddress()));
            } catch (Exception stop) {
                return;
            }
        }
    }
}
