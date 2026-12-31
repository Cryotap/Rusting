package dev.rusting;

import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.util.UUID;

/**
 * The friends-only lock on a world you have invited people to. It has its own
 * buffers because the game asks about new players from the server thread.
 */
public final class Hosting {
    private static final Bridge bridge = new Bridge();
    private static boolean locked;
    private static boolean watching;
    private static String host = "";
    /** When set, the only friends who may come in. */
    private static java.util.Set<UUID> only;

    /** A message for the player, and the invite to copy if there is one. */
    public record Reply(String note, String code) {
    }

    /** False until the game has asked at least once, which proves the lock is in place. */
    public static synchronized boolean watching() {
        return watching;
    }

    public static synchronized boolean admits(UUID player) {
        watching = true;
        if (!locked) {
            return true;
        }
        if (only != null && !only.contains(player) && !player.toString().equals(host)) {
            return false;
        }
        bridge.putString(host);
        bridge.putString(player.toString());
        // inviting is refused unless Mojang is checking accounts
        bridge.in.put((byte) 1);
        ByteBuffer r = bridge.send(Bridge.ADMIT);
        return r.hasRemaining() && r.get() != 0;
    }

    /** Locks the world to friends and works out the invite. */
    public static synchronized Reply invite(String version, UUID own, int port, boolean internet) {
        locked = true;
        host = own.toString();
        bridge.in.put((byte) 1);
        bridge.putString(version);
        bridge.putString(host);
        bridge.in.putInt(port).put((byte) (internet ? 1 : 0));
        return read(bridge.send(Bridge.HOST));
    }

    /** Picks up what the router said, once it has answered. */
    public static synchronized Reply poll() {
        if (!locked) {
            return new Reply("", "");
        }
        bridge.in.put((byte) 0);
        return read(bridge.send(Bridge.HOST));
    }

    /** Narrows the lock to the friends who have not been switched off. */
    public static synchronized void only(java.util.Set<UUID> allowed) {
        only = allowed;
    }

    /** Stop taking people in: shut the router port but keep the door locked. */
    public static synchronized void shut() {
        if (locked) {
            only = java.util.Set.of();
            bridge.send(Bridge.UNHOST);
        }
    }

    /** The world has closed: lift the lock and close the router port. */
    public static synchronized void close() {
        if (locked) {
            locked = false;
            only = null;
            bridge.send(Bridge.UNHOST);
        }
    }

    private static Reply read(ByteBuffer r) {
        return r.hasRemaining() ? new Reply(string(r), string(r)) : new Reply("", "");
    }

    private static String string(ByteBuffer r) {
        byte[] bytes = new byte[r.getShort()];
        r.get(bytes);
        return new String(bytes, StandardCharsets.UTF_8);
    }
}
