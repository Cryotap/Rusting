package dev.rusting.mixin;

import dev.rusting.mc.RustingMod;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(GameRenderer.class)
abstract class ZoomMixin {
    @Inject(method = "getFov", at = @At("RETURN"), cancellable = true)
    //#if >=1.21.2
    //- private void rusting$zoom(CallbackInfoReturnable<Float> info) {
    //#else
    private void rusting$zoom(CallbackInfoReturnable<Double> info) {
    //#endif
        if (RustingMod.client != null) {
            float divisor = RustingMod.client.zoomDivisor(RustingMod.zoomKey.isDown());
            info.setReturnValue(info.getReturnValue() / divisor);
        }
    }
}
