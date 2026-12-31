package dev.rusting.mixin;

import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/** The pause the game leaves between one right click and the next. */
@Mixin(Minecraft.class)
public interface PlaceDelayAccessor {
    @Accessor("rightClickDelay")
    void rusting$setRightClickDelay(int ticks);
}
