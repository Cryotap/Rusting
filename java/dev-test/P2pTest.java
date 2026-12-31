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

        // the launcher reads the player count from these boxes without Java
        check(Arrays.equals(dev.rusting.p2p.Beacon.targets(),
                java.nio.file.Files.readAllBytes(java.nio.file.Path.of("crates/launcher/src/online.keys"))),
                "the launcher looks in the same boxes");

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
        // messages: sent, shown once, confirmed
        var ma = new dev.rusting.p2p.Messenger(a, root.resolve("a"));
        var mb = new dev.rusting.p2p.Messenger(b, root.resolve("b"));
        try (Dht dht = new Dht(entry)) {
            ma.chats();
            mb.chats();
            check(ma.send(benId, "hi \u00a7c there\n"), "queued");
            check(!ma.delivered(ma.lines(benId).get(0).id()), "not yet");
            ma.round(dht);
            mb.round(dht);
            mb.round(dht);
            check(mb.lines(annId).size() == 1 && mb.lines(annId).get(0).text().equals("hi  c there"), "arrives once, cleaned");
            check(mb.takeArrived() == 1 && mb.chat(annId).unread == 1, "counted");
            ma.round(dht);
            check(ma.delivered(ma.lines(benId).get(0).id()), "confirmed");
            check(!ma.send(benId, "   "), "nothing to say");
            check(new dev.rusting.p2p.Messenger(b, root.resolve("b")).chats().get(0).lines.size() == 1, "kept");
        }
        // a group of three, where two of them are not friends with each other
        var catId = java.util.UUID.randomUUID();
        var c = new dev.rusting.p2p.Social(root.resolve("c"), catId, "Cat", id -> null);
        a.add(c.code());
        c.add(a.code());
        var mc = new dev.rusting.p2p.Messenger(c, root.resolve("c"));
        try (Dht dht = new Dht(entry)) {
            var group = ma.createGroup(List.of(benId, catId));
            check(group != null && ma.createGroup(List.of(benId)) == null, "needs two friends");
            ma.round(dht);
            mb.round(dht);
            mc.round(dht);
            check(mb.chat(group) != null && mc.chat(group).members.size() == 3, "invited");
            check(mc.send(group, "all here?"), "group send");
            mc.round(dht);
            mb.round(dht);
            ma.round(dht);
            check(mb.lines(group).size() == 1 && ma.lines(group).size() == 1, "everyone hears");
            mb.leave(group);
            mb.round(dht);
            ma.round(dht);
            check(ma.chat(group).members.size() == 2, "left");
        }
        // friend request by name, signed with stand-ins for Mojang's certificates
        var rsa = java.security.KeyPairGenerator.getInstance("RSA");
        rsa.initialize(2048);
        var issuer = rsa.generateKeyPair();
        var danId = java.util.UUID.randomUUID();
        var eveId = java.util.UUID.randomUUID();
        var d = new dev.rusting.p2p.Social(root.resolve("d"), danId, "Dan", id -> null);
        var e = new dev.rusting.p2p.Social(root.resolve("e"), eveId, "Eva", id -> null);
        var md = new dev.rusting.p2p.Messenger(d, root.resolve("d"));
        var me = new dev.rusting.p2p.Messenger(e, root.resolve("e"));
        var names = Map.of(danId, "Dan", eveId, "Eva");
        var directory = new dev.rusting.p2p.Requests.Directory() {
            public dev.rusting.p2p.Requests.Profile byName(String name) {
                return names.entrySet().stream().filter(x -> x.getValue().equals(name)).findFirst()
                        .map(x -> byId(x.getKey())).orElse(null);
            }

            public dev.rusting.p2p.Requests.Profile byId(java.util.UUID id) {
                return new dev.rusting.p2p.Requests.Profile(id, names.get(id));
            }
        };
        var papers = new java.util.HashMap<java.util.UUID, dev.rusting.p2p.Certificates>();
        for (var id : names.keySet()) {
            var pair = rsa.generateKeyPair();
            long expires = System.currentTimeMillis() + 3_600_000;
            byte[] der = pair.getPublic().getEncoded();
            var issue = java.security.Signature.getInstance("SHA1withRSA");
            issue.initSign(issuer.getPrivate());
            issue.update(java.nio.ByteBuffer.allocate(24 + der.length).putLong(id.getMostSignificantBits())
                    .putLong(id.getLeastSignificantBits()).putLong(expires).put(der).array());
            var own = new dev.rusting.p2p.Certificates.Own(expires, der, issue.sign(), pair.getPrivate());
            papers.put(id, new dev.rusting.p2p.Certificates(() -> own,
                    () -> java.util.List.of(issuer.getPublic())));
        }
        var proof = papers.get(danId).sign(new byte[] {1});
        check(papers.get(eveId).genuine(danId, new byte[] {1}, proof), "a real signature");
        check(!papers.get(eveId).genuine(eveId, new byte[] {1}, proof), "not somebody else's name");
        check(!papers.get(eveId).genuine(danId, new byte[] {2}, proof), "not other words");
        var rd = new dev.rusting.p2p.Requests(d, md, directory, papers.get(danId));
        var re = new dev.rusting.p2p.Requests(e, me, directory, papers.get(eveId));
        try (Dht dht = new Dht(entry)) {
            long now = System.currentTimeMillis() / 1000;
            rd.add("Eva");
            rd.round(dht, now);
            re.round(dht, now);
            check(re.incoming().size() == 1 && re.incoming().get(0).name().equals("Dan"), "request arrives");
            check(e.rows().isEmpty(), "not friends until accepted");
            re.accept(danId);
            re.round(dht, now);
            rd.round(dht, now + 30);
            check(d.rows().size() == 1 && e.rows().size() == 1 && d.rows().get(0).name().equals("Eva"),
                    "friends both ways");
        }

        // the direct line: addresses cross in the boxes, then words go straight over
        md.connect(entry, true);
        me.connect(entry, true);
        try (Dht dht = new Dht(entry)) {
            md.round(dht);
            me.round(dht);
            md.round(dht);
        }
        for (int i = 0; i < 100 && !(md.direct(eveId) && me.direct(danId)); i++) {
            md.tend();
            me.tend();
            Thread.sleep(50);
        }
        check(md.direct(eveId) && me.direct(danId), "a direct line");
        md.chats();
        long before = System.currentTimeMillis();
        check(md.send(eveId, "straight over"), "sent");
        for (int i = 0; i < 100 && (me.lines(danId).isEmpty() || !md.delivered(md.lines(eveId).get(0).id())); i++) {
            Thread.sleep(10);
        }
        check(me.lines(danId).size() == 1 && md.delivered(md.lines(eveId).get(0).id()), "arrives and is confirmed");
        System.out.println("direct message confirmed in " + (System.currentTimeMillis() - before) + " ms");
        var skin = new java.awt.image.BufferedImage(64, 64, java.awt.image.BufferedImage.TYPE_INT_ARGB);
        byte[] friendKey = ann.publicKey();
        dev.rusting.Share.encodeKey(skin, friendKey);
        check(Arrays.equals(friendKey, dev.rusting.Share.decodeKey(skin)), "key survives the skin");
        dev.rusting.Share.encodeKey(skin, null);
        check(dev.rusting.Share.decodeKey(skin) == null && skin.getRGB(1, 1) == 0, "and can be taken out");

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
