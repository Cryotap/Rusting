package dev.rusting.mc;

import dev.rusting.ChatView;
import dev.rusting.Client;
import dev.rusting.Hosting;
import dev.rusting.p2p.Presence;
import dev.rusting.p2p.Social;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.client.networking.v1.ClientPlayConnectionEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.ConnectScreen;
import net.minecraft.client.gui.screens.Screen;
import net.minecraft.client.multiplayer.ServerData;
import net.minecraft.client.multiplayer.resolver.ServerAddress;
import net.minecraft.client.resources.sounds.SimpleSoundInstance;
import net.minecraft.sounds.SoundEvents;
import net.minecraft.util.HttpUtil;
import net.minecraft.world.level.storage.LevelResource;

import java.net.InetAddress;
import java.net.UnknownHostException;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/** What the friends page does to the game: open the world, or join one. */
final class Friends {
    private static Social social;
    private static Client core;
    private static boolean allowed = true;
    private static int age;
    /** Set while we wait for the router to tell us our address. */
    private static boolean opening;

    /** Set when a world of yours starts, until it has been reopened or left alone. */
    private static volatile boolean starting;

    static void register(Client client) {
        core = client;
        // before the first tick in the new world, not after it
        ClientPlayConnectionEvents.JOIN.register((handler, sender, mc) -> mc.execute(() -> {
            guard(mc, client);
            warnAboutJavaMods(mc, client);
        }));
        ServerLifecycleEvents.SERVER_STARTED.register(server -> starting = true);
        ClientTickEvents.END_CLIENT_TICK.register(mc -> {
            if (social == null) {
                var user = mc.getUser();
                social = client.friends(FabricLoader.getInstance().getGameDir(), user.getProfileId(), user.getName());
                certificate(mc, client);
            }
            listen(mc, client);
            guard(mc, client);
            reopen(mc, client);
        });
        ServerLifecycleEvents.SERVER_STOPPING.register(server -> {
            opening = false;
            if (social != null) {
                social.open(null);
            }
        });
    }

    /** Lets friend requests be signed as this account. */
    private static void certificate(Minecraft mc, Client client) {
        var pair = mc.getProfileKeyPairManager().prepareKeyPair();
        client.playerKeys(() -> pair.getNow(java.util.Optional.empty()).map(keys -> {
            var data = keys.publicKey().data();
            return new dev.rusting.p2p.Certificates.Own(data.expiresAt().toEpochMilli(), data.key().getEncoded(),
                    data.keySignature(), keys.privateKey());
        }).orElse(null));
    }

    /** Anyone else in the world, or about to be, turns the bannable features off. */
    private static void guard(Minecraft mc, Client client) {
        var own = mc.getSingleplayerServer();
        client.shared(mc.getCurrentServer() != null || mc.level != null && own == null
                || own != null && own.isPublished());
    }

    /** Java mods cannot be unloaded mid game, so the player is told instead. */
    private static void warnAboutJavaMods(Minecraft mc, Client client) {
        if (mc.getSingleplayerServer() != null) {
            return;
        }
        List<String> loaded = new ArrayList<>();
        for (String id : new String[] {"mousetweaks", "nochatreports"}) {
            FabricLoader.getInstance().getModContainer(id).ifPresent(mod -> loaded.add(mod.getMetadata().getName()));
        }
        if (!loaded.isEmpty()) {
            client.flash("Still on, turn off under Mods and restart: " + String.join(", ", loaded), 200);
        }
    }

    /** A world you left joinable is joinable again when you come back to it. */
    private static void reopen(Minecraft mc, Client client) {
        var server = mc.getSingleplayerServer();
        if (!starting || social == null || server == null || mc.player == null) {
            return;
        }
        starting = false;
        if (remembered().contains(worldKey(mc)) && !social.isOpen() && !opening) {
            toggle(mc);
            client.flash("Making this world joinable again, as you left it", 100);
        }
    }

    private static Path memory() {
        return FabricLoader.getInstance().getGameDir().resolve("rusting-joinable.txt");
    }

    private static String worldKey(Minecraft mc) {
        return mc.getSingleplayerServer().getWorldPath(LevelResource.ROOT).toAbsolutePath().normalize().toString();
    }

    private static List<String> remembered() {
        try {
            return Files.readAllLines(memory(), StandardCharsets.UTF_8);
        } catch (IOException none) {
            return List.of();
        }
    }

    /** Kept outside the world folder, so a downloaded world cannot ask to be opened. */
    private static void remember(Minecraft mc, boolean joinable) {
        if (mc.getSingleplayerServer() == null) {
            return;
        }
        String world = worldKey(mc);
        List<String> worlds = new ArrayList<>(remembered());
        worlds.remove(world);
        if (joinable) {
            worlds.add(world);
        }
        try {
            Files.write(memory(), worlds, StandardCharsets.UTF_8);
        } catch (IOException e) {
            social.note("Could not remember that this world is joinable.");
        }
    }

    /** Says so when something has arrived, and keeps to the account's chat setting. */
    private static void listen(Minecraft mc, Client client) {
        ChatView chat = client.chat();
        if (chat == null) {
            return;
        }
        // asked now and then, not every tick
        if (age++ % 100 == 0) {
            //#if >=26.1
            //- allowed = mc.computeChatAbilities().canSendMessages();
            //#else
            allowed = mc.getChatStatus().isChatAllowed(mc.isLocalServer());
            //#endif
            client.chatAllowed(allowed);
        }
        if (chat.takeArrived() > 0 && allowed) {
            client.flash(chat.newest());
            pop(mc, chat, 1.6f);
        }
    }

