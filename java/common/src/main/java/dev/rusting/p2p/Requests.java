package dev.rusting.p2p;

import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.util.ArrayList;
import java.util.List;
import java.util.Map;
import java.util.UUID;
import java.util.concurrent.ConcurrentHashMap;

/**
 * Asking someone to be a friend knowing only their username. The request is
 * left in a box named after their account id, carrying our friend key and
 * signed with our Mojang certificate; saying yes sends the same thing back.
 */
public final class Requests {
    /** Looking players up; blocks, and returns null when unknown. */
    public interface Directory {
        Profile byName(String name);

        Profile byId(UUID id);
    }

    public record Profile(UUID id, String name) {
    }

    /** A signature, with the certificate that says whose it is. */
    public record Proof(long expires, byte[] key, byte[] keySignature, byte[] signature) {
    }

    public interface Papers {
        /** Null if this account's certificate cannot be had. */
        Proof sign(byte[] message);

        boolean genuine(UUID who, byte[] message, Proof proof);
    }

    /** Someone asking to be your friend. */
    public record Incoming(UUID id, String name, byte[] key) {
    }

    private static final int ASK = 1, YES = 2;
    private static final int SLOTS = 4;
    private static final int MOST = 8;
    private static final long DAY = 86_400;

    private final Social social;
    private final Messenger messenger;
    private final Directory directory;
    private final Papers papers;
    private final Map<UUID, Incoming> incoming = new ConcurrentHashMap<>();
    /** when a box last failed to prove itself */
    private final Map<UUID, Long> refused = new ConcurrentHashMap<>();
    private final List<String> typed = new ArrayList<>();
    private final Object wake = new Object();
    private volatile String note = "";
    private volatile long watchedUntil;
    private volatile boolean owed;
    private long looked;
    private long left;

    public Requests(Social social, Messenger messenger, Directory directory, Papers papers) {
        this.social = social;
        this.messenger = messenger;
        this.directory = directory;
        this.papers = papers;
    }

    public String note() {
        return note;
    }

    public List<Incoming> incoming() {
        return incoming.values().stream()
                .sorted(java.util.Comparator.comparing(Incoming::name)).limit(MOST).toList();
    }

    /** Asks the player called {@code name}; the answer appears in {@link #note}. */
    public void add(String name) {
        String wanted = name.strip();
        if (!wanted.matches("\\w{1,16}")) {
            note = "That is not a Minecraft username.";
            return;
        }
        note = "Looking for " + wanted + "...";
        synchronized (typed) {
            typed.add(wanted);
        }
        nudge();
    }

    public void accept(UUID id) {
        Incoming asker = incoming.remove(id);
        if (asker != null) {
            befriend(asker);
            note = "You and " + asker.name() + " are now friends.";
        }
    }

    public void decline(UUID id) {
        Incoming asker = incoming.remove(id);
        if (asker != null) {
            social.ignore(asker.id());
        }
    }

    /** Called while a page listing requests is on screen, to look more often. */
    public void watch() {
        watchedUntil = System.currentTimeMillis() + 3_000;
    }

    public void start(List<java.net.InetSocketAddress> entry) {
        Thread thread = new Thread(() -> {
            while (true) {
                try (Dht dht = new Dht(entry)) {
                    while (true) {
                        round(dht, System.currentTimeMillis() / 1000);
                        synchronized (wake) {
                            wake.wait(2_000);
                        }
                    }
                } catch (InterruptedException stop) {
                    return;
                } catch (IOException | GeneralSecurityException | RuntimeException e) {
                    try {
                        Thread.sleep(10_000);
                    } catch (InterruptedException stop) {
                        return;
                    }
                }
            }
        }, "rusting-requests");
        thread.setDaemon(true);
        thread.start();
    }

    public void round(Dht dht, long now) throws IOException, GeneralSecurityException {
        String name;
        while ((name = nextTyped()) != null) {
            ask(name);
        }
        if (owed || now - left >= 60) {
            owed = false;
            left = now;
            for (UUID to : social.asked().keySet()) {
                leave(dht, to, ASK, now);
            }
            for (Map.Entry<UUID, Long> to : social.answers().entrySet()) {
                if (now - to.getValue() < DAY) {
                    leave(dht, to.getKey(), YES, now);
                }
            }
        }
        if (now - looked >= (System.currentTimeMillis() < watchedUntil ? 6 : 20)) {
            looked = now;
            look(dht, now);
        }
    }

    private String nextTyped() {
        synchronized (typed) {
            return typed.isEmpty() ? null : typed.remove(0);
        }
    }

    private void ask(String name) {
        Profile them = directory.byName(name);
        if (them == null) {
            note = "No player called " + name + " was found.";
        } else if (them.id().equals(social.self())) {
            note = "That is you.";
        } else if (social.friends().containsKey(them.id()) && social.keys().containsKey(them.id())) {
            note = them.name() + " is already your friend.";
        } else if (incoming.containsKey(them.id())) {
            accept(them.id());
        } else if (papers.sign(new byte[1]) == null) {
            note = "Your account's certificate could not be read. Restart the game signed in and try again.";
        } else {
            social.ask(them.id(), them.name());
            owed = true;
            note = "Request sent to " + them.name() + ". They see it when they are next playing.";
        }
    }

