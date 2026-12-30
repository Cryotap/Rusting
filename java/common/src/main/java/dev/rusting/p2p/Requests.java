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
 * Asking someone to be a friend knowing only their username. Their key is read
 * from their Minecraft skin, which only Mojang and they can change, and the
 * request is left in a box they watch. Before it is shown, the sender's own
 * skin has to carry the key that signed it.
 */
public final class Requests {
    /** How names and keys are looked up; both block, and return null when unknown. */
    public interface Directory {
        Profile byName(String name);

        Profile byId(UUID id);
    }

    /** @param key null if this player has not let others add them */
    public record Profile(UUID id, String name, byte[] key) {
    }

    /** Someone asking to be your friend. */
    public record Incoming(UUID id, String name, byte[] key) {
    }

    private static final int SLOTS = 4;
    private static final int MOST = 8;

    private final Social social;
    private final Messenger messenger;
    private final Directory directory;
    private final Map<UUID, Incoming> incoming = new ConcurrentHashMap<>();
    /** when a box last failed to prove itself; their skin may just not be up yet */
    private final Map<String, Long> refused = new ConcurrentHashMap<>();
    private final List<String> typed = new ArrayList<>();
    private volatile String note = "";
    private long looked;
    private long left;

    public Requests(Social social, Messenger messenger, Directory directory) {
        this.social = social;
        this.messenger = messenger;
        this.directory = directory;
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
    }

    public void accept(UUID id) {
        Incoming asker = incoming.remove(id);
        if (asker != null) {
            social.addFriend(asker.id(), asker.name(), asker.key());
            messenger.accepted(asker.id());
            note = "You and " + asker.name() + " are now friends.";
        }
    }

    public void decline(UUID id) {
        Incoming asker = incoming.remove(id);
        if (asker != null) {
            social.ignore(asker.id());
        }
    }

    public void round(Dht dht, long now) throws IOException, GeneralSecurityException {
        boolean sent = false;
        String name;
        while ((name = nextTyped()) != null) {
            ask(name);
            sent = true;
        }
        if (sent || now - left >= 60) {
            left = now;
            for (Map.Entry<UUID, byte[]> to : social.asked().entrySet()) {
                leave(dht, to.getValue(), now);
            }
        }
        // only those who can be found have anything waiting for them
        if (social.findable() && now - looked >= 20) {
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
        } else if (social.friends().containsKey(them.id())) {
            note = them.name() + " is already your friend.";
        } else if (them.key() == null) {
            note = them.name() + " has not switched on 'Add me by name' yet.";
        } else if (incoming.containsKey(them.id())) {
            accept(them.id());
        } else {
            social.ask(them.id(), them.name(), them.key());
            // they check our skin before showing the request, so it must carry our key
            social.findable(true);
            note = "Request sent to " + them.name() + ". It can take a few minutes.";
        }
    }

    private void leave(Dht dht, byte[] them, long now) throws IOException, GeneralSecurityException {
        ByteBuffer plain = ByteBuffer.allocate(64);
        plain.putLong(social.self().getMostSignificantBits()).putLong(social.self().getLeastSignificantBits()).putLong(now);
        byte[] seal = Keys.channel(social.identity(), them, label(social.publicKey())).seal();
        byte[] sealed = Keys.seal(seal, java.util.Arrays.copyOf(plain.array(), plain.position()));
        int slot = Math.floorMod(social.self().hashCode(), SLOTS);
        dht.put(Keys.inbox(them, slot), System.currentTimeMillis(), Keys.join(social.publicKey(), sealed));
    }

    private void look(Dht dht, long now) throws IOException, GeneralSecurityException {
        for (int slot = 0; slot < SLOTS; slot++) {
            Dht.Note found = dht.get(Keys.inbox(social.publicKey(), slot).publicKey());
            if (found == null || found.value().length < 60) {
                continue;
            }
            byte[] key = java.util.Arrays.copyOf(found.value(), 32);
            byte[] seal = Keys.channel(social.identity(), key, label(key)).seal();
            byte[] plain = Keys.open(seal, java.util.Arrays.copyOfRange(found.value(), 32, found.value().length));
            if (plain == null || plain.length < 24) {
                continue;
            }
            ByteBuffer in = ByteBuffer.wrap(plain);
            UUID id = new UUID(in.getLong(), in.getLong());
            if (Math.abs(now - in.getLong()) > 86_400 || social.friends().containsKey(id) || social.ignored(id)
                    || incoming.containsKey(id) || incoming.size() >= MOST) {
                continue;
            }
            String mark = id + java.util.HexFormat.of().formatHex(key);
            if (now - refused.getOrDefault(mark, 0L) < 300) {
                continue;
            }
            Profile who = directory.byId(id);
            if (who != null && who.key() != null && java.util.Arrays.equals(who.key(), key)) {
                incoming.put(id, new Incoming(id, who.name(), key));
                messenger.requested(who.name());
            } else if (who != null) {
                if (refused.size() > 256) {
                    refused.clear();
                }
                refused.put(mark, now);
            }
        }
    }

    private static byte[] label(byte[] sender) {
        return Keys.join("request".getBytes(StandardCharsets.US_ASCII), sender);
    }
}
