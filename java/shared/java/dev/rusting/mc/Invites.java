package dev.rusting.mc;

import dev.rusting.Hosting;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.message.v1.ClientSendMessageEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.network.chat.Component;

/**
 * {@code .invite} in chat: locks your open world to friends and copies an invite
 * to give them. Opening the world itself is left to the game's own button.
 */
final class Invites {
    static void register() {
        ClientSendMessageEvents.ALLOW_CHAT.register(Invites::chat);
        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            Hosting.Reply reply = Hosting.poll();
            if (!Friends.took(mc, reply)) {
                show(mc, reply);
            }
        });
        ServerLifecycleEvents.SERVER_STOPPING.register(server -> Hosting.close());
    }

    private static boolean chat(String text) {
        String[] words = text.trim().split("\\s+");
        if (!words[0].equals(".invite")) {
            return true;
        }
        Minecraft mc = Minecraft.getInstance();
        var server = mc.getSingleplayerServer();
        if (server == null) {
            say("Only the host of a world can invite people to it.");
        } else if (!server.isPublished()) {
            say("Open your world to LAN from the pause menu first, then type .invite");
        } else if (!server.usesAuthentication() || !Hosting.watching()) {
            // without both, anyone holding the address could walk in
            say("The friends-only lock cannot be trusted on this world, so no invite was made.");
        } else {
            String version = FabricLoader.getInstance().getModContainer("minecraft")
                    .map(game -> game.getMetadata().getVersion().getFriendlyString()).orElse("");
            boolean internet = words.length > 1 && words[1].equalsIgnoreCase("internet");
            show(mc, Hosting.invite(version, mc.getUser().getProfileId(), server.getPort(), internet));
        }
        return false;
    }

    private static void show(Minecraft mc, Hosting.Reply reply) {
        if (!reply.code().isEmpty()) {
            // copied, never printed, so it does not end up in a stream or a screenshot
            mc.keyboardHandler.setClipboard(reply.code());
        }
        if (!reply.note().isEmpty()) {
            say(reply.note());
        }
    }

    private static void say(String text) {
        var player = Minecraft.getInstance().player;
        if (player != null) {
            Component line = Component.literal("[Rusting] " + text);
            //#if >=26.1
            //- player.sendSystemMessage(line);
            //#else
            player.displayClientMessage(line, false);
            //#endif
        }
    }
}
