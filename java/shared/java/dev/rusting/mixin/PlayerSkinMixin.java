package dev.rusting.mixin;
// 26.4 replaced the texture system; skins and capes are not ported to it yet
//#if <26.4

import dev.rusting.mc.Looks;
import net.minecraft.client.player.AbstractClientPlayer;
//#if >=1.21.9
//- import net.minecraft.world.entity.player.PlayerSkin;
//#else
import net.minecraft.client.resources.PlayerSkin;
//#endif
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
//#endif
