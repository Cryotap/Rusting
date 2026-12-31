package dev.rusting.mc;

import dev.rusting.Client;
import java.util.ArrayList;
import java.util.Comparator;
import java.util.IdentityHashMap;
import java.util.Map;
import java.util.List;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.core.BlockPos;
import net.minecraft.util.Mth;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.monster.Enemy;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.state.BlockState;

/** Ore x-ray and aim assist, for your own world only. */
final class Scout {
    private static final int AROUND = 16;
    private static final double AIM_REACH = 5;
    /** how far off the crosshair a monster can be and still be picked up, in degrees */
    private static final float AIM_CONE = 40;
    private static final float TURN_A_TICK = 12;
    private static int ticks;
    private static final Map<Block, Integer> RANKS = new IdentityHashMap<>();
    // most valuable first, after debris
    private static final String[] KINDS = {"diamond", "emerald", "gold", "redstone", "lapis", "iron", "copper",
            "quartz", "coal"};

    private record Ore(BlockPos at, int rank, int colour, double far) {
    }

    static void register(Client client) {
        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            boolean own = mc.getSingleplayerServer() != null && mc.player != null && mc.level != null;
            if (!own || !client.xray()) {
                client.clearOres();
            } else if (++ticks % 20 == 0) {
                scan(mc, client);
            }
            if (own && client.aimAssist() && mc.options.keyAttack.isDown()) {
                aim(mc);
            }
        });
    }

    private static void scan(Minecraft mc, Client client) {
        var centre = mc.player.blockPosition();
        List<Ore> found = new ArrayList<>();
        var at = new BlockPos.MutableBlockPos();
        for (int x = -AROUND; x <= AROUND; x++) {
            for (int y = -AROUND; y <= AROUND; y++) {
                for (int z = -AROUND; z <= AROUND; z++) {
                    at.set(centre.getX() + x, centre.getY() + y, centre.getZ() + z);
                    var state = mc.level.getBlockState(at);
                    int rank = rank(state);
                    if (rank >= 0) {
                        found.add(new Ore(at.immutable(), rank, COLOURS[rank], at.distSqr(centre)));
                    }
                }
            }
        }
        // the valuable ones first, so a wall of coal cannot crowd them out
        found.sort(Comparator.comparingInt(Ore::rank).thenComparingDouble(Ore::far));
        client.clearOres();
        for (var ore : found) {
            client.ore(ore.at.getX() + 0.5, ore.at.getY() + 0.5, ore.at.getZ() + 0.5, ore.colour);
        }
    }

    // debris, diamond, emerald, gold, redstone, lapis, iron, copper, quartz, coal
    private static final int[] COLOURS = {0xffa0522d, 0xff4ee6e0, 0xff35d05a, 0xffffd23f, 0xffff4040, 0xff4a6cff,
            0xffd8a888, 0xffe07a3f, 0xfff0ece4, 0xff707070};

    /** Where a block comes in the order above, or -1 if it is not an ore. */
    private static int rank(BlockState state) {
        if (state.isAir()) {
            return -1;
        }
        return RANKS.computeIfAbsent(state.getBlock(), block -> {
            // the block's own name is the same on every version; the game's tags are not
            var name = block.getDescriptionId();
            if (name.endsWith(".ancient_debris")) {
                return 0;
            }
            if (name.endsWith("_ore")) {
                for (int i = 0; i < KINDS.length; i++) {
                    if (name.endsWith(KINDS[i] + "_ore")) {
                        return i + 1;
                    }
                }
            }
            return -1;
        });
    }

    /** While attacking, leans the view towards the nearest monster already close to the crosshair. */
    private static void aim(Minecraft mc) {
        var player = mc.player;
        var eye = player.getEyePosition();
        float yaw = 0, pitch = 0;
        double nearest = AIM_REACH * AIM_REACH;
        boolean any = false;
        for (var entity : mc.level.entitiesForRendering()) {
            // monsters only, never players or animals
            if (!(entity instanceof LivingEntity alive) || !(entity instanceof Enemy) || !alive.isAlive()
                    || alive.isInvisible() || !player.hasLineOfSight(alive)) {
                continue;
            }
            var to = alive.getBoundingBox().getCenter().subtract(eye);
            double far = to.lengthSqr();
            if (far > nearest) {
                continue;
            }
            float wantYaw = (float) (Mth.atan2(to.z, to.x) * 180 / Math.PI) - 90;
            float wantPitch = (float) -(Mth.atan2(to.y, Math.sqrt(to.x * to.x + to.z * to.z)) * 180 / Math.PI);
            float dy = Mth.wrapDegrees(wantYaw - player.getYRot());
            float dp = wantPitch - player.getXRot();
            if (Math.abs(dy) <= AIM_CONE && Math.abs(dp) <= AIM_CONE) {
                nearest = far;
                yaw = dy;
                pitch = dp;
                any = true;
            }
        }
        if (any) {
            player.setYRot(player.getYRot() + Math.clamp(yaw, -TURN_A_TICK, TURN_A_TICK));
            player.setXRot(Math.clamp(player.getXRot() + Math.clamp(pitch, -TURN_A_TICK, TURN_A_TICK), -90, 90));
        }
    }
}
