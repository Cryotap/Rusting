package dev.rusting.mc;

import dev.rusting.Client;
import net.minecraft.client.gui.GuiGraphics;
import net.minecraft.client.gui.screens.ConfirmLinkScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.gui.screens.options.OptionsScreen;
import net.minecraft.client.gui.screens.worldselection.SelectWorldScreen;
//#if >=1.21.9
//- import net.minecraft.client.input.MouseButtonEvent;
//- import net.minecraft.network.chat.Component;
//#else
import net.minecraft.network.chat.Component;
//#endif

import java.net.URI;

final class RustingScreen extends Screen {
    private final Screen parent;

    RustingScreen(Screen parent) {
        super(Component.literal("Rusting Client"));
        this.parent = parent;
    }

    @Override
    public void render(GuiGraphics graphics, int mouseX, int mouseY, float delta) {
        RustingMod.client.menu(width, height, mouseX, mouseY, minecraft.level != null, new GameCanvas(graphics));
    }

    @Override
    //#if >=1.21.9
    //- public boolean mouseClicked(MouseButtonEvent event, boolean doubled) {
        //- double x = event.x(), y = event.y();
        //- if (event.button() != 0) {
    //#else
    public boolean mouseClicked(double x, double y, int button) {
        if (button != 0) {
    //#endif
            return false;
        }
        RustingMod.client.click((int) x, (int) y, minecraft.level != null, new dev.rusting.Canvas() {
            @Override
            public void action(int code) {
                run(code);
            }

            @Override
            public void link(String url) {
                // copied as well, in case the launcher cannot open a browser
                minecraft.keyboardHandler.setClipboard(url);
                open(url);
            }
        });
        return true;
    }

    private void open(String url) {
        try {
            ConfirmLinkScreen.confirmLinkNow(this, URI.create(url));
        } catch (IllegalArgumentException e) {
            // already on the clipboard
        }
    }

    private void run(int code) {
        switch (code) {
            case Client.ACTION_SINGLEPLAYER -> minecraft.setScreen(new SelectWorldScreen(this));
            case Client.ACTION_MULTIPLAYER -> minecraft.setScreen(new JoinMultiplayerScreen(this));
            case Client.ACTION_OPTIONS -> minecraft.setScreen(new OptionsScreen(this, minecraft.options));
            case Client.ACTION_QUIT -> minecraft.stop();
            case Client.ACTION_CLOSE -> onClose();
            default -> Friends.action(minecraft, this, code);
        }
    }

    @Override
    public void onClose() {
        // on the title screen there is nothing to go back to
        if (minecraft.level != null) {
            minecraft.setScreen(parent);
        }
    }

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
