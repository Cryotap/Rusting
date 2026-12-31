package dev.rusting;

/** The arithmetic of a controller's sticks, kept apart from any game version. */
public final class Pad {
    private Pad() {
    }

    /**
     * A stick with its resting drift taken off and a round dead zone applied,
     * stretched so that it still starts at nothing and ends at full.
     */
    public static float[] stick(float x, float y, float restX, float restY, float dead) {
        x -= restX;
        y -= restY;
        float far = (float) Math.hypot(x, y);
        if (far <= dead) {
            return new float[] {0, 0};
        }
        float scale = Math.min(1, (far - dead) / (1 - dead)) / far;
        return new float[] {x * scale, y * scale};
    }

    /** Which slice of a wheel a stick points at, 0 at the top and going clockwise, or -1 at rest. */
    public static int slice(float x, float y, int slices) {
        if (Math.hypot(x, y) < 0.5) {
            return -1;
        }
        double turn = Math.atan2(x, -y) / (2 * Math.PI);
        return (int) Math.floorMod(Math.round(turn * slices), (long) slices);
    }
}
