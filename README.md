# Rusting Client

A Fabric-based Minecraft client. The logic (menu, HUD, cosmetics, replays,
settings, installer) is Rust; Java is only the thin layer that has to touch
Minecraft classes.

Not an official Minecraft product. Not approved by or associated with Mojang or
Microsoft.

## What works where

| Part | 1.21.1 | 26.4.x | 1.21.2 - 1.21.11, 26.1 - 26.3 |
|---|---|---|---|
| Launcher installs the third-party mods | yes | yes | yes |
| Rusting menu, HUD, cosmetics, ghost replay | yes | yes | not yet |
| Zoom and hurt shake (untested in game) | yes | yes | no |
| Textured cloak and local skin.png | yes | not yet | no |

A third-party mod is only installed if its author has published a Fabric build
for your version. The launcher lists anything it had to skip.

The Java adapters compile in GitHub Actions and have **not been run inside the
game yet**. Treat the first build as a beta.

## Build

Push to GitHub. When the workflow finishes, the pre-release on the Releases page
holds one download for Windows, Linux and Apple Silicon Macs, each with the
launcher and whichever mod jars built.

## The launcher

It opens fullscreen (F11 leaves it). Six colour themes apply to the launcher,
the in-game menu and the HUD; in game, change it under Cosmetics.

Players press Sign in, pick their Microsoft (Xbox) account in the browser and
are returned to the launcher. No codes, and it remembers them.

Unpack and open it: `rusting.exe` on Windows, `Rusting.app` on a Mac, `rusting`
on Linux. It signs you in, downloads Minecraft, Fabric, Java and your mods, and
starts the game. The official launcher and Modrinth are not needed.

The window is a page shown by Edge, Chrome or Brave in app mode, or by your
default browser if none of those is installed. It is served to your own computer
only. Game files live in `.rusting` in your home folder (`%APPDATA%` on
Windows). Needs `curl`, which ships with Windows 10+, macOS and most Linux
distributions.

The builds are not code signed, so Windows SmartScreen and macOS Gatekeeper will
warn the first time (on a Mac, allow it under Privacy & Security).

### One-time setup: your Microsoft app id

Sign-in does not work until you do this.

1. In the Azure portal, register an app for personal Microsoft accounts. Under
   Authentication, add the "Mobile and desktop applications" platform with the
   redirect URI `http://localhost`.
2. Ask Mojang to approve it: https://aka.ms/mce-reviewappid. Until approved,
   Minecraft services answer 403.
3. In the GitHub repository, add an Actions **variable** `RUSTING_CLIENT_ID`
   with the app id, or put it in `client-id.txt` next to the launcher.

The saved sign-in is the file `.rusting/account`. Anyone who can read your files
could use it; "Sign out" deletes it.

The old way still works: `rusting install 1.21.1` adds a profile to the official
Minecraft Launcher.

## Signing in

You need an official Minecraft account. At each start the client asks Mojang to
confirm the session; until it does, the menu is locked and every feature is
off. There is no offline play. This stops cracked and demo accounts, but the
client is open source, so someone determined could build a copy without it.

## In game

Right Shift opens the menu, also mid-game. Rusting features (HUD, armour,
effect timers, saturation, zoom, hurt shake, shaders, cosmetics, replay) switch
on and off immediately.
Third-party mods are Java jars that Fabric cannot unload: change the toggle,
close the game, run `rusting apply <version>`.

A mod that another enabled mod depends on (Sodium for Iris, for example) stays
installed until both are off.

## The newer mods

* **HUD:** speedometer, odometer, health numbers, totem, arrow and free-slot
  counters, day counter, dusk timer, portal calculator, death marker,
  stopwatch (K), real clock.
* **Assist:** danger alerts, tool break alert.
* **Tweaks:** rust crosshair.
* **Cosmetics:** orbiting shards, ember aura, iron horns, fireflies, clockwork
  tail.
* **Ready Check:** entering the Nether or End shows what you forgot.
* **Chronicle:** a diary of each session (distance, deaths, close calls,
  bookmarks with B) in the instance's `chronicle/` folder.
* **Rusting Medic:** `rusting medic <version>` explains common crashes. It is
  our own, smaller alternative to Crash Assistant.

## Android (Zalith Launcher 2)

The Actions build produces `RustingClient-<version>-android.mrpack`.

