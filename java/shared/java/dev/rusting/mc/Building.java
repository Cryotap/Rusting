package dev.rusting.mc;

import dev.rusting.Client;
import dev.rusting.mixin.PlaceDelayAccessor;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.core.BlockPos;
import net.minecraft.world.item.BlockItem;

/** Fast place and the bridging assist. Both are only ever on in your own world. */
final class Building {
    /** whether the sneak being held is ours to let go of */
    private static boolean sneaking;

    static void register(Client client) {
        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            if (mc.player == null || mc.level == null) {
                sneaking = false;
                return;
            }
            if (client.fastPlace() && (Object) mc instanceof PlaceDelayAccessor delay) {
                delay.rusting$setRightClickDelay(0);
            }
            boolean wanted = client.bridgeAssist() && atEdge(mc);
            if (wanted && !sneaking && !mc.options.keyShift.isDown()) {
                sneak(mc, true);
                sneaking = true;
            } else if (!wanted && sneaking) {
                sneak(mc, false);
                sneaking = false;
            }
        });
    }

    /** Building downwards with a block in hand, and about to step off. */
    private static boolean atEdge(Minecraft mc) {
        var p = mc.player;
        if (!p.onGround() || p.getAbilities().flying || p.getXRot() < 60
                || !(p.getMainHandItem().getItem() instanceof BlockItem)) {
            return false;
        }
        var below = BlockPos.containing(p.getX(), p.getY() - 0.5, p.getZ());
        return mc.level.getBlockState(below).getCollisionShape(mc.level, below).isEmpty();
    }

    private static void sneak(Minecraft mc, boolean down) {
        var key = mc.options.keyShift;
        if (!mc.options.toggleCrouch().get()) {
            key.setDown(down);
        } else if (key.isDown() != down) {
            // a toggling key changes on each press and ignores being released
            key.setDown(true);
        }
    }
}
