package dev.rusting.mc;

import com.mojang.blaze3d.platform.InputConstants;
import dev.rusting.Canvas;
import dev.rusting.Client;
import dev.rusting.Pad;
import dev.rusting.mixin.KeyClickAccessor;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
//#if >=1.21.9
//- import net.minecraft.client.input.MouseButtonEvent;
//- import net.minecraft.client.input.MouseButtonInfo;
//#endif
import java.util.HashSet;
import java.util.Set;

/**
 * Plays the game from a controller by pressing the same keys and moving the
 * same pointer a keyboard and mouse would. It adds nothing they cannot do.
 */
final class Gamepad {
    private static final String[] WHEEL = {"Rusting menu", "View", "Swap hands", "Chat", "Advancements",
            "Pick block", "Calibrate", "Drop stack"};

    private static final Set<KeyMapping> held = new HashSet<>();
    private static float restLx, restLy, restRx, restRy;
    private static boolean calibrated;
    private static int before;
    private static boolean attacking, using;
    private static int slice = -1;
    private static boolean wheel;
    private static double pointerX, pointerY;
    private static boolean pointing;
    private static long lastFrame;

    static void register(Client client) {
        ClientTickEvents.START_CLIENT_TICK.register(mc -> {
            var pad = client.controller() ? read() : null;
            if (pad == null) {
                releaseAll();
                calibrated = false;
                wheel = false;
                before = 0;
                return;
            }
            if (!calibrated) {
                calibrate(pad);
            }
            int pressed = pad.buttons & ~before;
            var screen = screen(mc);
            if (screen != null) {
                releaseAll();
                wheel = false;
                menus(mc, client, screen, pad, pressed);
            } else if (mc.player != null) {
                pointing = false;
                play(mc, client, pad, pressed);
            }
            before = pad.buttons;
        });
    }

    // some launchers ship a cut-down input library; better no controller than a crash
    private static boolean broken;

    private static Devices.State read() {
        if (!broken) {
            try {
                return Devices.read();
            } catch (LinkageError | RuntimeException missing) {
                broken = true;
            }
        }
        return null;
    }

    /** The resting position of each stick, ignoring one that is plainly being pushed. */
    private static void calibrate(Devices.State pad) {
        restLx = rest(pad.lx);
        restLy = rest(pad.ly);
        restRx = rest(pad.rx);
        restRy = rest(pad.ry);
        calibrated = true;
    }

    private static float rest(float value) {
        return Math.abs(value) < 0.3f ? value : 0;
    }

    private static Screen screen(Minecraft mc) {
        //#if >=26.2
        //- return mc.gui.screen();
        //#else
        return mc.screen;
        //#endif
    }

    private static void show(Minecraft mc, Screen screen) {
        //#if >=26.2
        //- mc.gui.setScreen(screen);
        //#else
        mc.setScreen(screen);
        //#endif
    }

    private static void play(Minecraft mc, Client client, Devices.State pad, int pressed) {
        var o = mc.options;
        float dead = client.padDeadZone();
        var move = Pad.stick(pad.lx, pad.ly, restLx, restLy, dead);
        set(o.keyUp, move[1] < -0.35f);
        set(o.keyDown, move[1] > 0.35f);
        set(o.keyLeft, move[0] < -0.35f);
        set(o.keyRight, move[0] > 0.35f);

        set(o.keyJump, pad.held(Devices.A));
        set(o.keyShift, pad.held(Devices.B));
        set(o.keySprint, pad.held(Devices.LS));
        set(o.keyPlayerList, pad.held(Devices.UP));
        set(RustingMod.zoomKey, pad.held(Devices.RS));
        // a little give between pressing and letting go, so a trigger does not flutter
        attacking = pad.rt > (attacking ? 0.25f : 0.45f);
        using = pad.lt > (using ? 0.25f : 0.45f);
        set(o.keyAttack, attacking);
        set(o.keyUse, using);

        if ((pressed & 1 << Devices.Y) != 0) {
            tap(o.keyInventory);
        }
        if ((pressed & 1 << Devices.X) != 0) {
            tap(o.keySwapOffhand);
        }
        if ((pressed & 1 << Devices.DOWN) != 0) {
            tap(o.keyDrop);
        }
        if ((pressed & 1 << Devices.LEFT) != 0) {
            tap(o.keyChat);
        }
        if ((pressed & 1 << Devices.RIGHT) != 0) {
            tap(o.keyPickItem);
        }
        if ((pressed & 1 << Devices.LB) != 0) {
            hotbar(mc, -1);
        }
        if ((pressed & 1 << Devices.RB) != 0) {
            hotbar(mc, 1);
        }
        if ((pressed & 1 << Devices.START) != 0) {
            show(mc, new PauseScreen(true));
        }

        // hold back, point a stick, let go
        if (pad.held(Devices.BACK)) {
            if (!wheel) {
                wheel = true;
                slice = -1;
            }
            int now = Pad.slice(pad.rx - restRx, pad.ry - restRy, WHEEL.length);
            if (now >= 0) {
                slice = now;
            }
        } else if (wheel) {
            wheel = false;
            pick(mc, pad, slice);
        }
    }

