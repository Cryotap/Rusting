package dev.rusting.p2p;

import java.io.IOException;
import java.math.BigInteger;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.SocketTimeoutException;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.TreeMap;

/**
 * Leaves a small signed note in the BitTorrent DHT and reads it back (BEP 5 and
 * BEP 44). Millions of computers hold it between them, so nobody runs it for us
 * and there is no quota. It blocks, so call it from its own thread.
 */
public final class Dht implements AutoCloseable {
    public static final List<InetSocketAddress> PUBLIC = List.of(
            InetSocketAddress.createUnresolved("router.bittorrent.com", 6881),
            InetSocketAddress.createUnresolved("dht.transmissionbt.com", 6881),
            InetSocketAddress.createUnresolved("dht.libtorrent.org", 25401));

    private record Node(InetSocketAddress address, byte[] token) {
    }

    /** A note that passed its signature check. */
    public record Note(long sequence, byte[] value) {
    }

    private final DatagramSocket socket;
    private final List<InetSocketAddress> entry;
    private final byte[] self = new byte[20];
    /** where each box was found last time, so the next look starts there */
    private final Map<BigInteger, List<InetSocketAddress>> near = new HashMap<>();
    private int transaction;

    public Dht(List<InetSocketAddress> entry) throws IOException {
        this.socket = new DatagramSocket();
        this.entry = entry;
        SecureRandom random = new SecureRandom();
        random.nextBytes(self);
        transaction = random.nextInt(0x10000);
    }

    /** Publishes {@code value}; returns how many computers took it. */
    public int put(Keys.Channel channel, long sequence, byte[] value) throws IOException, GeneralSecurityException {
        byte[] target = target(channel.publicKey());
        Map<Integer, Node> waiting = new HashMap<>();
        byte[] signature = Keys.sign(channel.signer(), signed(sequence, value));
        for (Node node : walk(target, channel.publicKey(), null)) {
            Map<String, Object> args = new TreeMap<>();
            args.put("id", self);
            args.put("k", channel.publicKey());
            args.put("seq", sequence);
            args.put("sig", signature);
            args.put("token", node.token());
            args.put("v", value);
            waiting.put(send(node.address(), "put", args), node);
        }
        int[] stored = {0};
        collect(waiting, (node, reply) -> stored[0]++);
        return stored[0];
    }

    /** The newest note left under {@code publicKey}, or null. */
    public Note get(byte[] publicKey) throws IOException, GeneralSecurityException {
        Note[] best = {null};
        walk(target(publicKey), publicKey, note -> {
            if (best[0] == null || note.sequence() > best[0].sequence()) {
                best[0] = note;
            }
        });
        return best[0];
    }

    private static byte[] target(byte[] publicKey) throws GeneralSecurityException {
        return MessageDigest.getInstance("SHA-1").digest(publicKey);
    }

    private static byte[] signed(long sequence, byte[] value) {
        byte[] head = ("3:seqi" + sequence + "e1:v" + value.length + ":").getBytes(StandardCharsets.US_ASCII);
        return Keys.join(head, value);
    }

    private interface Reply {
        void accept(Node node, Map<?, ?> fields);
    }

