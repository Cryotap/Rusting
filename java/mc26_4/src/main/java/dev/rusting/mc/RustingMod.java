package dev.rusting.mc;

import com.mojang.blaze3d.platform.InputConstants;
import dev.rusting.Canvas;
import dev.rusting.Client;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.keymapping.v1.KeyMappingHelper;
import net.fabricmc.fabric.api.client.rendering.v1.hud.HudElementRegistry;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.KeyMapping;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.client.player.AbstractClientPlayer;
import net.minecraft.client.player.LocalPlayer;
import net.minecraft.world.effect.MobEffectInstance;
import net.minecraft.core.component.DataComponents;
import net.minecraft.core.particles.DustParticleOptions;
import net.minecraft.world.effect.MobEffects;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.Items;
import net.minecraft.world.level.Level;
import net.minecraft.resources.Identifier;
import net.minecraft.world.entity.EquipmentSlot;
import net.minecraft.world.item.ItemStack;
import org.slf4j.LoggerFactory;

import java.util.ArrayList;
import java.util.List;

public final class RustingMod implements ClientModInitializer {
    static final EquipmentSlot[] ARMOR = {EquipmentSlot.HEAD, EquipmentSlot.CHEST, EquipmentSlot.LEGS, EquipmentSlot.FEET};

    public static Client client;
    public static KeyMapping zoomKey;
    private static KeyMapping stopwatchKey;
    private static KeyMapping bookmarkKey;
    // counting the inventory every frame is wasted work, so these last one tick
    private static List<Client.Effect> effectsNow;
    private static Client.Vitals vitalsNow;

