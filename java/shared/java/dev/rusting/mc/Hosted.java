package dev.rusting.mc;

import dev.rusting.Hosting;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerLifecycleEvents;

/** Passes on what the lock has to say, and lifts it when the world closes. */
final class Hosted {
    static void register() {
        ClientTickEvents.END_CLIENT_TICK.register(mc -> Friends.took(mc, Hosting.poll()));
        ServerLifecycleEvents.SERVER_STOPPING.register(server -> Hosting.close());
    }
}
