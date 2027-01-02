# Rusting Client

A Fabric-based Minecraft client. The logic (menu, HUD, cosmetics, replays,
settings, installer) is Rust; Java is only the thin layer that has to touch
Minecraft classes.

Not an official Minecraft product. Not approved by or associated with Mojang or
Microsoft.

## What works where

| Part | 1.21.1 - 1.21.11, 26.1 - 26.3 | 26.4.x |
|---|---|---|
| Launcher installs the third-party mods | yes | yes |
| Rusting menu, HUD, 3D animated cosmetics and cloak, ghost replay | yes | yes |
| Zoom and hurt shake | yes | yes |
| Local skin.png | yes | not yet |

A third-party mod is only installed if its author has published a Fabric build
for your version. The launcher lists anything it had to skip.

The Java adapters compile in GitHub Actions and have **not been run inside the
game yet**. Treat the first build as a beta.

## Build

Push to GitHub. When the workflow finishes, the pre-release on the Releases page
holds one download for Windows, Linux and Apple Silicon Macs, each with the
launcher and whichever mod jars built.

## The launcher

It opens borderless fullscreen (the ✕ button or Alt+F4 closes it). Six colour themes apply to the launcher,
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
3. The app id is `CLIENT_ID` in `crates/launcher/src/auth.rs`; a fork can override it
   with `client-id.txt` next to the launcher.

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
* **Tweaks:** custom crosshair (shape, colour, size), auto sprint, Auto GG, fast place, a speed bridge assist, longer reach, unlimited sprint, ore x-ray and aim assist (your own worlds only), a search box in inventories and chests (looks inside shulkers).
* **HUD extras:** a live model of your player with your durability under it, a terrain minimap, separate health and damage indicators over mobs within 3 blocks, gone 4 seconds after the last hit (all off on shared servers), and a choice of text colour and style.
* **Cosmetics:** orbiting shards, ember aura, iron horns, fireflies, clockwork
  tail.
* **Ready Check:** entering the Nether or End shows what you forgot.
* **Chronicle:** a diary of each session (distance, deaths, close calls,
  bookmarks with B) in the instance's `chronicle/` folder.
* **Rusting Medic:** `rusting medic <version>` explains common crashes. It is
  our own, smaller alternative to Crash Assistant.

## Rusting on Android (early)

`Rusting-android.apk` on the release page is our own phone launcher: the same
Rust launcher and screen as on a computer, for 64-bit ARM phones on Android 8
or newer. It signs in with Microsoft and shows mods, cosmetics, themes and
settings. Pressing Play downloads Java and the game (several hundred MB, once)
and starts Minecraft: Java draws through LWJGL, the Rust window and touch layer
(`crates/phone`) and the MobileGlues renderer. This is early, and for 1.21.1
first. On menus you tap. In a world, one thumb walks with the joystick while the
other drags to look. Tap to place, use or get into bed. Hold to break, or, with
food, a bow, a shield or the like in hand, to use it. Tap a hotbar slot to pick
it. A jumps, B sneaks and Y opens the inventory. For speed, dense screens are
drawn with fewer pixels and stretched, the screen runs at its fastest rate, and
a new phone install starts with lighter video settings. Buttons along the top give
Esc, chat with the phone's keyboard, and the Rusting menu, which hides them;
tap one of its text boxes to type. Leaving the app closes the game. The `runtime` branch builds that
Java from OpenJDK's source, and the `lwjgl` branch builds LWJGL, FreeType,
OpenAL Soft and MobileGlues.

The app includes LWJGL (BSD 3-Clause), libffi (MIT), FreeType (FreeType License;
portions of this software are copyright The FreeType Project, freetype.org) and
MobileGlues (LGPL 2.1, with one change described in the `lwjgl` branch), OpenAL
Soft (LGPL 2) and JNA (Apache 2.0 or LGPL 2.1). Licence texts are inside the app.

It updates itself when opened: Android asks you to allow it, then you open
Rusting again. This needs the repository secret `ANDROID_SIGNING_KEY` (a
password, a space, then a base64 PKCS12 keystore whose key is called
`rusting`). Forks without it get a throwaway key and no updates.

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

## Guards and chat commands

Under Assist. A guard only cancels a click of your own; sneak to do it anyway.

* **Tool saver:** stops using a tool with one use left.
* **Pet, villager, crop and chest guard:** no hitting your pets or villagers, no
  breaking unripe crops or chests by accident.
* **Commands:** `.help`, `.calc`, `.wp` (waypoints with a beacon), `.timer`,
  `.todo`. They are answered on your machine and never sent to the server.

## In the game

The game starts in a borderless window covering the screen (**Borderless
fullscreen** under Tweaks turns that off), and the launcher closes while you play
and returns when you quit. The game's own buttons and menu backgrounds have a
rust look. To see your cosmetics on yourself, press F5.

## Updates

The launcher checks the latest release when it opens. If there is a newer one it
downloads the launcher and jars, checks each against the published SHA-512,
swaps them in and restarts. Copies you build yourself never update.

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

## Cosmetics

The cosmetics are solid 3D models that move with your body, and the launcher's
Cosmetics page shows each one animated. **3D skin layers** raises the outer
layer of skins so hair and jackets have depth.

Halo, crown, wings and the other older cosmetics are free. Top hat, iron mask,
scarlet scarf, moth pet and frost aura are paid. No server of our own is needed.

