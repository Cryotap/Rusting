package dev.rusting.mc;

import dev.rusting.Client;
import net.minecraft.client.Minecraft;
import net.minecraft.world.entity.LivingEntity;
import net.minecraft.world.entity.decoration.ArmorStand;
//#if <26.1
import dev.rusting.mixin.FovInvoker;
//#endif

/** Tells the Rust side where the camera is and which living things it can see. */
final class Sights {
    private static final double REACH = 32;
    /** Health and damage are only drawn this close, eye to hitbox. */
    private static final double NEAR = 3;

    static void look(Minecraft mc, Client client) {
        if (!(client.damage() || client.xray() || client.schemView()) || mc.player == null || mc.level == null) {
            client.view(0, 0, 0, 0, 0, 0);
            return;
        }
        float partial;
        //#if >=26.4
        //- var camera = mc.gameRenderer.mainCamera();
        //#else
        //#if >=26.2
        //- var camera = mc.gameRenderer.mainCamera();
        //#else
        var camera = mc.gameRenderer.getMainCamera();
        //#endif
        //#endif
        //#if >=26.1
        //- partial = camera.getCameraEntityPartialTicks(mc.getDeltaTracker());
        //- var eye = camera.position();
        //- client.view(eye.x, eye.y, eye.z, camera.yRot(), camera.xRot(), camera.getFov());
        //#else
        partial = camera.getPartialTickTime();
        // the setting stands in should the game's own figure be out of reach
        float fov = (Object) mc.gameRenderer instanceof FovInvoker renderer
                ? (float) renderer.rusting$fov(camera, partial, true) : mc.options.fov().get();
        //#if >=1.21.11
        //- var eye = camera.position();
        //- client.view(eye.x, eye.y, eye.z, camera.yRot(), camera.xRot(), fov);
        //#else
        var eye = camera.getPosition();
        client.view(eye.x, eye.y, eye.z, camera.getYRot(), camera.getXRot(), fov);
        //#endif
        //#endif
        if (!client.damage()) {
            return;
        }
        for (var entity : mc.level.entitiesForRendering()) {
            // only what you could see anyway: nothing hidden, nothing through walls
            if (!(entity instanceof LivingEntity alive) || entity == mc.player || entity instanceof ArmorStand
                    || alive.isRemoved() || alive.isInvisible() || mc.player.distanceToSqr(alive) > REACH * REACH
                    || !mc.player.hasLineOfSight(alive)) {
                continue;
            }
            var at = alive.getPosition(partial);
            client.mob(alive.getId(), at.x, at.y + alive.getBbHeight() + 0.3, at.z, alive.getHealth(),
                    alive.getMaxHealth(),
                    alive.getBoundingBox().distanceToSqr(mc.player.getEyePosition(partial)) <= NEAR * NEAR);
        }
    }
}
