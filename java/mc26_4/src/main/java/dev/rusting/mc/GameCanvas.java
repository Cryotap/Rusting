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
    public void item(int slot, int x, int y) {
        var player = Minecraft.getInstance().player;
        if (player != null && slot >= 0 && slot < 4) {
            g.item(player.getItemBySlot(RustingMod.ARMOR[slot]), x, y);
        }
    }
}
