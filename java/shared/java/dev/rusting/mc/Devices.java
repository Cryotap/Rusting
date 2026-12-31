package dev.rusting.mc;

import net.minecraft.client.Minecraft;

//#if >=26.3
//- import org.lwjgl.sdl.SDLGamepad;
//- import org.lwjgl.sdl.SDLInit;
//- import org.lwjgl.sdl.SDLMouse;
//- import org.lwjgl.sdl.SDLSensor;
//- import org.lwjgl.sdl.SDLStdinc;
//#else
import org.lwjgl.glfw.GLFW;
import org.lwjgl.glfw.GLFWGamepadState;
//#endif

/**
 * Reads the controller through the input library the game already ships: GLFW
 * up to 26.2 and SDL from 26.3, which can also feel the controller turning.
 */
final class Devices {
    static final int A = 0, B = 1, X = 2, Y = 3, LB = 4, RB = 5, BACK = 6, START = 7, LS = 8, RS = 9,
            UP = 10, RIGHT = 11, DOWN = 12, LEFT = 13;

    /** Sticks run -1 to 1 with down and right positive; triggers 0 to 1. */
    static final class State {
        float lx, ly, rx, ry, lt, rt;
        /** radians a second, or zero where there is no gyro */
        float pitch, yaw;
        int buttons;

        boolean held(int button) {
            return (buttons & 1 << button) != 0;
        }
    }

    //#if >=26.3
    //- private static long pad;
    //- private static boolean ready;
    //- private static final java.nio.FloatBuffer GYRO = org.lwjgl.BufferUtils.createFloatBuffer(3);
    //- private static final int[] BUTTONS = {
    //-         SDLGamepad.SDL_GAMEPAD_BUTTON_SOUTH, SDLGamepad.SDL_GAMEPAD_BUTTON_EAST,
    //-         SDLGamepad.SDL_GAMEPAD_BUTTON_WEST, SDLGamepad.SDL_GAMEPAD_BUTTON_NORTH,
    //-         SDLGamepad.SDL_GAMEPAD_BUTTON_LEFT_SHOULDER, SDLGamepad.SDL_GAMEPAD_BUTTON_RIGHT_SHOULDER,
    //-         SDLGamepad.SDL_GAMEPAD_BUTTON_BACK, SDLGamepad.SDL_GAMEPAD_BUTTON_START,
    //-         SDLGamepad.SDL_GAMEPAD_BUTTON_LEFT_STICK, SDLGamepad.SDL_GAMEPAD_BUTTON_RIGHT_STICK,
    //-         SDLGamepad.SDL_GAMEPAD_BUTTON_DPAD_UP, SDLGamepad.SDL_GAMEPAD_BUTTON_DPAD_RIGHT,
    //-         SDLGamepad.SDL_GAMEPAD_BUTTON_DPAD_DOWN, SDLGamepad.SDL_GAMEPAD_BUTTON_DPAD_LEFT};
    //-
    //- static State read() {
    //-     if (!ready) {
    //-         ready = SDLInit.SDL_InitSubSystem(SDLInit.SDL_INIT_GAMEPAD);
    //-         if (!ready) {
    //-             return null;
    //-         }
    //-     }
    //-     SDLGamepad.SDL_UpdateGamepads();
    //-     if (pad != 0 && !SDLGamepad.SDL_GamepadConnected(pad)) {
    //-         SDLGamepad.SDL_CloseGamepad(pad);
    //-         pad = 0;
    //-     }
    //-     if (pad == 0) {
    //-         var ids = SDLGamepad.SDL_GetGamepads();
    //-         if (ids == null) {
    //-             return null;
    //-         }
    //-         if (ids.hasRemaining()) {
    //-             pad = SDLGamepad.SDL_OpenGamepad(ids.get(ids.position()));
    //-         }
    //-         SDLStdinc.SDL_free(ids);
    //-         if (pad == 0) {
    //-             return null;
    //-         }
    //-         SDLGamepad.SDL_SetGamepadSensorEnabled(pad, SDLSensor.SDL_SENSOR_GYRO, true);
    //-     }
    //-     var state = new State();
    //-     state.lx = axis(SDLGamepad.SDL_GAMEPAD_AXIS_LEFTX);
    //-     state.ly = axis(SDLGamepad.SDL_GAMEPAD_AXIS_LEFTY);
    //-     state.rx = axis(SDLGamepad.SDL_GAMEPAD_AXIS_RIGHTX);
    //-     state.ry = axis(SDLGamepad.SDL_GAMEPAD_AXIS_RIGHTY);
    //-     state.lt = axis(SDLGamepad.SDL_GAMEPAD_AXIS_LEFT_TRIGGER);
    //-     state.rt = axis(SDLGamepad.SDL_GAMEPAD_AXIS_RIGHT_TRIGGER);
    //-     for (int i = 0; i < BUTTONS.length; i++) {
    //-         if (SDLGamepad.SDL_GetGamepadButton(pad, BUTTONS[i])) {
    //-             state.buttons |= 1 << i;
    //-         }
    //-     }
    //-     if (SDLGamepad.SDL_GetGamepadSensorData(pad, SDLSensor.SDL_SENSOR_GYRO, GYRO)) {
    //-         state.pitch = GYRO.get(0);
    //-         state.yaw = GYRO.get(1);
    //-     }
    //-     return state;
    //- }
    //-
    //- private static float axis(int which) {
    //-     return SDLGamepad.SDL_GetGamepadAxis(pad, which) / 32767f;
    //- }
    //-
    //- static void pointer(Minecraft mc, double x, double y) {
    //-     SDLMouse.SDL_WarpMouseInWindow(mc.getWindow().handle(), (float) x, (float) y);
    //- }
    //#else
    private static final int[] BUTTONS = {
            GLFW.GLFW_GAMEPAD_BUTTON_A, GLFW.GLFW_GAMEPAD_BUTTON_B, GLFW.GLFW_GAMEPAD_BUTTON_X,
            GLFW.GLFW_GAMEPAD_BUTTON_Y, GLFW.GLFW_GAMEPAD_BUTTON_LEFT_BUMPER,
            GLFW.GLFW_GAMEPAD_BUTTON_RIGHT_BUMPER, GLFW.GLFW_GAMEPAD_BUTTON_BACK,
            GLFW.GLFW_GAMEPAD_BUTTON_START, GLFW.GLFW_GAMEPAD_BUTTON_LEFT_THUMB,
            GLFW.GLFW_GAMEPAD_BUTTON_RIGHT_THUMB, GLFW.GLFW_GAMEPAD_BUTTON_DPAD_UP,
            GLFW.GLFW_GAMEPAD_BUTTON_DPAD_RIGHT, GLFW.GLFW_GAMEPAD_BUTTON_DPAD_DOWN,
            GLFW.GLFW_GAMEPAD_BUTTON_DPAD_LEFT};
    // made once, as it is read many times a second
    private static GLFWGamepadState raw;

