package dev.rusting.mc;

import com.mojang.blaze3d.platform.NativeImage;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.renderer.texture.DynamicTexture;
import net.minecraft.client.resources.PlayerSkin;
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
        return new PlayerSkin(body != null ? body : original.texture(), original.textureUrl(),
                cloak != null ? cloak : original.capeTexture(), original.elytraTexture(),
                original.model(), original.secure());
    }

    private static ResourceLocation cape() {
        if (cape == null) {
            byte[] rgba = RustingMod.client.capeTexture();
            NativeImage image = new NativeImage(64, 32, true);
            for (int i = 0; i + 3 < rgba.length; i += 4) {
                int abgr = (rgba[i + 3] & 255) << 24 | (rgba[i + 2] & 255) << 16 | (rgba[i + 1] & 255) << 8 | rgba[i] & 255;
                image.setPixelRGBA(i / 4 % 64, i / 4 / 64, abgr);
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
        Minecraft.getInstance().getTextureManager().register(id, new DynamicTexture(image));
        return id;
    }
}
