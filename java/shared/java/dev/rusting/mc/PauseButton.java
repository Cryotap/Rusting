package dev.rusting.mc;

import dev.rusting.Client;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.SpriteIconButton;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.ResourceLocation;

import java.util.List;

/** A small square button beside the game menu that opens the friends page. */
final class PauseButton {
    static void register(Client client) {
        ScreenEvents.AFTER_INIT.register((mc, screen, width, height) -> {
            if (!(screen instanceof PauseScreen)) {
                return;
            }
            //#if >=26.1
            //- List<AbstractWidget> widgets = Screens.getWidgets(screen);
            //#else
            List<AbstractWidget> widgets = Screens.getButtons(screen);
            //#endif
            // level with the first wide button, wherever this version and other mods put it
            AbstractWidget top = widgets.stream().filter(w -> w.getWidth() >= 150).findFirst().orElse(null);
            if (top == null) {
                return;
            }
            SpriteIconButton button = SpriteIconButton.builder(Component.literal("Friends"), pressed -> {
                client.openFriends();
                //#if >=26.2
                //- mc.gui.setScreen(new RustingScreen(screen));
                //#else
                mc.setScreen(new RustingScreen(screen));
                //#endif
            }, true).width(20).sprite(ResourceLocation.fromNamespaceAndPath("rusting", "friends"), 15, 15).build();
            button.setX(top.getX() + top.getWidth() + 4);
            button.setY(top.getY());
            widgets.add(button);
        });
    }
}
