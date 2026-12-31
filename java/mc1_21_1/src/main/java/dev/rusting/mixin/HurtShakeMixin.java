package dev.rusting.mixin;

import dev.rusting.mc.RustingMod;
import net.minecraft.client.renderer.GameRenderer;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

@Mixin(GameRenderer.class)
abstract class HurtShakeMixin {
    @Inject(method = "bobHurt", at = @At("HEAD"), cancellable = true)
    private void rusting$steady(CallbackInfo info) {
        if (RustingMod.client != null && RustingMod.client.noHurtShake()) {
            info.cancel();
        }
    }
}
