package dev.rusting.mc;

import net.minecraft.client.Minecraft;
//#if <26.3
import org.lwjgl.glfw.GLFW;
import org.lwjgl.glfw.GLFWVidMode;
//#endif

/**
 * Fills the screen with a window that has no frame. From 26.3 the game's own
 * fullscreen already works that way, so there it is only switched on.
 */
final class Borderless {
    //#if >=26.3
    //- private static boolean done;
//-
    //- static void tick(Minecraft mc, boolean want) {
        //- if (want && !done) {
            //- done = true;
            //- mc.options.fullscreen().set(true);
        //- }
    //- }
    //#else
    private static boolean applied;
    // where the window was, to put it back
    private static final int[] X = new int[1], Y = new int[1], W = new int[1], H = new int[1];

    static void tick(Minecraft mc, boolean want) {
        long window = GLFW.glfwGetCurrentContext();
        if (window == 0) {
            return;
        }
        if (mc.getWindow().isFullscreen()) {
            // F11 has taken over; cover the screen again once it lets go
            applied = false;
        } else if (want && !applied) {
            cover(window);
        } else if (!want && applied) {
            applied = false;
            GLFW.glfwSetWindowAttrib(window, GLFW.GLFW_DECORATED, GLFW.GLFW_TRUE);
            GLFW.glfwSetWindowPos(window, X[0], Y[0]);
            GLFW.glfwSetWindowSize(window, W[0], H[0]);
        }
    }

    private static void cover(long window) {
        var monitors = GLFW.glfwGetMonitors();
        if (monitors == null) {
            return;
        }
        // it may have started minimised, which reports no useful position
        GLFW.glfwRestoreWindow(window);
        GLFW.glfwGetWindowPos(window, X, Y);
        GLFW.glfwGetWindowSize(window, W, H);
        long chosen = GLFW.glfwGetPrimaryMonitor();
        int[] mx = new int[1], my = new int[1];
        for (int i = 0; i < monitors.limit(); i++) {
            GLFWVidMode mode = GLFW.glfwGetVideoMode(monitors.get(i));
            GLFW.glfwGetMonitorPos(monitors.get(i), mx, my);
            int cx = X[0] + W[0] / 2, cy = Y[0] + H[0] / 2;
            if (mode != null && cx >= mx[0] && cx < mx[0] + mode.width() && cy >= my[0] && cy < my[0] + mode.height()) {
                chosen = monitors.get(i);
            }
        }
        GLFWVidMode mode = GLFW.glfwGetVideoMode(chosen);
        if (mode == null) {
            return;
        }
        GLFW.glfwGetMonitorPos(chosen, mx, my);
        // a window exactly the size of the screen is treated as exclusive fullscreen by Windows drivers
        int extra = System.getProperty("os.name").startsWith("Windows") ? 1 : 0;
        GLFW.glfwSetWindowAttrib(window, GLFW.GLFW_DECORATED, GLFW.GLFW_FALSE);
        GLFW.glfwSetWindowPos(window, mx[0], my[0]);
        GLFW.glfwSetWindowSize(window, mode.width(), mode.height() + extra);
        GLFW.glfwShowWindow(window);
        GLFW.glfwFocusWindow(window);
        applied = true;
    }
    //#endif
}
