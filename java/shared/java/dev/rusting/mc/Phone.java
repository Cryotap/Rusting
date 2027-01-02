package dev.rusting.mc;

//#if <26.3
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
