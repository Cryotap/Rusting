package dev.rusting.mc;

import dev.rusting.Client;
import java.util.ArrayList;
import java.util.List;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.item.BlockItem;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.phys.BlockHitResult;
import net.minecraft.world.phys.Vec3;

/**
 * Compares the world with the placed schematic, and when asked to, builds it:
 * one block at a time from the hotbar, the way a right click would.
 */
final class Builder {
    private static final double REACH = 4.5;
    /** ticks between blocks, about as quick as a hand */
    private static final int PACE = 4;
    /** right-clicking these opens or changes them, so nothing is built against them */
    private static final String[] TOUCHY = {"_door", "_trapdoor", "_button", "lever", "_fence_gate", "_bed", "_table",
            "anvil", "note_block", "repeater", "comparator", "cake", "stonecutter", "loom", "grindstone", "bell"};

    private static int ticks;
    private static String[] palette = new String[0];
    private static final List<Client.Cell> missing = new ArrayList<>();

    static void register(Client client) {
        // every join starts with building switched off
        ClientPlayConnectionEvents.JOIN.register((handler, sender, mc) -> mc.execute(client::joined));
        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            if (mc.player == null || mc.level == null || !(client.schemView() || client.schemBuild())) {
                client.clearGhosts();
                missing.clear();
                return;
            }
            ticks++;
            if (ticks % 5 == 0) {
                compare(mc, client);
            }
            if (client.schemBuild() && ticks % PACE == 0 && idle(mc)) {
                place(mc);
            }
        });
    }

    private static void compare(Minecraft mc, Client client) {
        var here = mc.player.blockPosition();
        var plan = client.schematic(here.getX(), here.getY(), here.getZ());
        palette = plan.palette();
        missing.clear();
        client.clearGhosts();
        for (var cell : plan.near()) {
            var state = mc.level.getBlockState(new BlockPos(cell.x(), cell.y(), cell.z()));
            if (state.canBeReplaced()) {
                missing.add(cell);
                client.ghost(cell, false);
            } else if (!plain(name(state.getBlock())).equals(plain(palette[cell.kind()]))) {
                client.ghost(cell, true);
            }
        }
    }

    private static String name(Block block) {
        return BuiltInRegistries.BLOCK.getKey(block).toString();
    }

    /** A torch on a wall is the same torch. */
    private static String plain(String name) {
        return name.replace("wall_", "");
    }

    /** Not in a menu, and not using their hands for something else. */
    private static boolean idle(Minecraft mc) {
        //#if >=26.2
        //- var screen = mc.gui.screen();
        //#else
        var screen = mc.screen;
        //#endif
        return screen == null && !mc.player.isUsingItem() && !mc.options.keyAttack.isDown()
                && !mc.options.keyUse.isDown() && !mc.player.isSpectator();
    }

    private static void place(Minecraft mc) {
        var eye = mc.player.getEyePosition();
        Client.Cell best = null;
        BlockHitResult click = null;
        int slot = -1;
        for (var cell : missing) {
            // lowest first, then nearest, which the list is already in order of
            if (best != null && cell.y() >= best.y()) {
                continue;
            }
            var at = new BlockPos(cell.x(), cell.y(), cell.z());
            if (Vec3.atCenterOf(at).distanceToSqr(eye) > REACH * REACH || !mc.level.getBlockState(at).canBeReplaced()
                    || mc.player.getBoundingBox().intersects(Vec3.atLowerCornerOf(at), Vec3.atLowerCornerOf(at.offset(1, 1, 1)))) {
                continue;
            }
            int holding = inHotbar(mc, palette[cell.kind()]);
            var against = holding < 0 ? null : support(mc, at);
            if (against != null) {
                best = cell;
                click = against;
                slot = holding;
            }
        }
        if (best == null) {
            return;
        }
        var inventory = mc.player.getInventory();
        //#if >=1.21.5
        //- inventory.setSelectedSlot(slot);
        //#else
        inventory.selected = slot;
        //#endif
        mc.gameMode.useItemOn(mc.player, InteractionHand.MAIN_HAND, click);
        // only for show, and the newest versions ask for more than a hand
        //#if <26.3
        mc.player.swing(InteractionHand.MAIN_HAND);
        //#endif
    }

    private static int inHotbar(Minecraft mc, String wanted) {
        for (int i = 0; i < 9; i++) {
            if (mc.player.getInventory().getItem(i).getItem() instanceof BlockItem item
                    && plain(name(item.getBlock())).equals(plain(wanted))) {
                return i;
            }
        }
        return -1;
    }

    /** A click on a neighbouring block that would put one at {@code at}. */
    private static BlockHitResult support(Minecraft mc, BlockPos at) {
        next:
        for (var side : Direction.values()) {
            var beside = at.relative(side);
            var state = mc.level.getBlockState(beside);
            if (state.canBeReplaced() || state.hasBlockEntity()) {
                continue;
            }
            var called = name(state.getBlock());
            for (var touchy : TOUCHY) {
                if (called.endsWith(touchy)) {
                    continue next;
                }
            }
            var face = side.getOpposite();
            var point = Vec3.atCenterOf(beside).add(face.getStepX() * 0.5, face.getStepY() * 0.5, face.getStepZ() * 0.5);
            return new BlockHitResult(point, face, beside, false);
        }
        return null;
    }
}
