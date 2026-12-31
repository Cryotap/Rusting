package dev.rusting.mixin;

import net.minecraft.client.Camera;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.gen.Invoker;

/** The field of view the game is drawing with, sprinting and zoom included. */
@Mixin(GameRenderer.class)
public interface FovInvoker {
    @Invoker("getFov")
    //#if >=1.21.2
    //- float rusting$fov(Camera camera, float partialTick, boolean useSetting);
    //#else
    double rusting$fov(Camera camera, float partialTick, boolean useSetting);
    //#endif
}
