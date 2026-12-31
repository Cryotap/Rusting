package dev.rusting.mixin;

import dev.rusting.Mask;
import net.minecraft.network.chat.Component;
import net.minecraft.network.chat.MutableComponent;
import net.minecraft.world.scores.PlayerTeam;
import net.minecraft.world.scores.Team;
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfoReturnable;

/** Sidebar lines and name tags are put together here, lobby codes included. */
@Mixin(PlayerTeam.class)
abstract class TeamMixin {
    @Inject(method = "formatNameForTeam", at = @At("RETURN"), cancellable = true)
    private static void rusting$cover(Team team, Component name, CallbackInfoReturnable<MutableComponent> info) {
        if (Mask.active) {
            String covered = Mask.cover(info.getReturnValue().getString());
            if (covered != null) {
                info.setReturnValue(Component.literal(covered));
            }
        }
    }
}
