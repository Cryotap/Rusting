package dev.rusting.mixin;

import dev.rusting.mc.Looks;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.resources.PlayerSkin;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

@Mixin(AbstractClientPlayer.class)
abstract class PlayerSkinMixin {
    @Inject(method = "getSkin", at = @At("RETURN"), cancellable = true)
    private void rusting$skin(CallbackInfoReturnable<PlayerSkin> info) {
        info.setReturnValue(Looks.apply((AbstractClientPlayer) (Object) this, info.getReturnValue()));
    }
}
