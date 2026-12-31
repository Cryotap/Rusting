package dev.rusting;

import java.util.regex.Pattern;

/**
 * Covers up what would help a stream sniper find you: addresses, server names
 * and lobby codes. Plain Java so it is safe to call from any thread.
 */
public final class Mask {
    /** Set while streaming software is open and the player wants this. */
    public static volatile boolean active;

    private static final Pattern FORMATTING = Pattern.compile("\u00a7.");
    private static final Pattern SECRET = Pattern.compile(
            "\\b(?:\\d{1,3}\\.){3}\\d{1,3}(?::\\d{1,5})?\\b"
                    + "|\\b(?:[A-Za-z0-9-]+\\.)+(?i:com|net|org|gg|io|me|xyz|co|uk|eu|fun|club|host|pro)\\b(?::\\d{1,5})?"
                    + "|\\b(?:[mML]\\d{1,4}[A-Z]{1,3}|(?i:mini|mega|lobby)\\d{1,4}[A-Z]{0,3})\\b"
                    + "|(?i:\\blobby ?#? ?\\d{1,5}\\b)");

    private Mask() {
    }

    /** The text with anything telling replaced, or null if there was nothing to hide. */
    public static String cover(String text) {
        String plain = FORMATTING.matcher(text).replaceAll("");
        var found = SECRET.matcher(plain);
        return found.find() ? found.replaceAll("***") : null;
    }
}
