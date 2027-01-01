package dev.rusting.screen;

/** The first thing Java draws on a phone: a slow change of colour. */
public final class Screen {
    private Screen() {}

    private static native boolean frame(float red, float green, float blue);

    public static void main(String[] args) {
        System.load(args[0]);
        long start = System.nanoTime();
        float seconds = 0;
        while (frame(wave(seconds, 0.55f, 0.3f), wave(seconds, 0.3f, 0.15f), wave(seconds, 0.2f, 0.1f))) {
            seconds = (System.nanoTime() - start) / 1e9f;
        }
    }

    private static float wave(float seconds, float middle, float swing) {
        return middle + swing * (float) Math.sin(seconds * 1.5f);
    }
}
