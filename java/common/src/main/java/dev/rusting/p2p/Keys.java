package dev.rusting.p2p;

import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.PrivateKey;
import java.security.PublicKey;
import java.security.SecureRandom;
import java.security.Signature;
import java.security.spec.PKCS8EncodedKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.util.Arrays;
import java.util.HexFormat;
import javax.crypto.Cipher;
import javax.crypto.KeyAgreement;
import javax.crypto.Mac;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.SecretKeySpec;

/**
 * Who you are to your friends, using only the cryptography built into Java.
 * Two friends' keys give a secret nobody else can work out, and from it come a
 * place to meet and a way to seal what is left there.
 */
public final class Keys {
    // the fixed front of an encoded public key; the last 32 bytes are the key
    private static final byte[] X25519 = HexFormat.of().parseHex("302a300506032b656e032100");
    private static final byte[] ED25519 = HexFormat.of().parseHex("302a300506032b6570032100");

    /** Your own key pair. Keep {@link #stored} private. */
    public record Identity(PrivateKey secret, byte[] publicKey, byte[] stored) {
    }

    /** The signing pair and sealing key for one direction between two friends. */
    public record Channel(PrivateKey signer, byte[] publicKey, byte[] seal) {
    }

    public static Identity create() throws GeneralSecurityException {
        KeyPair pair = KeyPairGenerator.getInstance("X25519").generateKeyPair();
        byte[] open = raw(pair.getPublic());
        byte[] secret = pair.getPrivate().getEncoded();
        byte[] stored = Arrays.copyOf(open, 32 + secret.length);
        System.arraycopy(secret, 0, stored, 32, secret.length);
        return new Identity(pair.getPrivate(), open, stored);
    }

    public static Identity load(byte[] stored) throws GeneralSecurityException {
        PrivateKey secret = KeyFactory.getInstance("X25519")
                .generatePrivate(new PKCS8EncodedKeySpec(Arrays.copyOfRange(stored, 32, stored.length)));
        return new Identity(secret, Arrays.copyOf(stored, 32), stored.clone());
    }

    /** What {@code from} writes for the other of the pair. Both sides can work it out. */
    public static Channel channel(Identity me, byte[] friend, byte[] from) throws GeneralSecurityException {
        KeyAgreement agreement = KeyAgreement.getInstance("X25519");
        agreement.init(me.secret());
        agreement.doPhase(KeyFactory.getInstance("X25519").generatePublic(new X509EncodedKeySpec(join(X25519, friend))), true);
        byte[] shared = agreement.generateSecret();
        byte[] seed = derive(shared, "rusting sign", from);
        KeyPair pair = signer(seed);
        return new Channel(pair.getPrivate(), raw(pair.getPublic()), derive(shared, "rusting seal", from));
    }

    /**
     * A box anyone who knows {@code owner} can write to, used to ask to be
     * friends. What is put in it proves itself; the box proves nothing.
     */
    public static Channel inbox(byte[] owner, int slot) throws GeneralSecurityException {
        byte[] seed = derive(owner, "rusting inbox", new byte[] {(byte) slot});
        return new Channel(signer(seed).getPrivate(), raw(signer(seed).getPublic()), new byte[0]);
    }

    private static KeyPair signer(byte[] seed) throws GeneralSecurityException {
        // Java has no "key from seed", but generating from a fixed source is the same thing
        KeyPairGenerator generator = KeyPairGenerator.getInstance("Ed25519");
        generator.initialize(255, new SecureRandom() {
            @Override
            public void nextBytes(byte[] out) {
                System.arraycopy(seed, 0, out, 0, out.length);
            }
        });
        return generator.generateKeyPair();
    }

    public static byte[] sign(PrivateKey signer, byte[] message) throws GeneralSecurityException {
        Signature signature = Signature.getInstance("Ed25519");
        signature.initSign(signer);
        signature.update(message);
        return signature.sign();
    }

    public static boolean verify(byte[] publicKey, byte[] message, byte[] given) {
        try {
            PublicKey key = KeyFactory.getInstance("Ed25519").generatePublic(new X509EncodedKeySpec(join(ED25519, publicKey)));
            Signature signature = Signature.getInstance("Ed25519");
            signature.initVerify(key);
            signature.update(message);
            return signature.verify(given);
        } catch (GeneralSecurityException bad) {
            return false;
        }
    }

    public static byte[] seal(byte[] key, byte[] plain) throws GeneralSecurityException {
        byte[] nonce = new byte[12];
        new SecureRandom().nextBytes(nonce);
        return join(nonce, cipher(Cipher.ENCRYPT_MODE, key, nonce).doFinal(plain));
    }

    /** Null if it was not sealed with this key or has been changed. */
    public static byte[] open(byte[] key, byte[] sealed) {
        if (sealed.length < 28) {
            return null;
        }
        try {
            return cipher(Cipher.DECRYPT_MODE, key, Arrays.copyOf(sealed, 12)).doFinal(sealed, 12, sealed.length - 12);
        } catch (GeneralSecurityException bad) {
            return null;
        }
    }

    private static Cipher cipher(int mode, byte[] key, byte[] nonce) throws GeneralSecurityException {
        Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
        cipher.init(mode, new SecretKeySpec(key, "AES"), new GCMParameterSpec(128, nonce));
        return cipher;
    }

    private static byte[] derive(byte[] shared, String label, byte[] from) throws GeneralSecurityException {
        Mac mac = Mac.getInstance("HmacSHA256");
        mac.init(new SecretKeySpec(shared, "HmacSHA256"));
        mac.update(label.getBytes(java.nio.charset.StandardCharsets.US_ASCII));
        return mac.doFinal(from);
    }

    private static byte[] raw(PublicKey key) {
        byte[] encoded = key.getEncoded();
        return Arrays.copyOfRange(encoded, encoded.length - 32, encoded.length);
    }

    static byte[] join(byte[] a, byte[] b) {
        byte[] out = Arrays.copyOf(a, a.length + b.length);
        System.arraycopy(b, 0, out, a.length, b.length);
        return out;
    }
}
