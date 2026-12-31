package dev.rusting.mixin;

import net.minecraft.client.gui.screens.inventory.AbstractContainerScreen;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/** Where a container window sits on screen, so matching slots can be marked. */
@Mixin(AbstractContainerScreen.class)
public interface ContainerAccessor {
    @Accessor("leftPos")
    int rusting$left();

    @Accessor("topPos")
    int rusting$top();

    @Accessor("hoveredSlot")
    net.minecraft.world.inventory.Slot rusting$hovered();
}
