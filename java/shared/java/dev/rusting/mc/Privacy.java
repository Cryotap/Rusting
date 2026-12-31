package dev.rusting.mc;

import dev.rusting.Mask;
import net.fabricmc.fabric.api.client.message.v1.ClientReceiveMessageEvents;
import net.minecraft.network.chat.Component;

/** Covers server codes and addresses in the server's own messages while streaming. */
final class Privacy {
    static void register() {
        ClientReceiveMessageEvents.MODIFY_GAME.register((message, overlay) -> {
            if (!Mask.active) {
                return message;
            }
            String covered = Mask.cover(message.getString());
            return covered == null ? message : Component.literal(covered);
        });
    }
}
