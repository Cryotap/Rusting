package dev.rusting.p2p;

import java.io.IOException;
import java.net.InetAddress;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;

/**
 * "My world is open, and here is where." Each friend gets their own sealed copy,
 * so only the people you pick can see that you are playing or where from.
 */
public final class Presence {
    /** A note older than this counts as offline. */
    public static final long STALE_SECONDS = 180;

    public record World(String name, String version, InetAddress address, int port) {
    }

    /** Tells {@code friend} about {@code world}, or that it has closed when null. */
    public static int announce(Dht dht, Keys.Identity me, byte[] friend, World world, long now)
            throws IOException, GeneralSecurityException {
        Keys.Channel channel = Keys.channel(me, friend, me.publicKey());
        ByteBuffer plain = ByteBuffer.allocate(256).putLong(now);
        if (world != null) {
            byte[] address = world.address().getAddress();
            plain.put((byte) address.length).put(address).putShort((short) world.port());
            put(plain, world.version(), 12);
            put(plain, world.name(), 48);
        } else {
            plain.put((byte) 0);
        }
        byte[] bytes = java.util.Arrays.copyOf(plain.array(), plain.position());
        return dht.put(channel, now, Keys.seal(channel.seal(), bytes));
    }

    /** The world {@code friend} has open for you, or null. */
    public static World look(Dht dht, Keys.Identity me, byte[] friend, long now)
            throws IOException, GeneralSecurityException {
        Keys.Channel channel = Keys.channel(me, friend, friend);
        Dht.Note note = dht.get(channel.publicKey());
        byte[] plain = note == null ? null : Keys.open(channel.seal(), note.value());
        if (plain == null) {
            return null;
        }
        try {
            ByteBuffer in = ByteBuffer.wrap(plain);
            // also refuses an old note that someone has put back
            if (Math.abs(now - in.getLong()) > STALE_SECONDS) {
                return null;
            }
            byte[] address = new byte[in.get()];
            if (address.length == 0) {
                return null;
            }
            in.get(address);
            int port = in.getShort() & 0xffff;
            String version = take(in);
            InetAddress ip = InetAddress.getByAddress(address);
            // addresses that could only point back at you, or at everyone, are no world
            if (port == 0 || ip.isAnyLocalAddress() || ip.isLoopbackAddress() || ip.isMulticastAddress()) {
                return null;
            }
            return new World(take(in), version, ip, port);
        } catch (RuntimeException broken) {
            return null;
        }
    }

    private static void put(ByteBuffer out, String text, int longest) {
        String cut = text.length() > longest ? text.substring(0, longest) : text;
        byte[] bytes = cut.getBytes(StandardCharsets.UTF_8);
        out.put((byte) bytes.length).put(bytes);
    }

    private static String take(ByteBuffer in) {
        byte[] bytes = new byte[in.get() & 0xff];
        in.get(bytes);
        // shown on screen, so no control or colour codes from the other end
        return new String(bytes, StandardCharsets.UTF_8).replaceAll("[\\p{Cntrl}\u00a7]", "");
    }
}
