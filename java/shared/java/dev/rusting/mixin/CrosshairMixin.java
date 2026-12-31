package dev.rusting.mixin;

import dev.rusting.mc.RustingMod;
//#if >=1.21
import net.minecraft.client.DeltaTracker;
//#endif
//#if >=26.1
//- import net.minecraft.client.gui.GuiGraphicsExtractor;
//#else
import net.minecraft.client.gui.GuiGraphics;
//#endif
import org.spongepowered.asm.mixin.Mixin;
import org.spongepowered.asm.mixin.injection.At;
import org.spongepowered.asm.mixin.injection.Inject;
import org.spongepowered.asm.mixin.injection.callback.CallbackInfo;

/** Holds back the game's crosshair while ours is drawn in its place. */
//#if >=26.2
//- @Mixin(net.minecraft.client.gui.Hud.class)
//#else
@Mixin(net.minecraft.client.gui.Gui.class)
//#endif
abstract class CrosshairMixin {
    //#if >=26.4
    //- @Inject(method = "extractCrosshair", at = @At("HEAD"), cancellable = true)
    //- private void rusting$crosshair(GuiGraphicsExtractor graphics, CallbackInfo info) {
    //#else
    //#if >=26.1
    //- @Inject(method = "extractCrosshair", at = @At("HEAD"), cancellable = true)
    //- private void rusting$crosshair(GuiGraphicsExtractor graphics, DeltaTracker delta, CallbackInfo info) {
    //#else
    @Inject(method = "renderCrosshair", at = @At("HEAD"), cancellable = true)
    private void rusting$crosshair(GuiGraphics graphics, DeltaTracker delta, CallbackInfo info) {
    //#endif
    //#endif
        if (RustingMod.client != null && RustingMod.client.ownCrosshair()) {
            info.cancel();
        }
    }
}