    private void befriend(Incoming who) {
        social.addFriend(who.id(), who.name(), who.key());
        social.answer(who.id(), System.currentTimeMillis() / 1000);
        owed = true;
        nudge();
    }

    private static byte[] statement(int kind, UUID from, UUID to, byte[] friendKey, long time) {
        byte[] context = "rusting-friend-v1".getBytes(StandardCharsets.US_ASCII);
        return ByteBuffer.allocate(context.length + 73).put(context).put((byte) kind)
                .putLong(from.getMostSignificantBits()).putLong(from.getLeastSignificantBits())
                .putLong(to.getMostSignificantBits()).putLong(to.getLeastSignificantBits())
                .put(friendKey).putLong(time).array();
    }

    private static byte[] box(UUID owner) {
        return ByteBuffer.allocate(16).putLong(owner.getMostSignificantBits())
                .putLong(owner.getLeastSignificantBits()).array();
    }

    /** Too big for one note, so who and what go in one and the signature in another. */
    private void leave(Dht dht, UUID to, int kind, long now) throws IOException, GeneralSecurityException {
        Proof proof = papers.sign(statement(kind, social.self(), to, social.publicKey(), now));
        if (proof == null) {
            return;
        }
        ByteBuffer who = ByteBuffer.allocate(1000);
        who.put((byte) kind).putLong(social.self().getMostSignificantBits())
                .putLong(social.self().getLeastSignificantBits()).put(social.publicKey()).putLong(now)
                .putLong(proof.expires()).putShort((short) proof.key().length).put(proof.key())
                .putShort((short) proof.keySignature().length).put(proof.keySignature());
        ByteBuffer signed = ByteBuffer.allocate(600);
        signed.putLong(now).putShort((short) proof.signature().length).put(proof.signature());
        int slot = Math.floorMod(social.self().hashCode(), SLOTS);
        dht.put(Keys.inbox(box(to), slot), System.currentTimeMillis(), java.util.Arrays.copyOf(who.array(), who.position()));
        dht.put(Keys.inbox(box(to), slot + SLOTS), System.currentTimeMillis(),
                java.util.Arrays.copyOf(signed.array(), signed.position()));
    }

    private void look(Dht dht, long now) throws IOException, GeneralSecurityException {
        for (int slot = 0; slot < SLOTS; slot++) {
            Dht.Note found = dht.get(Keys.inbox(box(social.self()), slot).publicKey());
            if (found == null) {
                continue;
            }
            try {
                read(dht, slot, ByteBuffer.wrap(found.value()), now);
            } catch (java.nio.BufferUnderflowException broken) {
                // anyone can write here
            }
        }
    }

    private void read(Dht dht, int slot, ByteBuffer in, long now) throws IOException, GeneralSecurityException {
        int kind = in.get();
        UUID from = new UUID(in.getLong(), in.getLong());
        byte[] friendKey = take(in, 32);
        long time = in.getLong();
        if (from.equals(social.self()) || Math.abs(now - time) > DAY || now - refused.getOrDefault(from, 0L) < 30) {
            return;
        }
        boolean friend = social.friends().containsKey(from) && social.keys().containsKey(from);
        boolean wanted = kind == ASK ? !friend && !social.ignored(from) && !incoming.containsKey(from)
                && incoming.size() < MOST : kind == YES && social.asked().containsKey(from);
        if (!wanted) {
            return;
        }
        long expires = in.getLong();
        byte[] key = take(in, in.getShort() & 0xffff);
        byte[] keySignature = take(in, in.getShort() & 0xffff);
        Dht.Note rest = dht.get(Keys.inbox(box(social.self()), slot + SLOTS).publicKey());
        if (rest == null) {
            return;
        }
        ByteBuffer signed = ByteBuffer.wrap(rest.value());
        if (signed.getLong() != time) {
            return;
        }
        Proof proof = new Proof(expires, key, keySignature, take(signed, signed.getShort() & 0xffff));
        Profile who = papers.genuine(from, statement(kind, from, social.self(), friendKey, time), proof)
                ? directory.byId(from) : null;
        if (who == null) {
            refused.put(from, now);
        } else if (kind == YES) {
            social.addFriend(from, who.name(), friendKey);
            note = who.name() + " accepted your request.";
            messenger.announce(note);
        } else if (social.asked().containsKey(from)) {
            // we had each asked the other
            befriend(new Incoming(from, who.name(), friendKey));
        } else {
            incoming.put(from, new Incoming(from, who.name(), friendKey));
            messenger.announce(who.name() + " wants to be friends");
        }
    }

    private static byte[] take(ByteBuffer in, int length) {
        if (length > in.remaining()) {
            throw new java.nio.BufferUnderflowException();
        }
        byte[] out = new byte[length];
        in.get(out);
        return out;
    }

    private void nudge() {
        synchronized (wake) {
            wake.notifyAll();
        }
    }
}
