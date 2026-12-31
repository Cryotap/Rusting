package dev.rusting.mc;

import dev.rusting.Client;
import net.fabricmc.fabric.api.client.screen.v1.ScreenEvents;
import net.fabricmc.fabric.api.client.screen.v1.Screens;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.components.AbstractWidget;
import net.minecraft.client.gui.components.Button;
import net.minecraft.client.gui.components.SpriteIconButton;
import net.minecraft.client.gui.screens.PauseScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.network.chat.Component;
import net.minecraft.resources.ResourceLocation;

import java.util.List;

/** Small square buttons beside the game menu for friends and messages. */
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
            int x = top.getX() + top.getWidth() + 4;
            SpriteIconButton friends = square("Friends", "friends", pressed -> {
                client.openFriends();
                show(mc, screen);
            });
            friends.setX(x);
            friends.setY(top.getY());
            widgets.add(friends);
            SpriteIconButton chat = square("Messages", "chat", pressed -> {
                client.openChat();
                show(mc, screen);
            });
            chat.setX(x);
            chat.setY(top.getY() + 24);
            widgets.add(chat);
        });
    }

    private static SpriteIconButton square(String label, String sprite, Button.OnPress pressed) {
        return SpriteIconButton.builder(Component.literal(label), pressed, true)
                .width(20).sprite(ResourceLocation.fromNamespaceAndPath("rusting", sprite), 15, 15).build();
    }

    private static void show(Minecraft mc, Screen parent) {
        //#if >=26.2
        //- mc.gui.setScreen(new RustingScreen(parent));
        //#else
        mc.setScreen(new RustingScreen(parent));
        //#endif
    }
}
