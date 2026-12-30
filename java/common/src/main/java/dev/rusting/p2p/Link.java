package dev.rusting.p2p;

import java.io.IOException;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.Inet6Address;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.NetworkInterface;
import java.net.SocketException;
import java.nio.ByteBuffer;
import java.security.GeneralSecurityException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.BiConsumer;
import java.util.function.Function;

/**
 * A direct line between two friends, so a message arrives at once instead of
 * waiting to be found in the DHT. Each learns the other's addresses from the
 * sealed boxes, both send towards each other until the routers let it through,
 * and everything sent is sealed with a key only the two of them have.
 */
public final class Link implements AutoCloseable {
    private static final byte[] MAGIC = {'R', 'S', 'D', '1'};
    /** quiet for this long and the line is taken to be down */
    private static final long LOST = 45_000;
    private static final int MOST_ADDRESSES = 6;

    private static final class Way {
        List<InetSocketAddress> could = List.of();
        InetSocketAddress is;
        long heard;
        long sent;
        long stamp;
        long learnt;
        byte[] friend;
        byte[] out;
        byte[] in;
    }

    private final DatagramSocket socket;
    private final List<InetSocketAddress> entry;
    private final Keys.Identity me;
    private final UUID self;
    private final Function<UUID, byte[]> keyOf;
    private final boolean loopback;
    private final Map<UUID, Way> ways = new ConcurrentHashMap<>();
    private final AtomicLong stamps = new AtomicLong();
    private volatile InetSocketAddress outside;
    private List<InetSocketAddress> local = List.of();
    private long localAt;
    private long askedAt;

    /** @param loopback also offer this computer's own address, for tests */
    Link(List<InetSocketAddress> entry, Keys.Identity me, UUID self, Function<UUID, byte[]> keyOf, boolean loopback)
            throws SocketException {
        this.socket = new DatagramSocket();
        this.entry = entry;
        this.me = me;
        this.self = self;
        this.keyOf = keyOf;
        this.loopback = loopback;
    }

    /** Hands on what friends send, on a thread of its own. */
    void listen(BiConsumer<UUID, byte[]> arrived) {
        Thread thread = new Thread(() -> {
            byte[] buffer = new byte[2048];
            while (!socket.isClosed()) {
                DatagramPacket packet = new DatagramPacket(buffer, buffer.length);
                try {
                    socket.receive(packet);
                    byte[] bytes = Arrays.copyOf(buffer, packet.getLength());
                    if (bytes.length > 48 && Arrays.equals(bytes, 0, 4, MAGIC, 0, 4)) {
                        direct(bytes, (InetSocketAddress) packet.getSocketAddress(), arrived);
                    } else {
                        seenAs(bytes);
                    }
                } catch (IOException | GeneralSecurityException | RuntimeException e) {
                    // one bad or stray datagram
                }
            }
        }, "rusting-direct");
        thread.setDaemon(true);
        thread.start();
    }

    private void direct(byte[] bytes, InetSocketAddress from, BiConsumer<UUID, byte[]> arrived)
            throws GeneralSecurityException {
        ByteBuffer head = ByteBuffer.wrap(bytes, 4, 16);
        UUID who = new UUID(head.getLong(), head.getLong());
        Way way = way(who);
        if (way == null) {
            return;
        }
        byte[] plain = Keys.open(way.in, Arrays.copyOfRange(bytes, 20, bytes.length));
        if (plain == null || plain.length < 8) {
            return;
        }
        long now = System.currentTimeMillis();
        boolean fresh;
        synchronized (way) {
            long stamp = ByteBuffer.wrap(plain).getLong();
            // an old datagram played back must not move the line elsewhere
            if (stamp <= way.stamp && now - way.heard < LOST) {
                return;
            }
            way.stamp = stamp;
            fresh = way.is == null || now - way.heard >= LOST;
            way.is = from;
            way.heard = now;
            if (fresh) {
                way.sent = 0;
            }
        }
        arrived.accept(who, Arrays.copyOfRange(plain, 8, plain.length));
    }

    /** DHT computers say what address they see us at. */
    private void seenAs(byte[] bytes) throws IOException {
        if (Bencode.decode(bytes) instanceof Map<?, ?> reply && reply.get("ip") instanceof byte[] ip
                && (ip.length == 6 || ip.length == 18)) {
            int port = (ip[ip.length - 2] & 0xff) << 8 | ip[ip.length - 1] & 0xff;
            InetAddress address = InetAddress.getByAddress(Arrays.copyOf(ip, ip.length - 2));
            if (port != 0 && usable(address)) {
                outside = new InetSocketAddress(address, port);
            }
        }
    }

    /** Keeps our idea of our own addresses current. Call now and then. */
    void find() {
        long now = System.currentTimeMillis();
        if (now - askedAt < (outside == null ? 3_000 : 120_000)) {
            return;
        }
        askedAt = now;
        Map<String, Object> args = new TreeMap<>();
        byte[] id = new byte[20];
        new java.security.SecureRandom().nextBytes(id);
        args.put("id", id);
        Map<String, Object> ping = new TreeMap<>();
        ping.put("t", new byte[] {'r', 'l'});
        ping.put("y", "q");
        ping.put("q", "ping");
        ping.put("a", args);
        byte[] bytes = Bencode.encode(ping);
        for (InetSocketAddress node : entry) {
            InetSocketAddress to = node.isUnresolved()
                    ? new InetSocketAddress(node.getHostString(), node.getPort()) : node;
            if (!to.isUnresolved()) {
                send(bytes, to);
            }
        }
    }

