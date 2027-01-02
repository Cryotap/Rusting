package dev.rusting.mc;

import net.minecraft.client.Minecraft;
//#if <26.3
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.core.component.DataComponents;
import org.lwjgl.glfw.GLFW;
//#endif

import java.nio.file.Files;
import java.nio.file.Path;

/**
 * Tells the phone app about the Rusting menu, through two window attributes only
 * its own windowing library knows. Does nothing anywhere else.
 */
final class Phone {
    private static final boolean HERE = Files.exists(Path.of("/system/bin/linker64"));

    static void menu(boolean open) {
        tell(0x52550001, open ? 1 : 0);
    }

    /**
     * Each tick: whether holding the screen should use the item in hand, and
     * how large the interface is, so the app can find the hotbar.
     */
    static void tick(Minecraft mc) {
        //#if <26.3
        if (HERE) {
            tell(0x52550003, mc.player != null && usable(mc.player) ? 1 : 0);
            tell(0x52550004, (int) mc.getWindow().getGuiScale());
        }
        //#endif
    }

    //#if <26.3
    private static boolean usable(LocalPlayer player) {
        var held = player.getMainHandItem();
        var food = held.get(DataComponents.FOOD);
        if (food != null) {
            return player.canEat(food.canAlwaysEat());
        }
        // drinking, drawing, blocking, throwing, looking and brushing all animate
        return !held.getUseAnimation().name().equals("NONE");
    }
    //#endif

    static void keyboard() {
        tell(0x52550002, 1);
    }

    private static void tell(int attribute, int value) {
        //#if <26.3
        if (HERE) {
            GLFW.glfwSetWindowAttrib(GLFW.glfwGetCurrentContext(), attribute, value);
        }
        //#endif
    }
}