    @Override
    public void onInitializeClient() {
        try {
            client = Client.start(FabricLoader.getInstance().getGameDir());
        } catch (Exception | UnsatisfiedLinkError e) {
            // the game must still start without us
            LoggerFactory.getLogger("rusting").error("Rust core failed to load", e);
            return;
        }
        KeyMapping menuKey = KeyMappingHelper.registerKeyMapping(
                new KeyMapping("key.rusting.menu", InputConstants.KEY_RSHIFT, KeyMapping.Category.MISC));

        zoomKey = KeyMappingHelper.registerKeyMapping(
                new KeyMapping("key.rusting.zoom", InputConstants.KEY_C, KeyMapping.Category.MISC));
        stopwatchKey = KeyMappingHelper.registerKeyMapping(
                new KeyMapping("key.rusting.stopwatch", InputConstants.KEY_K, KeyMapping.Category.MISC));
        bookmarkKey = KeyMappingHelper.registerKeyMapping(
                new KeyMapping("key.rusting.bookmark", InputConstants.KEY_B, KeyMapping.Category.MISC));

        Tweaks.register(client);
        Wardrobe.register();
        Guards.register(client);
        Hosted.register();
        Friends.register(client);
        PauseButton.register(client);
        Search.register(client);
        Peek.register(client);
        Radar.register(client);
        Building.register(client);
        Abilities.register(client);
        Scout.register(client);
        Builder.register(client);
        Privacy.register();
        Gamepad.register(client);
        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            Borderless.tick(mc, client.borderless());
            Phone.tick(mc);
            client.identify(mc.getUser().getProfileId());
            client.checkAccount(mc.isDemo(), serverId -> mc.services().sessionService().joinServer(
                    mc.getUser().getProfileId(), mc.getUser().getAccessToken(), serverId));
            // covers quick-play launches that skip the title screen
            if (client.refused() && mc.level != null) {
                mc.stop();
                return;
            }
            //#if >=26.2
            if (mc.gui.screen() instanceof TitleScreen) {
                client.openSettings(false);
                mc.gui.setScreen(new RustingScreen(null));
            }
            //#else
            //- if (mc.screen instanceof TitleScreen) {
                //- client.openSettings(false);
                //- mc.setScreen(new RustingScreen(null));
            //- }
            //#endif
            while (menuKey.consumeClick()) {
                client.openSettings(true);
                //#if >=26.2
                mc.gui.setScreen(new RustingScreen(null));
            }
            tick(mc);
                //#else
                //- mc.setScreen(new RustingScreen(null));
            //- }
            //- tick(mc);
                //#endif
            vitalsNow = null;
        });
        HudElementRegistry.addLast(Identifier.fromNamespaceAndPath("rusting", "hud"),
                //#if >=26.4
                graphics -> hud(Minecraft.getInstance(), new GameCanvas(graphics)));
                //#else
                //- (graphics, delta) -> hud(Minecraft.getInstance(), new GameCanvas(graphics)));
                //#endif
        // ends the current recording; this event can arrive on the network thread
        ClientPlayConnectionEvents.DISCONNECT.register((handler, mc) -> mc.execute(client::flush));
        ClientLifecycleEvents.CLIENT_STOPPING.register(mc -> client.flush());
    }

    private static void hud(Minecraft mc, GameCanvas canvas) {
        LocalPlayer player = mc.player;
        //#if >=26.2
        if (player == null || mc.level == null || mc.gui.hud.isHidden()) {
        //#else
        //- if (player == null || mc.level == null || mc.options.hideGui) {
        //#endif
            return;
        }
        var o = mc.options;
        KeyMapping[] watched = {o.keyUp, o.keyLeft, o.keyDown, o.keyRight, o.keyJump, o.keyAttack, o.keyUse, stopwatchKey, bookmarkKey};
        int keys = 0;
        for (int i = 0; i < watched.length; i++) {
            keys |= watched[i].isDown() ? 1 << i : 0;
        }
        int[] left = new int[4];
        int[] max = new int[4];
        for (int i = 0; i < 4; i++) {
            ItemStack stack = player.getItemBySlot(ARMOR[i]);
            if (stack.isDamageableItem()) {
                max[i] = stack.getMaxDamage();
                left[i] = max[i] - stack.getDamageValue();
            }
        }
        if (vitalsNow == null) {
            effectsNow = effects(player);
            vitalsNow = vitals(mc, player);
        }
        var info = player.connection.getPlayerInfo(player.getUUID());
        Sights.look(mc, client);
        Gamepad.frame(mc, client, canvas, mc.getWindow().getGuiScaledWidth(), mc.getWindow().getGuiScaledHeight());
        client.hud(new Client.Hud(canvas.width(), canvas.height(), mc.getFps(), info == null ? -1 : info.getLatency(),
                player.getX(), player.getY(), player.getZ(), player.getYRot(),
                (int) (mc.level.getOverworldClockTime() % 24000), keys, left, max,
                // no hunger bar in creative or on a mount, so nothing to sit under
                mc.gameMode.canHurtPlayer() && !(player.getVehicle() instanceof net.minecraft.world.entity.LivingEntity)
                        ? player.getFoodData().getSaturationLevel() : -1, effectsNow, vitalsNow),
                Overlays.covered(mc) ? Canvas.hidden(canvas) : canvas);
    }

    private static List<Client.Effect> effects(LocalPlayer player) {
        List<Client.Effect> list = new ArrayList<>();
        for (MobEffectInstance e : player.getActiveEffects()) {
            list.add(new Client.Effect(e.getEffect().value().getDisplayName().getString(),
                    e.isInfiniteDuration() ? -1 : e.getDuration() / 20, e.getAmplifier()));
        }
        return list;
    }

    private static Client.Vitals vitals(Minecraft mc, LocalPlayer player) {
        var inventory = player.getInventory();
        int totems = 0, arrows = 0, free = 0, food = 0;
        // 0-35 are the hotbar and backpack, anything after is worn or off hand
        for (int i = 0; i < inventory.getContainerSize(); i++) {
            ItemStack stack = inventory.getItem(i);
            if (stack.isEmpty()) {
                free += i < 36 ? 1 : 0;
                continue;
            }
            Item item = stack.getItem();
            if (item == Items.TOTEM_OF_UNDYING) {
                totems += stack.getCount();
            } else if (item == Items.ARROW || item == Items.SPECTRAL_ARROW || item == Items.TIPPED_ARROW) {
                arrows += stack.getCount();
            } else if (stack.has(DataComponents.FOOD)) {
                food += stack.getCount();
            }
        }
        ItemStack held = player.getMainHandItem();
        int max = held.isDamageableItem() ? held.getMaxDamage() : 0;
        var where = mc.level.dimension();
        int dimension = where == Level.NETHER ? 1 : where == Level.END ? 2 : 0;
        return new Client.Vitals(player.getHealth(), player.getMaxHealth(), player.getFoodData().getFoodLevel(),
                player.getAirSupply(), player.getMaxAirSupply(), dimension, (int) (mc.level.getOverworldClockTime() / 24000),
                max > 0 ? max - held.getDamageValue() : 0, max, totems, arrows, free, food,
                player.hasEffect(MobEffects.FIRE_RESISTANCE), kit(mc, player));
    }

    private static Client.Kit kit(Minecraft mc, LocalPlayer player) {
        var inventory = player.getInventory();
        Item holding = player.getMainHandItem().getItem();
        int held = 0, torches = 0, pearls = 0, rockets = 0, gapples = 0;
        for (int i = 0; i < inventory.getContainerSize(); i++) {
            ItemStack stack = inventory.getItem(i);
            if (stack.isEmpty()) {
                continue;
            }
            Item item = stack.getItem();
            int n = stack.getCount();
            held += item == holding ? n : 0;
            torches += item == Items.TORCH || item == Items.SOUL_TORCH ? n : 0;
            pearls += item == Items.ENDER_PEARL ? n : 0;
            rockets += item == Items.FIREWORK_ROCKET ? n : 0;
            gapples += item == Items.GOLDEN_APPLE || item == Items.ENCHANTED_GOLDEN_APPLE ? n : 0;
        }
        ItemStack chest = player.getItemBySlot(EquipmentSlot.CHEST);
        int glide = chest.getItem() == Items.ELYTRA
                ? Math.max(0, chest.getMaxDamage() - chest.getDamageValue() - 1) : -1;
        Runtime runtime = Runtime.getRuntime();
        String biome = mc.level.getBiome(player.blockPosition()).unwrapKey()
                .map(k -> k.identifier().getPath()).orElse("");
        return new Client.Kit(player.experienceLevel, player.experienceProgress, held, torches, pearls, rockets,
                gapples, glide, mc.level.isRaining(), mc.level.isThundering(), player.isSleeping(),
                player.getOffhandItem().getItem() == Items.TOTEM_OF_UNDYING,
                (int) ((runtime.totalMemory() - runtime.freeMemory()) >> 20), (int) (runtime.maxMemory() >> 20),
                biome);
    }

    private static void tick(Minecraft mc) {
        if (mc.player == null || mc.level == null || mc.isPaused()) {
            return;
        }
        List<Client.Actor> actors = new ArrayList<>();
        actors.add(actor(mc.player));
        for (AbstractClientPlayer other : mc.level.players()) {
            // invisible players must stay invisible, cosmetics included
            if (other != mc.player && !other.isInvisible() && other.distanceToSqr(mc.player) < 48 * 48) {
                actors.add(actor(other));
            }
        }
        var level = mc.level;
        client.tick(!mc.options.getCameraType().isFirstPerson(), actors, () -> mc.getUser().getAccessToken(),
                new dev.rusting.Canvas() {
                    @Override
                    public void particle(double x, double y, double z, int rgb, float scale) {
                        level.addParticle(new DustParticleOptions(rgb, scale), x, y, z, 0, 0, 0);
                    }
                });
    }

    private static Client.Actor actor(AbstractClientPlayer p) {
        return new Client.Actor(p.getUUID(), p.getX(), p.getY(), p.getZ(), p.yBodyRot);
    }
}
