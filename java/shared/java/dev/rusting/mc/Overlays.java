package dev.rusting.mc;

import net.minecraft.client.Minecraft;

/** Whether one of our pages is up, so nothing else should be drawn over it. */
public final class Overlays {
    private Overlays() {}

    public static boolean covered(Minecraft mc) {
        //#if >=26.2
        //- return mc.gui.screen() instanceof RustingScreen;
        //#else
        return mc.screen instanceof RustingScreen;
        //#endif
    }
}
