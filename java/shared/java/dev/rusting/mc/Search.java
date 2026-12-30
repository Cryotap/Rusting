package dev.rusting.mc;

import dev.rusting.Client;
import dev.rusting.mixin.ContainerAccessor;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenKeyboardEvents;
import net.fabricmc.fabric.api.client.screen.v1.ScreenMouseEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.EditBox;
import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;
import net.minecraft.client.gui.screens.inventory.CreativeModeInventoryScreen;
import net.minecraft.core.component.DataComponents;
import net.minecraft.network.chat.Component;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.component.ItemContainerContents;

import java.util.List;
import java.util.Locale;

/** A search box over inventories and chests that outlines what matches. */
final class Search {
    private static final int FOUND = 0xffffb347;
    private static final int INSIDE = 0xff66ccff;
    private static final int ESCAPE = 256;

    /** Kept between windows, so one search can be taken from chest to chest. */
    private static String wanted = "";

    static void register(Client client) {
        ScreenEvents.AFTER_INIT.register((mc, screen, width, height) -> {
            // the creative inventory already has a search of its own
            if (!client.search() || !(screen instanceof AbstractContainerScreen<?> window)
                    || screen instanceof CreativeModeInventoryScreen || !(screen instanceof ContainerAccessor at)) {
                return;
            }
            EditBox box = new EditBox(mc.font, at.rusting$left(), Math.max(2, at.rusting$top() - 16), 100, 13,
                    Component.literal("Search"));
            box.setHint(Component.literal("Search..."));
            box.setValue(wanted);
            box.setResponder(value -> wanted = value);
            //#if >=26.1
            //- List<AbstractWidget> widgets = Screens.getWidgets(screen);
            //#else
            List<AbstractWidget> widgets = Screens.getButtons(screen);
            //#endif
            widgets.add(box);

            // while typing, letters belong to the box: the inventory key must not close the window
            //#if >=1.21.9
            //- ScreenKeyboardEvents.allowKeyPress(screen).register((s, key) -> {
                //- if (!box.isFocused() || key.key() == ESCAPE) {
                    //- return true;
                //- }
                //- box.keyPressed(key);
                //- return false;
            //- });
            //- ScreenMouseEvents.allowMouseClick(screen).register((s, click) -> {
                //- if (box.isFocused() && !box.isMouseOver(click.x(), click.y())) {
                    //- box.setFocused(false);
                    //- s.setFocused(null);
                //- }
                //- return true;
            //- });
            //#else
            ScreenKeyboardEvents.allowKeyPress(screen).register((s, key, scancode, modifiers) -> {
                if (!box.isFocused() || key == ESCAPE) {
                    return true;
                }
                box.keyPressed(key, scancode, modifiers);
                return false;
            });
            ScreenMouseEvents.allowMouseClick(screen).register((s, x, y, button) -> {
                if (box.isFocused() && !box.isMouseOver(x, y)) {
                    box.setFocused(false);
                    s.setFocused(null);
                }
                return true;
            });
            //#endif

            //#if >=26.4
            //- ScreenEvents.afterExtract(screen).register((s, g) -> mark(window, at, box, g));
            //#else
            //#if >=26.1
            //- ScreenEvents.afterExtract(screen).register((s, g, mouseX, mouseY, delta) -> mark(window, at, box, g));
            //#else
            ScreenEvents.afterRender(screen).register((s, g, mouseX, mouseY, delta) -> mark(window, at, box, g));
            //#endif
            //#endif
        });
    }

    //#if >=26.1
    //- private static void mark(AbstractContainerScreen<?> window, ContainerAccessor at, EditBox box,
            //- net.minecraft.client.gui.GuiGraphicsExtractor g) {
    //#else
    private static void mark(AbstractContainerScreen<?> window, ContainerAccessor at, EditBox box,
            net.minecraft.client.gui.GuiGraphics g) {
    //#endif
        // the recipe book moves the window while it is open
        box.setX(at.rusting$left());
        String query = wanted.trim().toLowerCase(Locale.ROOT);
        if (query.isEmpty()) {
            return;
        }
        for (var slot : window.getMenu().slots) {
            ItemStack stack = slot.getItem();
            if (stack.isEmpty() || !slot.isActive()) {
                continue;
            }
            int colour = named(stack, query) ? FOUND : holds(stack, query) ? INSIDE : 0;
            if (colour != 0) {
                int x = at.rusting$left() + slot.x - 1;
                int y = at.rusting$top() + slot.y - 1;
                g.fill(x, y, x + 18, y + 1, colour);
                g.fill(x, y + 17, x + 18, y + 18, colour);
                g.fill(x, y + 1, x + 1, y + 17, colour);
                g.fill(x + 17, y + 1, x + 18, y + 17, colour);
            }
        }
    }

    private static boolean named(ItemStack stack, String query) {
        return stack.getHoverName().getString().toLowerCase(Locale.ROOT).contains(query);
    }

    /** Whether a shulker box or the like has a match inside it. */
    private static boolean holds(ItemStack stack, String query) {
        ItemContainerContents contents = stack.get(DataComponents.CONTAINER);
        if (contents == null) {
            return false;
        }
        //#if >=26.1
        //- return contents.nonEmptyItemCopyStream().anyMatch(inner -> named(inner, query));
        //#else
        for (ItemStack inner : contents.nonEmptyItems()) {
            if (named(inner, query)) {
                return true;
            }
        }
        return false;
        //#endif
    }
}
