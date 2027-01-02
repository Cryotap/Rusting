package dev.rusting.mc;

import dev.rusting.Client;
import net.minecraft.client.gui.GuiGraphicsExtractor;
import net.minecraft.client.gui.screens.ConfirmLinkScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.gui.screens.multiplayer.JoinMultiplayerScreen;
import net.minecraft.client.gui.screens.options.OptionsScreen;
import net.minecraft.client.gui.screens.worldselection.SelectWorldScreen;
import net.minecraft.client.input.MouseButtonEvent;
import net.minecraft.network.chat.Component;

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

    private void paint(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float delta) {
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

    //#if >=26.4
    @Override
    public void extractBackground(GuiGraphicsExtractor graphics) {
        // the Rust side paints its own background
    }

    @Override
    public void extractRenderState(GuiGraphicsExtractor graphics) {
        paint(graphics, graphics.mouseX(), graphics.mouseY(), 0);
    }

    //#else
    //- @Override
    //- public void extractBackground(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float delta) {
        //- // the Rust side paints its own background
    //- }

    //- @Override
    //- public void extractRenderState(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float delta) {
        //- paint(graphics, mouseX, mouseY, delta);
    //- }

    //#endif
    @Override
    public boolean keyPressed(net.minecraft.client.input.KeyEvent event) {
        // enter and the keypad's enter
        if ((event.key() == 257 || event.key() == 335) && typing.focused() != 0) {
            run(typing.focused() == Typing.MESSAGE ? 104 : 109);
            return true;
        }
        return super.keyPressed(event);
    }

    @Override
    public boolean mouseClicked(MouseButtonEvent event, boolean doubled) {
        if (event.button() != 0) {
            return false;
        }
        if (typing.over(event.x(), event.y())) {
            Phone.keyboard();
            return super.mouseClicked(event, doubled);
        }
        RustingMod.client.click((int) event.x(), (int) event.y(), minecraft.level != null, new dev.rusting.Canvas() {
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
    public boolean mouseDragged(MouseButtonEvent event, double dx, double dy) {
        RustingMod.client.drag((int) event.x(), (int) event.y());
        return super.mouseDragged(event, dx, dy);
    }

    private void open(String url) {
        try {
            ConfirmLinkScreen.confirmLinkNow(this, URI.create(url));
        } catch (IllegalArgumentException e) {
            // already on the clipboard
        }
    }

    //#if >=26.3
    private void run(int code) {
        switch (code) {
            case Client.ACTION_SINGLEPLAYER -> minecraft.gui.setScreen(new SelectWorldScreen(this));
            case Client.ACTION_MULTIPLAYER -> minecraft.gui.setScreen(new JoinMultiplayerScreen(this));
            case Client.ACTION_OPTIONS -> minecraft.gui.setScreen(new OptionsScreen(this, minecraft.options));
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
            minecraft.gui.setScreen(parent);
        }
    }

    //#else
    //#if >=26.2
    //- private void run(int code) {
        //- switch (code) {
            //- case Client.ACTION_SINGLEPLAYER -> minecraft.gui.setScreen(new SelectWorldScreen(this));
            //- case Client.ACTION_MULTIPLAYER -> minecraft.gui.setScreen(new JoinMultiplayerScreen(this));
            //- case Client.ACTION_OPTIONS -> minecraft.gui.setScreen(new OptionsScreen(this, minecraft.options, minecraft.level != null));
            //- case Client.ACTION_QUIT -> minecraft.stop();
            //- case Client.ACTION_CLOSE -> onClose();
            //- default -> {
            //-     if (code > 100) {
            //-         Friends.chat(minecraft, typing, code);
            //-     } else {
            //-         Friends.action(minecraft, this, code);
            //-     }
            //- }
        //- }
    //- }

    //- @Override
    //- public void onClose() {
        //- // on the title screen there is nothing to go back to
        //- if (minecraft.level != null) {
            //- minecraft.gui.setScreen(parent);
        //- }
    //- }

    //#else
    //- private void run(int code) {
        //- switch (code) {
            //- case Client.ACTION_SINGLEPLAYER -> minecraft.setScreen(new SelectWorldScreen(this));
            //- case Client.ACTION_MULTIPLAYER -> minecraft.setScreen(new JoinMultiplayerScreen(this));
            //- case Client.ACTION_OPTIONS -> minecraft.setScreen(new OptionsScreen(this, minecraft.options, minecraft.level != null));
            //- case Client.ACTION_QUIT -> minecraft.stop();
            //- case Client.ACTION_CLOSE -> onClose();
            //- default -> {
            //-     if (code > 100) {
            //-         Friends.chat(minecraft, typing, code);
            //-     } else {
            //-         Friends.action(minecraft, this, code);
            //-     }
            //- }
        //- }
    //- }

    //- @Override
    //- public void onClose() {
        //- // on the title screen there is nothing to go back to
        //- if (minecraft.level != null) {
            //- minecraft.setScreen(parent);
        //- }
    //- }

    //#endif
    //#endif

    @Override
    public boolean isPauseScreen() {
        return false;
    }
}
