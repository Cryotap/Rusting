package dev.rusting.mixin;

import dev.rusting.mc.RustingMod;
import net.minecraft.client.Camera;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(Camera.class)
abstract class ZoomMixin {
    @Inject(method = "calculateFov", at = @At("RETURN"), cancellable = true)
    private void rusting$zoom(CallbackInfoReturnable<Float> info) {
        if (RustingMod.client != null) {
            float divisor = RustingMod.client.zoomDivisor(RustingMod.zoomKey.isDown());
            info.setReturnValue(info.getReturnValue() / divisor);
        }
    }
}
