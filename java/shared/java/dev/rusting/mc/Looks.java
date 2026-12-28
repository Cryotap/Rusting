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

/** Swaps the cloak and, for yourself only, the skin. Nothing leaves this machine. */
public final class Looks {
    private static ResourceLocation cape;
    private static ResourceLocation skin;
    private static boolean skinTried;

    public static PlayerSkin apply(AbstractClientPlayer player, PlayerSkin original) {
        var client = RustingMod.client;
        if (client == null) {
            return original;
        }
        boolean self = player == Minecraft.getInstance().player;
        ResourceLocation body = self && client.wantsSkin() ? skin() : null;
        ResourceLocation cloak = client.wantsCape(player.getUUID(), self) ? cape() : null;
        if (body == null && cloak == null) {
            return original;
        }
        //#if >=1.21.9
        //- return new PlayerSkin(body != null ? new ClientAsset.ResourceTexture(body, body) : original.body(),
                //- cloak != null ? new ClientAsset.ResourceTexture(cloak, cloak) : original.cape(),
                //- original.elytra(), original.model(), original.secure());
        //#else
        return new PlayerSkin(body != null ? body : original.texture(), original.textureUrl(),
                cloak != null ? cloak : original.capeTexture(), original.elytraTexture(),
                original.model(), original.secure());
        //#endif
    }

    private static ResourceLocation cape() {
        if (cape == null) {
            byte[] rgba = RustingMod.client.capeTexture();
            NativeImage image = new NativeImage(64, 32, true);
            for (int i = 0; i + 3 < rgba.length; i += 4) {
                int abgr = (rgba[i + 3] & 255) << 24 | (rgba[i + 2] & 255) << 16 | (rgba[i + 1] & 255) << 8 | rgba[i] & 255;
                //#if >=1.21.2
                //- // newer games take the channels in the other order
                //- int argb = abgr & 0xff00ff00 | (abgr & 0xff) << 16 | abgr >> 16 & 0xff;
                //- image.setPixel(i / 4 % 64, i / 4 / 64, argb);
                //#else
                image.setPixelRGBA(i / 4 % 64, i / 4 / 64, abgr);
                //#endif
            }
            cape = register("cape", image);
        }
        return cape;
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