    /** Moves towards {@code target}; returns the closest computers that would hold it. */
    private List<Node> walk(byte[] target, byte[] publicKey, java.util.function.Consumer<Note> found)
            throws IOException {
        BigInteger goal = new BigInteger(1, target);
        TreeMap<BigInteger, InetSocketAddress> ahead = new TreeMap<>();
        TreeMap<BigInteger, Node> answered = new TreeMap<>();
        java.util.Set<InetSocketAddress> asked = new java.util.HashSet<>();
        List<InetSocketAddress> next = new ArrayList<>(entry);
        next.addAll(near.getOrDefault(goal, List.of()));
        for (int round = 0; round < 16 && !next.isEmpty(); round++) {
            Map<Integer, Node> waiting = new HashMap<>();
            for (InetSocketAddress address : next) {
                if (asked.add(address)) {
                    Map<String, Object> args = new TreeMap<>();
                    args.put("id", self);
                    args.put("target", target);
                    waiting.put(send(address, "get", args), new Node(address, null));
                }
            }
            collect(waiting, (node, fields) -> {
                if (fields.get("id") instanceof byte[] id && id.length == 20 && fields.get("token") instanceof byte[] token
                        && token.length <= 64) {
                    answered.put(goal.xor(new BigInteger(1, id)), new Node(node.address(), token));
                }
                if (found != null && fields.get("v") instanceof byte[] value && fields.get("seq") instanceof Long sequence
                        && fields.get("sig") instanceof byte[] signature && value.length <= 1000
                        && Keys.verify(publicKey, signed(sequence, value), signature)) {
                    found.accept(new Note(sequence, value));
                }
                if (fields.get("nodes") instanceof byte[] nodes) {
                    for (int i = 0; i + 26 <= nodes.length; i += 26) {
                        try {
                            InetAddress ip = InetAddress.getByAddress(Arrays.copyOfRange(nodes, i + 20, i + 24));
                            int port = (nodes[i + 24] & 0xff) << 8 | nodes[i + 25] & 0xff;
                            // a stranger must not be able to aim us at things on the home network
                            if (port != 0 && (routable(ip) || !routable(node.address().getAddress()))) {
                                ahead.put(goal.xor(new BigInteger(1, Arrays.copyOfRange(nodes, i, i + 20))),
                                        new InetSocketAddress(ip, port));
                            }
                        } catch (java.net.UnknownHostException impossible) {
                            // four bytes always make an address
                        }
                    }
                }
            });
            // done once nothing unasked is closer than the eight nearest that answered
            BigInteger edge = answered.size() < 8 ? null : answered.keySet().stream().skip(7).findFirst().orElse(null);
            next = ahead.entrySet().stream()
                    .filter(e -> !asked.contains(e.getValue()) && (edge == null || e.getKey().compareTo(edge) < 0))
                    .limit(8).map(Map.Entry::getValue).toList();
        }
        List<Node> closest = answered.values().stream().limit(8).toList();
        if (near.size() > 256) {
            near.clear();
        }
        near.put(goal, closest.stream().map(Node::address).toList());
        return closest;
    }

    private static boolean routable(InetAddress ip) {
        return ip != null && !(ip.isAnyLocalAddress() || ip.isLoopbackAddress() || ip.isSiteLocalAddress()
                || ip.isLinkLocalAddress() || ip.isMulticastAddress());
    }

    private int send(InetSocketAddress to, String query, Map<String, Object> args) {
        int id = ++transaction & 0xffff;
        Map<String, Object> message = new TreeMap<>();
        message.put("t", new byte[] {(byte) (id >> 8), (byte) id});
        message.put("y", "q");
        message.put("q", query);
        message.put("a", args);
        byte[] bytes = Bencode.encode(message);
        try {
            InetSocketAddress address = to.isUnresolved() ? new InetSocketAddress(to.getHostString(), to.getPort()) : to;
            if (!address.isUnresolved()) {
                socket.send(new DatagramPacket(bytes, bytes.length, address));
            }
        } catch (IOException unreachable) {
            // one of many; the others will answer
        }
        return id;
    }

    /** Hands over replies as they arrive, for a little over a second. */
    private void collect(Map<Integer, Node> waiting, Reply reply) throws IOException {
        long until = System.nanoTime() + 1_200_000_000L;
        byte[] buffer = new byte[2048];
        int most = waiting.size();
        while (!waiting.isEmpty()) {
            // once nearly all have answered, the stragglers get only a moment more
            if (waiting.size() <= most / 4) {
                until = Math.min(until, System.nanoTime() + 200_000_000L);
            }
            long left = (until - System.nanoTime()) / 1_000_000;
            if (left <= 0) {
                return;
            }
            socket.setSoTimeout((int) left);
            DatagramPacket packet = new DatagramPacket(buffer, buffer.length);
            try {
                socket.receive(packet);
            } catch (SocketTimeoutException quiet) {
                return;
            }
            if (Bencode.decode(Arrays.copyOf(buffer, packet.getLength())) instanceof Map<?, ?> message
                    && message.get("t") instanceof byte[] t && t.length == 2) {
                Integer id = (t[0] & 0xff) << 8 | t[1] & 0xff;
                Node node = waiting.get(id);
                // only from whom we asked
                if (node != null && (node.address().isUnresolved()
                        || node.address().equals(packet.getSocketAddress()))) {
                    waiting.remove(id);
                    if (message.get("r") instanceof Map<?, ?> fields) {
                        reply.accept(new Node((InetSocketAddress) packet.getSocketAddress(), null), fields);
                    }
                }
            }
        }
    }

    @Override
    public void close() {
        socket.close();
    }
}
