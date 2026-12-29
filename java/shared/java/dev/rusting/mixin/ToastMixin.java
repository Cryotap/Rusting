package dev.rusting.mixin;

import dev.rusting.mc.Overlays;
import net.minecraft.client.Minecraft;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/**
 * Holds back tips and achievements while our pages are open. They are only not
 * drawn, so they still show once the page is closed.
 */
//#if >=1.21.2
//- @Mixin(net.minecraft.client.gui.components.toasts.ToastManager.class)
//#else
@Mixin(net.minecraft.client.gui.components.toasts.ToastComponent.class)
//#endif
abstract class ToastMixin {
    //#if >=26.1
    //- @Inject(method = "extractRenderState", at = @At("HEAD"), cancellable = true)
    //#else
    @Inject(method = "render", at = @At("HEAD"), cancellable = true)
    //#endif
    private void rusting$keepPagesClear(CallbackInfo info) {
        if (Overlays.covered(Minecraft.getInstance())) {
            info.cancel();
        }
    }
}
