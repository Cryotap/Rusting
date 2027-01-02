package dev.rusting.mc;

import dev.rusting.Canvas;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.GuiGraphicsExtractor;

class GameCanvas implements Canvas {
    private final GuiGraphicsExtractor g;

    GameCanvas(GuiGraphicsExtractor g) {
        this.g = g;
    }

    int width() {
        return g.guiWidth();
    }

    int height() {
        return g.guiHeight();
    }

    private boolean zoomed;

    @Override
    public void zoom(int percent) {
        zoomed = true;
        g.pose().pushMatrix();
        g.pose().scale(percent / 100f, percent / 100f);
    }

    /** Puts the size back after a zoomed page. */
    void end() {
        if (zoomed) {
            zoomed = false;
            g.pose().popMatrix();
        }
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
        g.text(font, text, centered ? x - font.width(text) / 2 : x, y, argb, false);
    }

    @Override
    public void model(int x, int y, int w, int h) {
        var player = Minecraft.getInstance().player;
        if (player != null) {
            // turned a little to one side, the way the inventory shows you
            //#if >=26.4
            //- net.minecraft.client.gui.screens.social.EntityPortraitWidget.extractEntityInInventoryFollowsMouse(
                    //- g, x, y, x + w, y + h, x + w / 2f - 30, y + h / 2f, player);
            //#else
            net.minecraft.client.gui.screens.inventory.InventoryScreen.extractEntityInInventoryFollowsMouse(
                    g, x, y, x + w, y + h, h * 4 / 9, 0.0625f, x + w / 2f - 30, y + h / 2f, player);
            //#endif
        }
    }

    @Override
    public void item(int slot, int x, int y) {
        var player = Minecraft.getInstance().player;
        if (player != null && slot >= 0 && slot < 5) {
            g.item(slot == 4 ? player.getMainHandItem() : player.getItemBySlot(RustingMod.ARMOR[slot]), x, y);
        }
    }
}
