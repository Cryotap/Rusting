package dev.rusting.p2p;

import java.nio.ByteBuffer;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.PrivateKey;
import java.security.PublicKey;
import java.security.Signature;
import java.security.spec.X509EncodedKeySpec;
import java.util.List;
import java.util.UUID;
import java.util.function.Supplier;

/**
 * Proof of who sent something, with no server of ours. Mojang gives every
 * account a key pair and signs the public half together with the account id;
 * the game holds both. A message signed with it can only be from that player.
 */
public final class Certificates implements Requests.Papers {
    /** The signed-in player's pair, as the game holds it. */
    public record Own(long expires, byte[] key, byte[] keySignature, PrivateKey secret) {
    }

    private final Supplier<Own> own;
    private final Supplier<List<PublicKey>> mojang;

    public Certificates(Supplier<Own> own, Supplier<List<PublicKey>> mojang) {
        this.own = own;
        this.mojang = mojang;
    }

    @Override
    public Requests.Proof sign(byte[] message) {
        Own mine = own.get();
        if (mine == null || mine.expires() < System.currentTimeMillis()) {
            return null;
        }
        try {
            Signature signature = Signature.getInstance("SHA256withRSA");
            signature.initSign(mine.secret());
            signature.update(message);
            return new Requests.Proof(mine.expires(), mine.key(), mine.keySignature(), signature.sign());
        } catch (GeneralSecurityException e) {
            return null;
        }
    }

    @Override
    public boolean genuine(UUID who, byte[] message, Requests.Proof proof) {
        if (proof.expires() < System.currentTimeMillis()) {
            return false;
        }
        // what Mojang signs: whose key it is, until when, and the key itself
        byte[] certificate = ByteBuffer.allocate(24 + proof.key().length)
                .putLong(who.getMostSignificantBits()).putLong(who.getLeastSignificantBits())
                .putLong(proof.expires()).put(proof.key()).array();
        try {
            boolean certified = false;
            for (PublicKey issuer : mojang.get()) {
                certified |= verifies("SHA1withRSA", issuer, certificate, proof.keySignature());
            }
            PublicKey player = KeyFactory.getInstance("RSA").generatePublic(new X509EncodedKeySpec(proof.key()));
            return certified && verifies("SHA256withRSA", player, message, proof.signature());
        } catch (GeneralSecurityException e) {
            return false;
        }
    }

    private static boolean verifies(String kind, PublicKey key, byte[] message, byte[] given) {
        try {
            Signature signature = Signature.getInstance(kind);
            signature.initVerify(key);
            signature.update(message);
            return signature.verify(given);
        } catch (GeneralSecurityException bad) {
            return false;
        }
    }
}