    private static void pick(Minecraft mc, Devices.State pad, int choice) {
        var o = mc.options;
        switch (choice) {
            case 0 -> show(mc, new RustingScreen(null));
            case 1 -> tap(o.keyTogglePerspective);
            case 2 -> tap(o.keySwapOffhand);
            case 3 -> tap(o.keyChat);
            case 4 -> tap(o.keyAdvancements);
            case 5 -> tap(o.keyPickItem);
            case 6 -> calibrate(pad);
            case 7 -> {
                // the whole stack, which the game does when control is held
                for (int i = 0; i < 64; i++) {
                    tap(o.keyDrop);
                }
            }
            default -> {
            }
        }
    }

    private static void hotbar(Minecraft mc, int by) {
        var inventory = mc.player.getInventory();
        //#if >=1.21.5
        //- inventory.setSelectedSlot(Math.floorMod(inventory.getSelectedSlot() + by, 9));
        //#else
        inventory.selected = Math.floorMod(inventory.selected + by, 9);
        //#endif
    }

    /** Only keys we pressed are ever let go, so the keyboard carries on working. */
    private static void set(KeyMapping key, boolean down) {
        if (down && held.add(key)) {
            key.setDown(true);
            tap(key);
        } else if (!down && held.remove(key)) {
            key.setDown(false);
        }
    }

    private static void tap(KeyMapping key) {
        var clicks = (KeyClickAccessor) key;
        clicks.rusting$setClicks(clicks.rusting$clicks() + 1);
    }

    private static void releaseAll() {
        held.forEach(key -> key.setDown(false));
        held.clear();
        attacking = using = false;
    }

    /** In a menu the left stick is the mouse: A and X click, B closes. */
    private static void menus(Minecraft mc, Client client, Screen screen, Devices.State pad, int pressed) {
        var window = mc.getWindow();
        var move = Pad.stick(pad.lx, pad.ly, restLx, restLy, client.padDeadZone());
        boolean moved = move[0] != 0 || move[1] != 0;
        boolean clicked = (pressed & (1 << Devices.A | 1 << Devices.X)) != 0;
        if (moved || clicked) {
            if (!pointing) {
                // starts from the middle of the window
                pointerX = window.getScreenWidth() / 2.0;
                pointerY = window.getScreenHeight() / 2.0;
                pointing = true;
            }
            // squared, for fine control near the middle
            double pace = window.getScreenWidth() / 45.0;
            pointerX = Math.clamp(pointerX + move[0] * Math.abs(move[0]) * pace, 0, window.getScreenWidth() - 1);
            pointerY = Math.clamp(pointerY + move[1] * Math.abs(move[1]) * pace, 0, window.getScreenHeight() - 1);
            Devices.pointer(mc, pointerX, pointerY);
        }
        if (clicked) {
            double x = pointerX * window.getGuiScaledWidth() / window.getScreenWidth();
            double y = pointerY * window.getGuiScaledHeight() / window.getScreenHeight();
            click(screen, x, y, (pressed & 1 << Devices.A) != 0
                    ? InputConstants.MOUSE_BUTTON_LEFT : InputConstants.MOUSE_BUTTON_RIGHT);
        } else if ((pressed & (1 << Devices.B | 1 << Devices.START)) != 0) {
            screen.onClose();
        }
    }

    private static void click(Screen screen, double x, double y, int button) {
        //#if >=1.21.9
        //- var event = new MouseButtonEvent(x, y, new MouseButtonInfo(button, 0));
        //- screen.mouseClicked(event, false);
        //- screen.mouseReleased(event);
        //#else
        screen.mouseClicked(x, y, button);
        screen.mouseReleased(x, y, button);
        //#endif
    }

    /** Every frame: turns the view smoothly and draws the wheel. */
    static void frame(Minecraft mc, Client client, Canvas canvas, int width, int height) {
        long now = System.nanoTime();
        double seconds = Math.min(0.1, (now - lastFrame) / 1e9);
        lastFrame = now;
        if (!client.controller() || mc.player == null || screen(mc) != null) {
            return;
        }
        var pad = read();
        if (pad == null) {
            return;
        }
        if (wheel) {
            for (int i = 0; i < WHEEL.length; i++) {
                double angle = i * 2 * Math.PI / WHEEL.length;
                int x = width / 2 + (int) (Math.sin(angle) * 90);
                int y = height / 2 - (int) (Math.cos(angle) * 62);
                canvas.rect(x - 38, y - 7, 76, 15, i == slice ? 0xd0c8622a : 0xa0161210);
                canvas.text(x, y - 3, 0xfff3eee9, true, WHEEL[i]);
            }
            return;
        }
        var look = Pad.stick(pad.rx, pad.ry, restRx, restRy, client.padDeadZone());
        double speed = client.padSpeed() * seconds;
        // squared, so small movements aim finely
        double yaw = look[0] * Math.abs(look[0]) * speed;
        double pitch = look[1] * Math.abs(look[1]) * speed * (client.padInvert() ? -1 : 1);
        int gyro = client.padGyro();
        if (gyro == 2 || gyro == 1 && using) {
            // a tiny tremor is not an aim
            if (Math.abs(pad.yaw) > 0.02) {
                yaw -= Math.toDegrees(pad.yaw) * seconds;
            }
            if (Math.abs(pad.pitch) > 0.02) {
                pitch -= Math.toDegrees(pad.pitch) * seconds;
            }
        }
        if (yaw != 0 || pitch != 0) {
            // the game turns 0.15 of a degree for each unit of mouse movement
            mc.player.turn(yaw / 0.15, pitch / 0.15);
        }
    }
}