    static State read() {
        if (raw == null) {
            raw = GLFWGamepadState.create();
        }
        for (int id = GLFW.GLFW_JOYSTICK_1; id <= GLFW.GLFW_JOYSTICK_LAST; id++) {
            if (!GLFW.glfwJoystickIsGamepad(id) || !GLFW.glfwGetGamepadState(id, raw)) {
                continue;
            }
            var state = new State();
            state.lx = raw.axes(GLFW.GLFW_GAMEPAD_AXIS_LEFT_X);
            state.ly = raw.axes(GLFW.GLFW_GAMEPAD_AXIS_LEFT_Y);
            state.rx = raw.axes(GLFW.GLFW_GAMEPAD_AXIS_RIGHT_X);
            state.ry = raw.axes(GLFW.GLFW_GAMEPAD_AXIS_RIGHT_Y);
            // GLFW rests a trigger at -1
            state.lt = (raw.axes(GLFW.GLFW_GAMEPAD_AXIS_LEFT_TRIGGER) + 1) / 2;
            state.rt = (raw.axes(GLFW.GLFW_GAMEPAD_AXIS_RIGHT_TRIGGER) + 1) / 2;
            for (int i = 0; i < BUTTONS.length; i++) {
                if (raw.buttons(BUTTONS[i]) == GLFW.GLFW_PRESS) {
                    state.buttons |= 1 << i;
                }
            }
            return state;
        }
        return null;
    }

    static void pointer(Minecraft mc, double x, double y) {
        //#if >=1.21.9
        //- GLFW.glfwSetCursorPos(mc.getWindow().handle(), x, y);
        //#else
        GLFW.glfwSetCursorPos(mc.getWindow().getWindow(), x, y);
        //#endif
    }
    //#endif
}
