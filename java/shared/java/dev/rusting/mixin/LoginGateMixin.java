package dev.rusting.mixin;

import dev.rusting.Hosting;
import net.minecraft.network.chat.Component;
import net.minecraft.server.players.PlayerList;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

import java.net.SocketAddress;

/**
 * Turns strangers away from an invited world before they are let in. By this
 * point Mojang has confirmed who they are.
 */
@Mixin(PlayerList.class)
abstract class LoginGateMixin {
    @Inject(method = "canPlayerLogin", at = @At("HEAD"), cancellable = true)
    //#if >=26.1
    //- private void rusting$friendsOnly(SocketAddress from, net.minecraft.server.players.NameAndId who,
    //#else
    private void rusting$friendsOnly(SocketAddress from, com.mojang.authlib.GameProfile who,
    //#endif
            CallbackInfoReturnable<Component> info) {
        //#if >=1.21.9
        //- if (!Hosting.admits(who.id())) {
        //#else
        if (!Hosting.admits(who.getId())) {
        //#endif
            info.setReturnValue(Component.literal("This world is only open to the host's friends."));
        }
    }
}
