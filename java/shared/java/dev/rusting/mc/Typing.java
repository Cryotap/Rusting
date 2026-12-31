package dev.rusting.mc;

import net.minecraft.client.gui.Font;
import net.minecraft.client.gui.components.EditBox;
//#if >=26.1
//- import net.minecraft.client.gui.GuiGraphicsExtractor;
//#else
import net.minecraft.client.gui.GuiGraphics;
//#endif
import net.minecraft.network.chat.Component;

/**
 * The text boxes of the messages page. The Rust side says where one belongs
 * each frame; the game's own box does the typing, so paste, selection and
 * input methods all behave as they do everywhere else.
 */
final class Typing {
    static final int MESSAGE = 1;
    static final int USERNAME = 2;

    private final EditBox[] boxes = new EditBox[2];
    private final boolean[] wanted = new boolean[2];

    Typing(Font font) {
        boxes[0] = box(font, "Message", 200);
        boxes[1] = box(font, "Username", 16);
    }

    private static EditBox box(Font font, String label, int longest) {
        EditBox box = new EditBox(font, 0, 0, 100, 14, Component.literal(label));
        box.setMaxLength(longest);
        box.setVisible(false);
        return box;
    }

    EditBox[] boxes() {
        return boxes;
    }

    void begin() {
        wanted[0] = wanted[1] = false;
    }

    /** True if the box has only now appeared, so it should take the keyboard. */
    boolean place(int kind, int x, int y, int width) {
        if (kind != MESSAGE && kind != USERNAME) {
            return false;
        }
        EditBox box = boxes[kind - 1];
        boolean fresh = !box.isVisible();
        box.setX(x);
        box.setY(y);
        box.setWidth(width);
        box.setVisible(true);
        wanted[kind - 1] = true;
        return fresh;
    }

    /** Draws the boxes asked for this frame and puts the others away. */
    //#if >=26.1
    //- void draw(GuiGraphicsExtractor graphics, int mouseX, int mouseY, float delta) {
    //#else
    void draw(GuiGraphics graphics, int mouseX, int mouseY, float delta) {
    //#endif
        for (int i = 0; i < boxes.length; i++) {
            boxes[i].setVisible(wanted[i]);
            if (!wanted[i]) {
                boxes[i].setFocused(false);
                continue;
            }
            //#if >=26.4
            //- boxes[i].extractRenderState(graphics);
            //#else
            //#if >=26.1
            //- boxes[i].extractRenderState(graphics, mouseX, mouseY, delta);
            //#else
            boxes[i].render(graphics, mouseX, mouseY, delta);
            //#endif
            //#endif
        }
    }

    boolean over(double x, double y) {
        for (EditBox box : boxes) {
            if (box.isVisible() && box.isMouseOver(x, y)) {
                return true;
            }
        }
        return false;
    }

    /** The kind of box being typed in, or 0. */
    int focused() {
        for (int i = 0; i < boxes.length; i++) {
            if (boxes[i].isVisible() && boxes[i].isFocused()) {
                return i + 1;
            }
        }
        return 0;
    }

    String text(int kind) {
        return boxes[kind - 1].getValue();
    }

    void clear(int kind) {
        boxes[kind - 1].setValue("");
    }
}
