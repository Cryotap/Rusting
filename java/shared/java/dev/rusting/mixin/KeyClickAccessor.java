package dev.rusting.mixin;

import net.minecraft.client.KeyMapping;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Accessor;

/** How many presses of a key the game has yet to act on. */
@Mixin(KeyMapping.class)
public interface KeyClickAccessor {
    @Accessor("clickCount")
    int rusting$clicks();

    @Accessor("clickCount")
    void rusting$setClicks(int clicks);
}
