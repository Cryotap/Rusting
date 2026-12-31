package dev.rusting.p2p;

import java.io.IOException;
import java.net.InetSocketAddress;
import java.nio.ByteBuffer;
import java.security.GeneralSecurityException;
import java.security.MessageDigest;
import java.security.SecureRandom;
import java.util.List;

/**
 * The "still here" mark behind the launcher's player count. With no server to
 * ask, each running game writes the time into one of a few shared boxes on the
 * DHT, and the launcher counts how many are fresh. A mark says nothing about
 * who left it.
 */
public final class Beacon {
    /** The launcher reads the same boxes: crates/launcher/src/online.keys. */
    public static final int SLOTS = 64;
    private static final byte[] BOXES = "rusting online".getBytes(java.nio.charset.StandardCharsets.US_ASCII);
    private static final long EVERY_MILLIS = 5 * 60_000;

    private Beacon() {
    }

    public static void start(List<InetSocketAddress> entry) {
        // a new box each session, so marks cannot be followed from one day to the next
        int slot = new SecureRandom().nextInt(SLOTS);
        Thread thread = new Thread(() -> {
            try (Dht dht = new Dht(entry)) {
                Thread.sleep(15_000);
                while (true) {
                    try {
                        mark(dht, slot, System.currentTimeMillis());
                        Thread.sleep(EVERY_MILLIS);
                    } catch (IOException offline) {
                        Thread.sleep(60_000);
                    }
                }
            } catch (IOException | GeneralSecurityException | InterruptedException stop) {
                // only a number on a screen; the game carries on without it
            }
        }, "rusting-count");
        thread.setDaemon(true);
        thread.start();
    }

    static int mark(Dht dht, int slot, long millis) throws IOException, GeneralSecurityException {
        byte[] time = ByteBuffer.allocate(8).putLong(millis / 1000).array();
        return dht.put(Keys.inbox(BOXES, slot), millis, time);
    }

    /** Where each box is found on the DHT, one after another. */
    public static byte[] targets() throws GeneralSecurityException {
        ByteBuffer out = ByteBuffer.allocate(SLOTS * 20);
        for (int slot = 0; slot < SLOTS; slot++) {
            out.put(MessageDigest.getInstance("SHA-1").digest(Keys.inbox(BOXES, slot).publicKey()));
        }
        return out.array();
    }
}
