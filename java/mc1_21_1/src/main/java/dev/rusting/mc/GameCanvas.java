package dev.rusting.mc;

import dev.rusting.Canvas;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphics;

class GameCanvas implements Canvas {
    private final GuiGraphics g;

    GameCanvas(GuiGraphics g) {
        this.g = g;
    }

    int width() {
        return g.guiWidth();
    }

    int height() {
        return g.guiHeight();
    }

    @Override
    public void rect(int x, int y, int w, int h, int argb) {
        g.fill(x, y, x + w, y + h, argb);
    }

    @Override
    public void gradient(int x, int y, int w, int h, int top, int bottom) {
        g.fillGradient(x, y, x + w, y + h, top, bottom);
    }

    @Override
    public void text(int x, int y, int argb, boolean centered, String text) {
        var font = Minecraft.getInstance().font;
        g.drawString(font, text, centered ? x - font.width(text) / 2 : x, y, argb, false);
    }

    @Override
    public void model(int x, int y, int w, int h) {
        var player = Minecraft.getInstance().player;
        if (player != null) {
            // turned a little to one side, the way the inventory shows you
            net.minecraft.client.gui.screens.inventory.InventoryScreen.renderEntityInInventoryFollowsMouse(
                    g, x, y, x + w, y + h, h * 4 / 9, 0.0625f, x + w / 2f - 30, y + h / 2f, player);
        }
    }

    @Override
    public void item(int slot, int x, int y) {
        var player = Minecraft.getInstance().player;
        if (player != null && slot >= 0 && slot < 5) {
            g.renderItem(slot == 4 ? player.getMainHandItem() : player.getItemBySlot(RustingMod.ARMOR[slot]), x, y);
        }
    }
}
