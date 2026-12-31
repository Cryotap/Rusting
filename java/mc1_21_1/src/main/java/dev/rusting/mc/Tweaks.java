package dev.rusting.mc;

import dev.rusting.Client;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents;
import net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents;
import net.minecraft.client.CameraType;
import net.minecraft.client.CloudStatus;
import net.minecraft.client.Minecraft;
import net.minecraft.client.OptionInstance;
//#if >=1.21.2
//- import net.minecraft.server.level.ParticleStatus;
//#else
import net.minecraft.client.ParticleStatus;
//#endif
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.resources.sounds.SimpleSoundInstance;
import net.minecraft.network.chat.ClickEvent;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.Style;
import net.minecraft.network.chat.contents.TranslatableContents;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.sounds.SoundSource;

import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

/** Carries out
 what the Rust side asks for, and puts everything back afterwards. */
final class Tweaks {
    /** Borrows a setting and remembers what the player had. */
    private static final class Borrowed<T> {
        private T before;

        void set(OptionInstance<T> option, boolean wanted, T value) {
            if (wanted) {
                if (before == null) {
                    before = option.get();
                }
                if (!option.get().equals(value)) {
                    option.set(value);
                }
            } else if (before != null) {
                option.set(before);
                before = null;
            }
        }
    }

    private final Client client;
    private final Borrowed<Integer> fps = new Borrowed<>();
    private final Borrowed<Integer> view = new Borrowed<>();
    private final Borrowed<ParticleStatus> particles = new Borrowed<>();
    private final Borrowed<CloudStatus> clouds = new Borrowed<>();
    private final Borrowed<Double> master = new Borrowed<>();
    private final Borrowed<Double> weather = new Borrowed<>();
    private final Borrowed<Double> music = new Borrowed<>();
    private CameraType camera;
    private int viewBefore;
    private String rewritten = "";
    private final List<String> warnings = new ArrayList<>();

    private Tweaks(Client client) {
        this.client = client;
    }

    static void register(Client client) {
        Tweaks t = new Tweaks(client);
        ClientTickEvents.END_CLIENT_TICK.register(t::tick);
        ClientLifecycleEvents.CLIENT_STOPPING.register(mc -> t.apply(mc, Client.Want.NOTHING));
        ClientReceiveMessageEvents.ALLOW_CHAT.register((message, signed, sender, params, time) -> t.show("", message));
        ClientReceiveMessageEvents.ALLOW_GAME.register((message, overlay) -> overlay
                || t.show(message.getContents() instanceof TranslatableContents c ? c.getKey() : "system", message));
        ClientSendMessageEvents.ALLOW_CHAT.register(text -> t.send(false, text));
        ClientSendMessageEvents.ALLOW_COMMAND.register(text -> t.send(true, text));
        ClientSendMessageEvents.MODIFY_CHAT.register(text -> t.rewritten.isEmpty() ? text : t.rewritten);
    }

    private boolean show(String key, Component message) {
        Minecraft mc = Minecraft.getInstance();
        Client.Incoming in = client.chatIn(key, message.getString(), mc.getUser().getName(), clicks(message));
        // shown on the next tick, so it lands under the message it is about
        if (!in.warning().isEmpty() && warnings.size() < 3) {
            warnings.add(in.warning());
        }
        if (in.ping()) {
            mc.getSoundManager().play(SimpleSoundInstance.forUI(SoundEvents.EXPERIENCE_ORB_PICKUP, 1.0f));
        }
        return !in.hide();
    }

    /** What clicking the message would do, one action per line. */
    private static String clicks(Component message) {
        StringBuilder list = new StringBuilder();
        message.visit((style, text) -> {
            var click = style.getClickEvent();
            //#if >=1.21.5
            //- if (click instanceof ClickEvent.OpenUrl open) {
                //- list.append("U\t").append(flat(text)).append('\t').append(open.uri()).append('\n');
            //- } else if (click instanceof ClickEvent.RunCommand run) {
                //- list.append("C\t").append(flat(run.command())).append('\n');
            //- }
            //#else
            if (click != null && click.getAction() == ClickEvent.Action.OPEN_URL) {
                list.append("U\t").append(flat(text)).append('\t').append(flat(click.getValue())).append('\n');
            } else if (click != null && click.getAction() == ClickEvent.Action.RUN_COMMAND) {
                list.append("C\t").append(flat(click.getValue())).append('\n');
            }
            //#endif
            return Optional.empty();
        }, Style.EMPTY);
        return list.toString();
    }

