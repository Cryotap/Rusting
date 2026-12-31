package dev.rusting;

import java.io.IOException;
import java.io.InputStream;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.Arrays;
import java.util.Locale;

/** Loads the Rust core and owns the two buffers it talks through. */
final class Bridge {
    static final int INIT = 0, HUD = 1, TICK = 2, MENU = 3, CLICK = 4, OPEN = 5, PEERS = 6, FLUSH = 8, INFO = 9, AUTH = 10, SHADERS = 11, SHOP = 12, BEHAVE = 13, CHAT_IN = 14, CHAT_OUT = 15, MODEL = 16, SKIN = 17, HOST = 18, ADMIT = 19, UNHOST = 20, FRIENDS = 21, MESSAGES = 22, SHARED = 23, SCROLL = 24, MAP = 25, SCHEMATIC = 26, JOINED = 27, TRANSLATED = 28;

    final ByteBuffer in = direct(32 * 1024);
    final ByteBuffer out = direct(1024 * 1024);

    private static ByteBuffer direct(int size) {
        return ByteBuffer.allocateDirect(size).order(ByteOrder.LITTLE_ENDIAN);
    }

    static native int call(int op, ByteBuffer in, int length, ByteBuffer out);

    /** Sends whatever was put into {@link #in}; returns the reply, or an empty buffer on failure. */
    ByteBuffer send(int op) {
        int length = call(op, in, in.position(), out);
        in.clear();
        out.clear();
        out.limit(Math.max(length, 0));
        return out;
    }

    void putString(String s) {
        byte[] bytes = s.getBytes(java.nio.charset.StandardCharsets.UTF_8);
        in.putShort((short) bytes.length).put(bytes);
    }

    static void load(Path gameDir) throws IOException {
        String os = System.getProperty("os.name").toLowerCase(Locale.ROOT);
        String arch = System.getProperty("os.arch").equals("aarch64") ? "aarch64" : "x86_64";
        // Android launchers such as Zalith report "Linux" but cannot load desktop libraries
        boolean android = Files.exists(Path.of("/system/bin/linker64"));
        String family = android ? "android" : os.contains("win") ? "windows" : os.contains("mac") ? "macos" : "linux";
        String file = System.mapLibraryName("rusting_core");
        String resource = "/natives/" + family + "-" + arch + "/" + file;

        byte[] library;
        try (InputStream stream = Bridge.class.getResourceAsStream(resource)) {
            if (stream == null) {
                throw new IOException("this build has no native library for " + family + "-" + arch);
            }
            library = stream.readAllBytes();
        }
        // shared storage on Android refuses to run code; the app's own cache does not
        Path home = android ? Path.of(System.getProperty("java.io.tmpdir")) : gameDir;
        Path target = home.resolve("rusting-natives").resolve(file);
        // never load a file that differs from the one inside our own jar
        if (!Files.exists(target) || !Arrays.equals(Files.readAllBytes(target), library)) {
            Files.createDirectories(target.getParent());
            Files.write(target, library);
        }
        System.load(target.toAbsolutePath().toString());
    }
}