1. In Zalith, sign in with your Microsoft account. Offline accounts are refused.
2. Download, then Modpack, then Import Modpack, and pick the file.
3. In Zalith's control editor, add keys for Right Shift (menu), C (zoom),
   K (stopwatch) and B (bookmark).

Sodium and Iris are left out: they need desktop OpenGL. Custom Rust mods and
the desktop launcher do not apply on Android.

## Tweaks mods

All off until you switch them on.

* **Performance:** background, menu and away FPS savers; automatic view
  distance, particles and clouds when the frame rate stays low.
* **Sound and camera:** mute in background, silent weather, battle music hush,
  elytra camera, riding camera.
* **Chat:** word filter (add `"blocked_words": ["..."]` to `rusting.json`), anti
  repeat spam, hide join and advancement messages, mention sound, shorthand
  such as `:shrug:`, and a guard for mistyped commands. A guarded message goes through if you send it again.

## Safety mods

On by default.

* Warnings for scam links, account scams, and chat text whose click goes
  somewhere else or would spend your money.
* Guards that hold back tokens, email addresses, phone numbers, passwords and
  your coordinates. Sending the same message again lets it through.
* Mod file watch: tells you when a jar in `mods/` is new or changed since you
  approved it. It is a tripwire, not a virus scanner.

These catch common cases only.

## Info mods

XP to next level, XP per hour, held item total, torches, ender pearls, rockets,
golden apples, elytra flight time, air timer, effect ending alert, moon phase,
sleep reminder, phantom warning, weather, ore height guide, chunk position,
biome, bed finder, off hand totem alert, memory use.

## Cosmetic shop

Five cosmetics are paid: top hat, iron mask, scarlet scarf, moth pet and frost
aura. All are drawn with particles. Capes, cloaks, mods and the older cosmetics
stay free. Run the sync server behind HTTPS and:

1. In Stripe, make one GBP Payment Link per cosmetic (suggested: £1.49).
2. Write `shop.txt` next to the server, one line each:
   `tophat 149 https://buy.stripe.com/xxxx plink_xxxx`
   (names: tophat, mask, scarf, moth, frost).
3. Add a webhook to `https://your-server/stripe` for
   `checkout.session.completed`, `checkout.session.async_payment_succeeded`,
   `charge.refunded` and `charge.dispute.created`.
4. Start the server with `RUSTING_STRIPE_SECRET` set to the webhook secret.
5. Set `sync_url` in `rusting.json`, or ship a default in `state.rs`.

Keep `owned.log`: it is the record of who bought what. Test with Stripe test
mode first.

Mojang's written cosmetic allowance is in the server section of its Usage
Guidelines and does not mention clients. Get written permission before taking
real money.

This is not an official Minecraft product. It is not approved by or associated
with Mojang or Microsoft.

## Server rules

Anything marked in red starts off. The notes are a guide, not a guarantee:
every server sets its own rules and they change. Check before you turn one on.

## Cosmetics for other players

Halo, crown, wings, trail and (1.21.1) cloak. To let Rusting users see each
other, run the small server behind a TLS reverse proxy (Caddy, nginx):

    cargo run --release -p rusting-sync

then set `"sync_url": "https://your.domain"` in `rusting.json` inside the
instance folder (`~/.rusting/<version>`, or `%APPDATA%\.rusting\<version>`).
Without a server, only you see your cosmetics. The server must run on Linux or
macOS. It never receives your access token.

For a custom skin put a 64x64 `skin.png` in `config/rusting/` inside the
instance folder and enable it. Only you see it.

## Ghost replay

Records where you and visible players near you were (not blocks, chat or
inventories). Turn the recorder off or leave the world to save. Playback draws
the latest recording as particles in the world. `rusting replay <file> map.svg`
draws a top-down map. This is not a video-style replay like ReplayMod.

## Writing a Rust mod

Copy `crates/example-mod`, build it, then:

    rusting trust 1.21.1 path/to/your_mod.dll

Mods add a line to the HUD. A native mod can do anything your user account can,
so only trust code you have read or built.

## Security

* No third-party Rust crates.
* Downloads are HTTPS only, from a fixed list of hosts, checked with SHA-512.
* No account handling: sign-in stays in Mojang's launcher.
* Rust mods load only when their SHA-256 is on your list.

## Licences

Rusting Client is MIT. Third-party mods are not included in this repository or
its builds. Your computer downloads them from Modrinth, each under its own
licence.
