package dev.rusting.mc;

import dev.rusting.Client;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.minecraft.server.level.ServerPlayer;
import net.minecraft.world.entity.ai.attributes.Attributes;

/**
 * Longer reach and unlimited sprint. Both change the player on your own world's
 * server, so there is nothing here that could reach anybody else's.
 */
final class Abilities {
    // odd enough that we can tell our own values from anything else
    private static final double BLOCKS = 6.001, ENTITIES = 4.501;
    // what the game gives every player
    private static final double NORMAL_BLOCKS = 4.5, NORMAL_ENTITIES = 3.0;
    private static int ticks;

    static void register(Client client) {
        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            var server = mc.getSingleplayerServer();
            if (server == null || mc.player == null || ++ticks % 10 != 0) {
                return;
            }
            var id = mc.player.getUUID();
            boolean reach = client.longReach();
            boolean tireless = client.tireless();
            server.execute(() -> {
                var player = server.getPlayerList().getPlayer(id);
                if (player == null) {
                    return;
                }
                reach(player, reach);
                if (tireless && player.getFoodData().getFoodLevel() < 20) {
                    player.getFoodData().setFoodLevel(20);
                }
            });
        });
        // the game saves these with the player, so put them back before it does
        ServerLifecycleEvents.SERVER_STOPPING.register(server ->
                server.getPlayerList().getPlayers().forEach(player -> reach(player, false)));
    }

    private static void reach(ServerPlayer player, boolean longer) {
        var blocks = player.getAttribute(Attributes.BLOCK_INTERACTION_RANGE);
        var entities = player.getAttribute(Attributes.ENTITY_INTERACTION_RANGE);
        if (blocks == null || entities == null) {
            return;
        }
        if (longer) {
            blocks.setBaseValue(BLOCKS);
            entities.setBaseValue(ENTITIES);
        } else if (blocks.getBaseValue() == BLOCKS) {
            blocks.setBaseValue(NORMAL_BLOCKS);
            entities.setBaseValue(NORMAL_ENTITIES);
        }
    }
}