**Seeing each other.** When you wear something, Rusting writes a short code into
three pixels of your skin that the game never draws, and uploads the skin to
your own Minecraft account. Other Rusting players read it from there. A message
says so the first time. Switch off "Let Rusting players see mine" and the code
is removed. A player on a default skin has nowhere to carry it. Others see a
change after you next join a server, within about five minutes.

**Selling.** Stripe takes the money; a scheduled job on the website repository
publishes who has paid. To set it up:

1. In Stripe, make one GBP Payment Link per paid cosmetic (suggested £1.49).
2. In `cryotap.github.io`, add a line to `rusting/shop.txt` for each:
   `tophat 149 https://buy.stripe.com/xxxx plink_xxxx`
3. Make a Stripe restricted key with read access to Checkout Sessions,
   PaymentIntents and Charges, and save it in that repository as the Actions
   secret `STRIPE_KEY`.

A purchase unlocks within about 20 minutes (GitHub can run scheduled jobs
late). A refund or dispute locks it again. GitHub switches scheduled jobs off
after 60 days without activity in a public repository, so check it now and then.

Mojang's written cosmetic allowance is in the server section of its Usage
Guidelines and does not mention clients. Get written permission before taking
real money.

This is not an official Minecraft product. It is not approved by or associated
with Mojang or Microsoft.

## Server rules

Anything marked in red starts off. The notes are a guide, not a guarantee:
every server sets its own rules and they change. Check before you turn one on.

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
* Your session token is only ever sent to Microsoft and Minecraft services.
* Rust mods load only when their SHA-256 is on your list.

## Licences

Rusting Client is MIT. Third-party mods are not included in this repository or
its builds. Your computer downloads them from Modrinth, each under its own
licence.

## Schematics

Put `.litematic` or `.schem` files in the `schematics` folder of your game folder
(on a phone, press **Add files** in the launcher's settings),
then open the Rusting menu and press the grid button next to Friends. Pick a
file, nudge it into place and turn on **View** to see what goes where: a see-through
shape of each missing block, red where the wrong one is. **Build** places
blocks for you. In your own world it reaches 50 blocks; other people's servers
only accept a hand's reach, so there it stays short. Survival needs the blocks
in your hotbar. Creative does not: on someone else's server it puts the block in
an empty hotbar place, or over the last one if they are all full. Almost all
servers ban building tools, so it is switched off again every time you join.
Blocks are matched by type; which way stairs or logs face is not copied.

## Controller

Turn on **Controller support** under Tweaks. Left stick moves, right stick looks,
triggers attack and use, bumpers change hotbar slot, A jumps, B sneaks, Y opens
the inventory, X swaps hands, clicking the left stick sprints and the right one
zooms. Hold **Back**, point the right stick and let go for a wheel with the
Rusting menu, view, chat and a calibrate option. In menus the left stick is the
pointer, A and X are left and right click, and B closes. Speed, dead zone, invert
and gyro aim appear under Tweaks once it is on. Gyro needs 26.3 or newer and a
controller with a gyro. On Android, pair the controller with the phone; gyro aim needs 26.3, which is
not on phones yet.

## Launcher languages

The launcher follows your computer's language, or pick one under Settings. It covers English and 25 others. Apart from the main buttons the wording is machine translated, so expect some odd phrasing.

## Chat translation

Foreign chat is shown again in English. It is translated on your own computer, so no chat is sent anywhere, and there is nothing to install.

- `.translate list` shows the 25 languages.
- `.translate get es` downloads one (about 15 to 35 MB). The first one also brings the translator itself.
- `.translate remove es` deletes it. The toggle is under Tweaks.

Every download is checked against a SHA-256 built into the client. The translator is [bergamot-translator](https://github.com/browsermt/bergamot-translator) and the models are Mozilla's Firefox translation models, both MPL 2.0. Short messages in Latin alphabets are left alone, so ordinary English is not mangled. It runs on Windows, Mac and 64-bit Intel or AMD Linux, not in the Zalith (Android) version.

## Streaming

* **Twitch chat:** type `.twitch channelname` in game to show that channel's chat
  in a corner of the screen (`.twitch off` to stop). It reads over an encrypted
  connection as a guest, so it needs no Twitch password and cannot post.
* **Hide details while streaming:** on by default. While OBS, Streamlabs, XSplit,
  Twitch Studio or PRISM is open, server codes and addresses in server messages
  and the sidebar are covered, your position is hidden, and friends are not named.
  Check your stream before relying on it: the F3 screen, screens where you type a
  server address, and unusual code formats are not covered. On Android it needs Android 15 and
  acts whenever the screen is being recorded or cast.

## Friends and messages

Add a friend by typing their Java Edition username on the Friends page. They see
the request there the next time they are playing and accept or decline it. The
request is signed with the certificate Mojang gives every account, so nobody can
pose as someone else, and no server of ours is involved.

Messages go straight from one game to the other when both are online and their
routers allow it, sealed so only the two of you can read them. Otherwise they are
left in the BitTorrent DHT and can take a minute. A direct line means friends'
computers learn each other's internet address, as joining a world already does.

## Player count

The number in the launcher's bottom corner is an estimate. There is no Rusting
server: while the game is open it writes the current time, and nothing else, into
one of 64 shared slots on the public BitTorrent DHT every five minutes, and the
launcher counts the fresh ones. As with any peer-to-peer traffic, the computers
that store a slot can see the address it came from.
