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
    private Typing typing;

    RustingScreen(Screen parent) {
        super(Component.literal("Rusting Client"));
        this.parent = parent;
    }

    @Override
    protected void init() {
        if (typing == null) {
            typing = new Typing(font);
        }
        for (var box : typing.boxes()) {
            addWidget(box);
        }
        Phone.menu(true);
    }

    @Override
    public void removed() {
        Phone.menu(false);
    }

    @Override
    public void render(GuiGraphics graphics, int mouseX, int mouseY, float delta) {
        typing.begin();
        var canvas = new GameCanvas(graphics) {
            @Override
            public void field(int kind, int x, int y, int wide) {
                if (typing.place(kind, x, y, wide)) {
                    setFocused(typing.boxes()[kind - 1]);
                    typing.boxes()[kind - 1].setFocused(true);
                }
            }
        };
        RustingMod.client.menu(width, height, mouseX, mouseY, minecraft.level != null, canvas);
        canvas.end();
        typing.draw(graphics, mouseX, mouseY, delta);
    }

    @Override
    //#if >=1.21.9
    //- public boolean keyPressed(net.minecraft.client.input.KeyEvent event) {
        //- int key = event.key();
    //#else
    public boolean keyPressed(int key, int scan, int modifiers) {
    //#endif
        // enter and the keypad's enter
        if ((key == 257 || key == 335) && typing.focused() != 0) {
            run(typing.focused() == Typing.MESSAGE ? 104 : 109);
            return true;
        }
        //#if >=1.21.9
        //- return super.keyPressed(event);
        //#else
        return super.keyPressed(key, scan, modifiers);
        //#endif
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
        if (typing.over(x, y)) {
            Phone.keyboard();
            //#if >=1.21.9
            //- return super.mouseClicked(event, doubled);
            //#else
            return super.mouseClicked(x, y, button);
            //#endif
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

    @Override
    public boolean mouseScrolled(double x, double y, double across, double down) {
        RustingMod.client.scroll((int) Math.signum(down));
        return true;
    }

    @Override
    //#if >=1.21.9
    //- public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
        //- RustingMod.client.drag((int) event.x(), (int) event.y());
        //- return super.mouseDragged(event, dx, dy);
    //- }
    //#else
    public boolean mouseDragged(double x, double y, int button, double dx, double dy) {
        RustingMod.client.drag((int) x, (int) y);
        return super.mouseDragged(x, y, button, dx, dy);
    }
    //#endif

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
            default -> {
                if (code > 100) {
                    Friends.chat(minecraft, typing, code);
                } else {
                    Friends.action(minecraft, this, code);
                }
            }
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
