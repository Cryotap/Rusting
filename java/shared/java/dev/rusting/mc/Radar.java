package dev.rusting.mc;

import dev.rusting.Client;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.core.BlockPos;
import net.minecraft.world.level.levelgen.Heightmap;

/** Reads the ground around the player for the minimap, a few rows each tick. */
final class Radar {
    private static final int SIDE = 48;
    private static final int ROWS_A_TICK = 8;

    private static final int[] colours = new int[SIDE * SIDE];
    private static final short[] heights = new short[SIDE * SIDE];
    private static int row, west, north;

    static void register(Client client) {
        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            if (!client.minimap() || mc.player == null || mc.level == null) {
                row = 0;
                return;
            }
            if (row == 0) {
                // one sweep keeps one centre, so the picture never tears
                west = mc.player.getBlockX() - SIDE / 2;
                north = mc.player.getBlockZ() - SIDE / 2;
            }
            for (int end = row + ROWS_A_TICK; row < end; row++) {
                read(mc, row);
            }
            if (row >= SIDE) {
                row = 0;
                client.map(colours, heights);
            }
        });
    }

    private static void read(Minecraft mc, int line) {
        var level = mc.level;
        var at = new BlockPos.MutableBlockPos();
        // under a roof, as in the Nether, the top of the world says nothing
        boolean roofed = level.dimensionType().hasCeiling();
        for (int column = 0; column < SIDE; column++) {
            int x = west + column;
            int z = north + line;
            int y;
            if (roofed) {
                y = mc.player.getBlockY() + 1;
                int floor = y - 24;
                while (y > floor && level.getBlockState(at.set(x, y, z)).isAir()) {
                    y--;
                }
            } else {
                y = level.getHeight(Heightmap.Types.WORLD_SURFACE, x, z) - 1;
            }
            var state = level.getBlockState(at.set(x, y, z));
            int cell = line * SIDE + column;
            colours[cell] = state.getMapColor(level, at).col;
            heights[cell] = (short) y;
        }
    }
}
