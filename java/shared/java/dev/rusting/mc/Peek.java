package dev.rusting.mc;

import dev.rusting.Client;
import dev.rusting.mixin.ContainerAccessor;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;
import net.minecraft.core.component.DataComponents;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.component.ItemContainerContents;

import java.util.List;

/** Shows what is inside the shulker box under the pointer, beside the window. */
final class Peek {
    private static final int WIDE = 9 * 18 + 8;
    private static final int TALL = 3 * 18 + 8;

    static void register(Client client) {
        ScreenEvents.AFTER_INIT.register((mc, screen, width, height) -> {
            if (!(screen instanceof AbstractContainerScreen<?>) || !(screen instanceof ContainerAccessor at)) {
                return;
            }
            // asked each frame, so the toggle works with the window already open
            //#if >=26.4
            //- ScreenEvents.afterExtract(screen).register((s, g) -> show(client, mc, at, g));
            //#else
            //#if >=26.1
            //- ScreenEvents.afterExtract(screen).register((s, g, mouseX, mouseY, delta) -> show(client, mc, at, g));
            //#else
            ScreenEvents.afterRender(screen).register((s, g, mouseX, mouseY, delta) -> show(client, mc, at, g));
            //#endif
            //#endif
        });
    }

    //#if >=26.1
    //- private static void show(Client client, Minecraft mc, ContainerAccessor at,
            //- net.minecraft.client.gui.GuiGraphicsExtractor g) {
    //#else
    private static void show(Client client, Minecraft mc, ContainerAccessor at,
            net.minecraft.client.gui.GuiGraphics g) {
    //#endif
        if (!client.peek() || at.rusting$hovered() == null) {
            return;
        }
        ItemContainerContents contents = at.rusting$hovered().getItem().get(DataComponents.CONTAINER);
        if (contents == null) {
            return;
        }
        //#if >=26.1
        //- List<ItemStack> inside = contents.nonEmptyItemCopyStream().limit(27).toList();
        //#else
        List<ItemStack> inside = contents.stream().filter(stack -> !stack.isEmpty()).limit(27).toList();
        //#endif
        if (inside.isEmpty()) {
            return;
        }
        int left = Math.max(2, at.rusting$left() - WIDE - 4);
        int top = at.rusting$top();
        g.fill(left, top, left + WIDE, top + TALL, 0xf0151010);
        g.fill(left, top, left + WIDE, top + 1, 0xffe07a3f);
        for (int i = 0; i < inside.size(); i++) {
            int x = left + 5 + i % 9 * 18;
            int y = top + 5 + i / 9 * 18;
            //#if >=26.1
            //- g.item(inside.get(i), x, y);
            //- g.itemDecorations(mc.font, inside.get(i), x, y);
            //#else
            g.renderItem(inside.get(i), x, y);
            g.renderItemDecorations(mc.font, inside.get(i), x, y);
            //#endif
        }
    }
}