    private synchronized List<InetSocketAddress> local() {
        long now = System.currentTimeMillis();
        if (now - localAt > 60_000) {
            localAt = now;
            List<InetSocketAddress> found = new ArrayList<>();
            try {
                for (NetworkInterface card : java.util.Collections.list(NetworkInterface.getNetworkInterfaces())) {
                    if (!card.isUp() || card.isLoopback()) {
                        continue;
                    }
                    for (InetAddress address : java.util.Collections.list(card.getInetAddresses())) {
                        boolean home = address.isSiteLocalAddress();
                        boolean global6 = address instanceof Inet6Address && !address.isLinkLocalAddress()
                                && (address.getAddress()[0] & 0xe0) == 0x20;
                        if ((home || global6) && found.size() < MOST_ADDRESSES - 2) {
                            found.add(new InetSocketAddress(address, socket.getLocalPort()));
                        }
                    }
                }
            } catch (SocketException none) {
                // the outside address may still do
            }
            if (loopback) {
                found.add(new InetSocketAddress(InetAddress.getLoopbackAddress(), socket.getLocalPort()));
            }
            local = found;
        }
        return local;
    }

    /** Our addresses, to be put in a sealed box for a friend. */
    byte[] addresses() {
        List<InetSocketAddress> all = new ArrayList<>();
        InetSocketAddress seen = outside;
        if (seen != null) {
            all.add(seen);
        }
        all.addAll(local());
        ByteBuffer out = ByteBuffer.allocate(160);
        for (InetSocketAddress a : all.subList(0, Math.min(all.size(), MOST_ADDRESSES))) {
            byte[] ip = a.getAddress().getAddress();
            out.put((byte) ip.length).put(ip).putShort((short) a.getPort());
        }
        return Arrays.copyOf(out.array(), out.position());
    }

    /** The addresses a friend put in their box. */
    void learn(UUID friend, byte[] body) {
        Way way = way(friend);
        if (way == null) {
            return;
        }
        List<InetSocketAddress> could = new ArrayList<>();
        ByteBuffer in = ByteBuffer.wrap(body);
        while (in.hasRemaining() && could.size() < MOST_ADDRESSES) {
            int length = in.get();
            if (length != 4 && length != 16 || in.remaining() < length + 2) {
                break;
            }
            byte[] ip = new byte[length];
            in.get(ip);
            int port = in.getShort() & 0xffff;
            try {
                InetAddress address = InetAddress.getByAddress(ip);
                if (port != 0 && usable(address)) {
                    could.add(new InetSocketAddress(address, port));
                }
            } catch (java.net.UnknownHostException impossible) {
                // the length was checked
            }
        }
        synchronized (way) {
            if (!could.equals(way.could)) {
                way.could = could;
                way.learnt = System.currentTimeMillis();
            }
        }
    }

    private boolean usable(InetAddress a) {
        return !(a.isAnyLocalAddress() || a.isMulticastAddress() || a.isLinkLocalAddress()
                || a.isLoopbackAddress() && !loopback);
    }

    boolean up(UUID friend) {
        Way way = ways.get(friend);
        return way != null && way.is != null && System.currentTimeMillis() - way.heard < LOST;
    }

    /** Sends now if the line is up. */
    void push(UUID friend, byte[] box) {
        if (up(friend)) {
            Way way = ways.get(friend);
            way.sent = System.currentTimeMillis();
            transmit(way, way.is, box);
        }
    }

    /**
     * Sends if it is time to: what is waiting every couple of seconds, a
     * greeting now and then to hold the line open, or to every address they
     * gave while there is no line yet.
     */
    void tend(UUID friend, boolean waiting, java.util.function.Supplier<byte[]> box) {
        Way way = way(friend);
        if (way == null) {
            return;
        }
        long now = System.currentTimeMillis();
        if (up(friend)) {
            if (now - way.sent >= (waiting ? 2_000 : 12_000)) {
                push(friend, box.get());
            }
        } else if (!way.could.isEmpty() && now - way.sent >= (now - way.learnt < 60_000 ? 1_000 : 10_000)) {
            way.sent = now;
            byte[] greeting = box.get();
            way.could.forEach(to -> transmit(way, to, greeting));
        }
    }

    private Way way(UUID friend) {
        byte[] key = keyOf.apply(friend);
        if (key == null) {
            return null;
        }
        Way way = ways.computeIfAbsent(friend, id -> new Way());
        synchronized (way) {
            if (!Arrays.equals(way.friend, key)) {
                try {
                    way.out = Keys.channel(me, key, label(self)).seal();
                    way.in = Keys.channel(me, key, label(friend)).seal();
                    way.friend = key.clone();
                } catch (GeneralSecurityException bad) {
                    return null;
                }
            }
        }
        return way;
    }

    private static byte[] label(UUID sender) {
        return Keys.join("direct".getBytes(java.nio.charset.StandardCharsets.US_ASCII),
                sender.toString().getBytes(java.nio.charset.StandardCharsets.US_ASCII));
    }

    private void transmit(Way way, InetSocketAddress to, byte[] box) {
        try {
            long stamp = stamps.updateAndGet(last -> Math.max(System.currentTimeMillis(), last + 1));
            byte[] sealed = Keys.seal(way.out, ByteBuffer.allocate(8 + box.length).putLong(stamp).put(box).array());
            send(ByteBuffer.allocate(20 + sealed.length).put(MAGIC).putLong(self.getMostSignificantBits())
                    .putLong(self.getLeastSignificantBits()).put(sealed).array(), to);
        } catch (GeneralSecurityException e) {
            // cannot happen with a key we derived
        }
    }

    private void send(byte[] bytes, InetSocketAddress to) {
        try {
            socket.send(new DatagramPacket(bytes, bytes.length, to));
        } catch (IOException unreachable) {
            // one of several addresses; another may work
        }
    }

    @Override
    public void close() {
        socket.close();
    }
}