    private static String flat(String s) {
        return s.replace('\t', ' ').replace('\n', ' ');
    }

    private static void say(String text) {
        var player = Minecraft.getInstance().player;
        if (player != null) {
            player.displayClientMessage(Component.literal(text), false);
        }
    }

    private boolean send(boolean command, String text) {
        Minecraft mc = Minecraft.getInstance();
        if (mc.player == null) {
            return true;
        }
        Client.Outgoing out = client.chatOut(command, text, mc.player.getX(), mc.player.getY(), mc.player.getZ(),
                mc.level != null);
        if (!out.reply().isEmpty()) {
            out.reply().lines().forEach(line -> say("[Rusting] " + line));
            return false;
        }
        if (!out.warning().isEmpty()) {
            say(out.warning() + " Send it again to confirm.");
            return false;
        }
        rewritten = command ? "" : out.text();
        return true;
    }

    private void tick(Minecraft mc) {
        warnings.forEach(w -> say("[Rusting] " + w));
        warnings.clear();
        client.takeTranslations().forEach(line -> say("[Rusting] " + line));
        var screen = mc.screen;
        sport(mc);
        boolean menu = screen instanceof TitleScreen || screen instanceof PauseScreen || screen instanceof RustingScreen;
        // never hold a setting while the player may be looking at it
        if (screen != null && !menu) {
            apply(mc, Client.Want.NOTHING);
            return;
        }
        var p = mc.player;
        apply(mc, client.behave(new Client.State(mc.isWindowActive(), menu, p != null && mc.level != null,
                p == null ? 0 : (float) p.getX(), p == null ? 0 : (float) p.getY(), p == null ? 0 : (float) p.getZ(),
                p == null ? 0 : p.getYRot(), p == null ? 0 : p.getXRot(), mc.getFps(),
                p == null ? 0 : p.getHealth(), p != null && p.isFallFlying(), p != null && p.isPassenger())));
    }

    /** Auto sprint and Auto GG. */
    private void sport(Minecraft mc) {
        var p = mc.player;
        if (p == null) {
            return;
        }
        if (client.takeGoodGame()) {
            p.connection.sendChat("gg");
        }
        var o = mc.options;
        // the same conditions the game itself has for starting to run
        if (client.autoSprint() && o.keyUp.isDown() && !o.keyShift.isDown() && !p.isUsingItem()
                && !p.horizontalCollision && p.getFoodData().getFoodLevel() > 6) {
            p.setSprinting(true);
        }
    }

    private void apply(Minecraft mc, Client.Want want) {
        var o = mc.options;
        fps.set(o.framerateLimit(), want.fpsCap() > 0, want.fpsCap());
        if (!want.shorterView()) {
            viewBefore = 0;
        } else if (viewBefore == 0) {
            viewBefore = o.renderDistance().get();
        }
        view.set(o.renderDistance(), want.shorterView(), Math.max(4, viewBefore - 4));
        particles.set(o.particles(), want.fewerParticles(), ParticleStatus.MINIMAL);
        clouds.set(o.cloudStatus(), want.noClouds(), CloudStatus.OFF);
        master.set(o.getSoundSourceOptionInstance(SoundSource.MASTER), want.muteAll(), 0.0);
        weather.set(o.getSoundSourceOptionInstance(SoundSource.WEATHER), want.muteWeather(), 0.0);
        music.set(o.getSoundSourceOptionInstance(SoundSource.MUSIC), want.muteMusic(), 0.0);
        if (want.thirdPerson() && camera == null && o.getCameraType() == CameraType.FIRST_PERSON) {
            camera = o.getCameraType();
            o.setCameraType(CameraType.THIRD_PERSON_BACK);
        } else if (!want.thirdPerson() && camera != null) {
            o.setCameraType(camera);
            camera = null;
        }
    }
}
