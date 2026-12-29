package dev.rusting.mc;

import com.mojang.blaze3d.vertex.PoseStack;
import com.mojang.blaze3d.vertex.VertexConsumer;
import dev.rusting.Client;
import net.minecraft.client.model.geom.ModelPart;
import net.minecraft.client.renderer.texture.OverlayTexture;
import net.minecraft.client.renderer.entity.layers.RenderLayer;
import net.minecraft.resources.ResourceLocation;
import org.slf4j.LoggerFactory;
//#if >=26.1
//- import net.fabricmc.fabric.api.client.rendering.v1.LivingEntityRenderLayerRegistrationCallback;
//#else
import net.fabricmc.fabric.api.client.rendering.v1.LivingEntityFeatureRendererRegistrationCallback;
//#endif
//#if >=1.21.11
//- import net.minecraft.client.model.player.PlayerModel;
//- import net.minecraft.client.renderer.rendertype.RenderType;
//- import net.minecraft.client.renderer.rendertype.RenderTypes;
//#else
import net.minecraft.client.model.PlayerModel;
import net.minecraft.client.renderer.RenderType;
//#endif
//#if >=1.21.9
//- import net.minecraft.client.Minecraft;
//- import net.minecraft.client.renderer.SubmitNodeCollector;
//- import net.minecraft.client.renderer.entity.player.AvatarRenderer;
//- import net.minecraft.client.renderer.entity.state.AvatarRenderState;
//#else
import net.minecraft.client.renderer.MultiBufferSource;
import net.minecraft.client.renderer.entity.player.PlayerRenderer;
//#if >=1.21.2
//- import net.minecraft.client.Minecraft;
//- import net.minecraft.client.renderer.entity.state.PlayerRenderState;
//#else
import net.minecraft.client.player.AbstractClientPlayer;
//#endif
//#endif

/** Draws the solid cosmetics on the player, following head, body and limbs. */
final class Wardrobe {
    private static final ResourceLocation WHITE =
            ResourceLocation.fromNamespaceAndPath("rusting", "textures/white.png");
    private static final int FULL_BRIGHT = 0xf000f0;

    static void register() {
        //#if >=26.1
        //- LivingEntityRenderLayerRegistrationCallback.EVENT.register((type, renderer, helper, context) -> {
        //#else
        LivingEntityFeatureRendererRegistrationCallback.EVENT.register((type, renderer, helper, context) -> {
        //#endif
            //#if >=1.21.9
            //- if (renderer instanceof AvatarRenderer<?> player) {
            //#else
            if (renderer instanceof PlayerRenderer player) {
            //#endif
                helper.register(new Layer(player));
                // in the game log, so a missing cosmetic can be traced
                LoggerFactory.getLogger("rusting").info("Cosmetic layer added to {}", renderer.getClass().getSimpleName());
            }
        });
    }

    private static RenderType type() {
        //#if >=26.1
        //- return RenderTypes.entityCutout(WHITE);
        //#else
        //#if >=1.21.11
        //- return RenderTypes.entityCutoutNoCull(WHITE);
        //#else
        return RenderType.entityCutoutNoCull(WHITE);
        //#endif
        //#endif
    }

    private static ModelPart part(PlayerModel
            //#if <1.21.2
            <?>
            //#endif
            model, int which) {
        return switch (which) {
            case 0 -> model.head;
            case 1 -> model.body;
            case 2 -> model.rightArm;
            case 3 -> model.leftArm;
            case 4 -> model.rightLeg;
            default -> model.leftLeg;
        };
    }

    /** The quads in {@code [from, to)} all belong to the part the pose is already at. */
    private static void draw(PoseStack.Pose pose, VertexConsumer out, float[] q, int from, int to, int light) {
        for (int at = from; at < to; at += Client.STRIDE) {
            int color = 0xff000000 | (int) q[at + 2];
            int lit = q[at + 1] != 0 ? FULL_BRIGHT : light;
            for (int c = 0; c < 4; c++) {
                int v = at + 6 + c * 3;
                // model space has y pointing down and the face towards -z
                out.addVertex(pose, q[v] / 16, -q[v + 1] / 16, -q[v + 2] / 16)
                        .setColor(color)
                        .setUv(0.5f, 0.5f)
                        .setOverlay(OverlayTexture.NO_OVERLAY)
                        .setLight(lit)
                        .setNormal(pose, q[at + 3], -q[at + 4], -q[at + 5]);
            }
        }
    }

    /** Where the run of quads for one part ends. */
    private static int run(float[] q, int from) {
        int to = from;
        while (to < q.length && q[to] == q[from]) {
            to += Client.STRIDE;
        }
        return to;
    }

    //#if >=1.21.9
    //- private static final class Layer extends RenderLayer<AvatarRenderState, PlayerModel> {
        //- Layer(AvatarRenderer<?> parent) {
            //- super(parent);
        //- }
//-
        //- @Override
        //- public void submit(PoseStack pose, SubmitNodeCollector collector, int light, AvatarRenderState state,
                //- float yaw, float pitch) {
            //- var level = Minecraft.getInstance().level;
            //- var entity = level == null || state.isInvisible ? null : level.getEntity(state.id);
            //- float[] quads = entity == null ? null : RustingMod.client.outfit(entity.getUUID());
            //- if (quads == null) {
                //- return;
            //- }
            //- for (int from = 0, to; from < quads.length; from = to) {
                //- to = run(quads, from);
                //- int start = from, end = to;
                //- pose.pushPose();
                //- part(getParentModel(), (int) quads[from]).translateAndRotate(pose);
                //- collector.submitCustomGeometry(pose, type(),
                        //- (at, out) -> draw(at, out, quads, start, end, light));
                //- pose.popPose();
            //- }
        //- }
    //- }
    //#else
    //#if >=1.21.2
    //- private static final class Layer extends RenderLayer<PlayerRenderState, PlayerModel> {
        //- Layer(PlayerRenderer parent) {
            //- super(parent);
        //- }
//-
        //- @Override
        //- public void render(PoseStack pose, MultiBufferSource buffers, int light, PlayerRenderState state,
                //- float yaw, float pitch) {
            //- var level = Minecraft.getInstance().level;
            //- var entity = level == null || state.isInvisible ? null : level.getEntity(state.id);
            //- if (entity != null) {
                //- wear(getParentModel(), pose, buffers, light, RustingMod.client.outfit(entity.getUUID()));
            //- }
        //- }
    //- }
    //#else
    private static final class Layer extends RenderLayer<AbstractClientPlayer, PlayerModel<AbstractClientPlayer>> {
        Layer(PlayerRenderer parent) {
            super(parent);
        }

        @Override
        public void render(PoseStack pose, MultiBufferSource buffers, int light, AbstractClientPlayer player,
                float swing, float amount, float partial, float age, float yaw, float pitch) {
            if (!player.isInvisible()) {
                wear(getParentModel(), pose, buffers, light, RustingMod.client.outfit(player.getUUID()));
            }
        }
    }
    //#endif

    private static void wear(PlayerModel
            //#if <1.21.2
            <?>
            //#endif
            model, PoseStack pose, MultiBufferSource buffers, int light, float[] quads) {
        if (quads == null) {
            return;
        }
        VertexConsumer out = buffers.getBuffer(type());
        for (int from = 0, to; from < quads.length; from = to) {
            to = run(quads, from);
            pose.pushPose();
            part(model, (int) quads[from]).translateAndRotate(pose);
            draw(pose.last(), out, quads, from, to, light);
            pose.popPose();
        }
    }
    //#endif
}
