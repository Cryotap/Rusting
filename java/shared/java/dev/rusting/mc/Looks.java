package dev.rusting.mc;
// 26.4 replaced the texture system; skins and capes are not ported to it yet
//#if <26.4

import com.mojang.blaze3d.platform.NativeImage;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.texture.DynamicTexture;
//#if >=1.21.9
//- import net.minecraft.core.ClientAsset;
//- import net.minecraft.world.entity.player.PlayerSkin;
//#else
import net.minecraft.client.resources.PlayerSkin;
//#endif
import net.minecraft.resources.ResourceLocation;

import java.io.InputStream;
import java.nio.file.Files;
import java.nio.file.Path;

/** Swaps your own skin for a local file. Nothing leaves this machine. */
public final class Looks {
    private static ResourceLocation skin;
    private static boolean skinTried;

    public static PlayerSkin apply(AbstractClientPlayer player, PlayerSkin original) {
        var client = RustingMod.client;
        if (client == null) {
            return original;
        }
        boolean self = player == Minecraft.getInstance().player;
        ResourceLocation body = self && client.wantsSkin() ? skin() : null;
        if (body == null) {
            return original;
        }
        //#if >=1.21.9
        //- return new PlayerSkin(new ClientAsset.ResourceTexture(body, body),
                //- original.cape(),
                //- original.elytra(), original.model(), original.secure());
        //#else
        return new PlayerSkin(body, original.textureUrl(),
                original.capeTexture(), original.elytraTexture(),
                original.model(), original.secure());
        //#endif
    }

    /** Reads config/rusting/skin.png once per launch. */
    private static ResourceLocation skin() {
        if (!skinTried) {
            skinTried = true;
            Path file = FabricLoader.getInstance().getConfigDir().resolve("rusting/skin.png");
            try (InputStream stream = Files.newInputStream(file)) {
                NativeImage image = NativeImage.read(stream);
                if (image.getWidth() == 64 && image.getHeight() == 64) {
                    skin = register("skin", image);
                } else {
                    image.close();
                }
            } catch (java.io.IOException e) {
                // no custom skin
            }
        }
        return skin;
    }

    private static ResourceLocation register(String name, NativeImage image) {
        ResourceLocation id = ResourceLocation.fromNamespaceAndPath("rusting", name);
        //#if >=1.21.5
        //- Minecraft.getInstance().getTextureManager().register(id, new DynamicTexture(() -> "rusting/" + name, image));
        //#else
        Minecraft.getInstance().getTextureManager().register(id, new DynamicTexture(image));
        //#endif
        return id;
    }
}
//#endif