    private static void pop(Minecraft mc, ChatView chat, float pitch) {
        if (chat.sound()) {
            //#if >=26.4
            //- mc.getSoundManager().play(SimpleSoundInstance.forUI(
                    //- net.minecraft.core.registries.BuiltInRegistries.SOUND_EVENT.wrapAsHolder(SoundEvents.ITEM_PICKUP),
                    //- pitch, 1f));
            //#else
            mc.getSoundManager().play(SimpleSoundInstance.forUI(SoundEvents.ITEM_PICKUP, pitch));
            //#endif
        }
    }

    /** A button on the messages page, with whatever has been typed. */
    static void chat(Minecraft mc, Typing typing, int code) {
        ChatView chat = core.chat();
        if (chat == null) {
            return;
        }
        int box = code == ChatView.SEND ? Typing.MESSAGE : Typing.USERNAME;
        if (chat.action(code, typing.text(box))) {
            // switching conversation or tab drops a half written line rather than misdirect it
            if (code == ChatView.SEND) {
                typing.clear(Typing.MESSAGE);
                pop(mc, chat, 2f);
            } else {
                typing.clear(Typing.MESSAGE);
                typing.clear(Typing.USERNAME);
            }
        }
    }

    static void action(Minecraft mc, Screen screen, int code) {
        if (social == null) {
            return;
        }
        List<Social.Row> rows = social.rows();
        // codes are in blocks of sixteen, one for each row
        int row = code & 15;
        if (code == 42) {
            toggle(mc);
        } else if (code >= 48 && code < 96 && row < rows.size()) {
            Social.Row friend = rows.get(row);
            if (code < 64) {
                social.toggleAllowed(friend.id());
                admitAllowed();
            } else if (code < 80) {
                join(mc, screen, friend);
            } else {
                social.remove(friend.id());
                admitAllowed();
            }
        }
    }

    /** Keeps the lock in step with the list while the world is open. */
    private static void admitAllowed() {
        if (social.isOpen() || opening) {
            Hosting.only(social.allowed());
        }
    }

    private static void toggle(Minecraft mc) {
        if (social.isOpen() || opening) {
            opening = false;
            social.open(null);
            Hosting.shut();
            remember(mc, false);
            social.note("Your world is no longer joinable.");
            return;
        }
        var server = mc.getSingleplayerServer();
        if (server == null) {
            social.note("Only the host of a world can open it.");
            return;
        }
        if (!server.usesAuthentication() || !Hosting.watching()) {
            social.note("The friends-only lock cannot be trusted here, so the world stays closed.");
            return;
        }
        if (!server.isPublished()) {
            int port = HttpUtil.getAvailablePort();
            //#if >=26.3
            //- boolean published = server.publishServer(net.minecraft.server.MinecraftServer.MultiplayerScope.LAN, false, port);
            //#else
            //#if >=26.2
            //- boolean published = server.publishServer(net.minecraft.server.MinecraftServer.MultiplayerScope.LAN,
                    //- mc.gameMode.getPlayerMode(), false, port);
            //#else
            boolean published = server.publishServer(mc.gameMode.getPlayerMode(), false, port);
            //#endif
            //#endif
            if (!published) {
                social.note("Minecraft could not open the world.");
                return;
            }
        }
        Hosting.only(social.allowed());
        opening = true;
        took(mc, Hosting.invite(version(), mc.getUser().getProfileId(), server.getPort(), true));
    }

    /** Uses an answer from the lock if it was one we asked for. */
    static boolean took(Minecraft mc, Hosting.Reply reply) {
        if (!opening) {
            return false;
        }
        if (reply.code().isEmpty() && (reply.note().isEmpty() || reply.note().startsWith("Asking"))) {
            if (!reply.note().isEmpty()) {
                social.note(reply.note());
            }
            return true;
        }
        var server = mc.getSingleplayerServer();
        String why = "";
        if (reply.code().isEmpty() && server != null) {
            // the router said no, so offer the world to friends on this network
            why = reply.note() + " Only friends on your network can join.";
            reply = Hosting.invite(version(), mc.getUser().getProfileId(), server.getPort(), false);
        }
        opening = false;
        // rusting:version:host:address:port
        String[] part = reply.code().split(":");
        if (part.length != 5 || server == null) {
            social.note(reply.note());
            return true;
        }
        try {
            social.open(new Presence.World(server.getWorldData().getLevelName(), part[1],
                    InetAddress.getByName(part[3]), Integer.parseInt(part[4])));
            social.note(why.isEmpty() ? "Your world is joinable by your friends." : why);
            remember(mc, true);
        } catch (UnknownHostException | NumberFormatException e) {
            social.note("Could not work out your address.");
        }
        return true;
    }

    private static void join(Minecraft mc, Screen screen, Social.Row friend) {
        Presence.World world = friend.world();
        if (world == null) {
            return;
        }
        if (mc.level != null) {
            social.note("Save and quit to the title screen, then join.");
        } else if (!world.version().equals(version())) {
            social.note(friend.name() + " is on Minecraft " + world.version() + ". Start that version to join.");
        } else {
            String address = world.address().getHostAddress() + ":" + world.port();
            ConnectScreen.startConnecting(screen, mc, ServerAddress.parseString(address),
                    new ServerData(friend.name() + "'s world", address, ServerData.Type.OTHER), false, null);
        }
    }

    private static String version() {
        return FabricLoader.getInstance().getModContainer("minecraft")
                .map(game -> game.getMetadata().getVersion().getFriendlyString()).orElse("");
    }
}
