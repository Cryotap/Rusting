package dev.rusting.mc;

import dev.rusting.Client;
import net.fabricmc.fabric.api.event.player.AttackBlockCallback;
import net.fabricmc.fabric.api.event.player.AttackEntityCallback;
import net.fabricmc.fabric.api.event.player.UseBlockCallback;
import net.minecraft.world.InteractionResult;
import net.minecraft.world.entity.TamableAnimal;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.level.block.CropBlock;

/**
 * Stops clicks you would regret. They only ever cancel something you were about
 * to do, so there is nothing here for a server to object to.
 */
final class Guards {
    static void register(Client client) {
        AttackBlockCallback.EVENT.register((player, level, hand, pos, side) -> {
            if (!level.isClientSide()) {
                return InteractionResult.PASS;
            }
            var state = level.getBlockState(pos);
            boolean sneaking = player.isShiftKeyDown();
            if (client.guarding(3) && !sneaking && state.getBlock() instanceof CropBlock crop && !crop.isMaxAge(state)) {
                return stop(client, "Not grown yet (sneak to break)");
            }
            if (client.guarding(4) && !sneaking && state.hasBlockEntity()) {
                return stop(client, "Chest guard: sneak to break");
            }
            return worn(client, player, player.getMainHandItem());
        });
        AttackEntityCallback.EVENT.register((player, level, hand, target, hit) -> {
            if (!level.isClientSide()) {
                return InteractionResult.PASS;
            }
            if (client.guarding(1) && target instanceof TamableAnimal pet && pet.isOwnedBy(player)) {
                return stop(client, "That is your pet");
            }
            if (client.guarding(2) && !player.isShiftKeyDown()
                    && target.getType().getDescriptionId().equals("entity.minecraft.villager")) {
                return stop(client, "Villager: sneak to hit");
            }
            return worn(client, player, player.getMainHandItem());
        });
        UseBlockCallback.EVENT.register((player, level, hand, hit) ->
                level.isClientSide() ? worn(client, player, player.getItemInHand(hand)) : InteractionResult.PASS);
    }

    private static InteractionResult worn(Client client, Player player, ItemStack held) {
        if (client.guarding(0) && !player.isCreative() && held.isDamageableItem()
                && held.getMaxDamage() - held.getDamageValue() <= 1) {
            return stop(client, "Tool saver: one use left");
        }
        return InteractionResult.PASS;
    }

    private static InteractionResult stop(Client client, String why) {
        client.flash(why);
        return InteractionResult.FAIL;
    }
}
