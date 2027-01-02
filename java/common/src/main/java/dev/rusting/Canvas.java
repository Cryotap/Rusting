package dev.rusting;

/** The few things each game version has to know how to do. */
public interface Canvas {
    default void rect(int x, int y, int w, int h, int argb) {}

    default void gradient(int x, int y, int w, int h, int top, int bottom) {}

    default void text(int x, int y, int argb, boolean centered, String text) {}

    /** Draw the worn armour piece, slot 0 being the helmet. */
    default void item(int slot, int x, int y) {}

    default void particle(double x, double y, double z, int rgb, float scale) {}

    default void action(int code) {}

    /** Draw what follows this much larger, as a percentage. */
    default void zoom(int percent) {}

    /** The live player model, inside this box. */
    default void model(int x, int y, int width, int height) {}

    /** Somewhere to type: 1 a message, 2 a username. */
    default void field(int kind, int x, int y, int width) {}

    /** Show the player a web page. */
    default void link(String url) {}

    /** Keeps everything working but draws nothing, for when a menu covers the game. */
    static Canvas hidden(Canvas real) {
        return new Canvas() {
            @Override
            public void particle(double x, double y, double z, int rgb, float scale) {
                real.particle(x, y, z, rgb, scale);
            }

            @Override
            public void action(int code) {
                real.action(code);
            }

            @Override
            public void link(String url) {
                real.link(url);
            }
        };
    }
}
