# PS5 Hub

One Windows app for the homebrew tools on your PS5. Open it, pick a tool, and it is there: payloads, files, saves, PS1, PS2 and PS3 games, a GTA 6 trainer, and the PS5's own screen with keyboard and mouse.

![The GTA 6 trainer inside PS5 Hub](pictures/trainer.png)

*All pictures here were made with a pretend PS5 and made-up games.*

## What it does

| | |
|---|---|
| **Setup** | Puts the tools on your PS5 and lets them start by themselves. |
| **Tools in one window** | Payload Manager, File Manager, Save Manager, PSXS5, PS5SX2, Package Installer and the trainer. A green dot shows what is running. You can add your own by name and port. |
| **Play** | Shows the PS5's screen inside the hub at 1080p and 60 fps, with sound, keyboard and mouse. |
| **GTA 6 keys** | Your own keys on foot and in a car. Caps Lock switches between the two. |
| **GTA 6 Trainer** | No damage, unlimited ammo, never wanted and more, from your PC or phone. |
| **Add games** | Drop a PS1, PS2 or PS3 game on the window. Every file is compared with the original. |
| **Saves** | Keeps one checked backup of each save on your PC. |
| **Payloads** | Starts what Payload Manager holds on the PS5. |
| **Updates** | Shows which of your tools have a newer version. It doesn't install them. |
| **Crash report** | Collects the PS5's logs in one folder after a crash. |
| **Controller battery** | Shows the charge and warns you at the percentage you choose. |

## Read this first

- **No pirated games.** I do not distribute pirated games, and this project does not contain, link to or support them. Use your own games and your own BIOS files. Please don't ask for any here.
- **The GTA 6 trainer was tested on a legitimately bought copy of the game.** It is for story mode only.
- **Running homebrew is at your own risk.** Your PS5 can crash, you can lose saves, and Sony can ban a console that goes online with it. Stay signed out of PSN and turn off system updates: there is no way back to an older version.
- **Back up your saves before you change anything.**
- **For your home network only.** The trainer and some of the other tools have no password. Never open their ports to the internet.
- **Tested on one PS5 with system software 14.42** and Windows 11. Other versions may work, but nobody has tried them here.

## What you need

- A PS5 with system software 14.00 to 14.42 for the steps below. If yours already runs homebrew another way, skip to step 2.
- A Windows 10 or 11 PC in the same home network. Windows 11 has everything built in. On Windows 10 you may need Microsoft's [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/).
- About 20 minutes.

## Setup

### 1. Turn on homebrew

1. Turn off automatic updates in **Settings > System > System Software**, and sign out of PSN.
2. Follow the steps of [ElNino](https://github.com/BreadJS/elnino). It runs in the PS5's browser. If it stops, load the page again; it can take a few tries. Its steps use a DNS server that belongs to neither Sony nor this project.
3. Start [Payload Manager](https://github.com/itsPLK/ps5-payload-manager/releases).
4. Optional: the [ElNino autoloader](https://github.com/eymenhuda/elnino-autoloader) puts an app on the home screen that does all this after every restart.

A restart always turns homebrew off again, so this step comes back each time.

### 2. Start PS5 Hub

1. Download the zip from the [Releases page](../../releases) and unpack it into a folder of its own, for example `C:\PS5-Hub`. The hub keeps its settings and backups there.
2. Open `PS5-Hub.exe`. Windows may warn you because the program isn't signed. If you would rather not trust it, [build it yourself](#build-it-yourself).
3. Enter your PS5's address and press **Connect**. The PS5 shows it in **Settings > Network > Connection Status > View Connection Status**. Tell your router to always give the PS5 the same address, or you will have to change it in the hub's settings later.

![The first start](pictures/welcome.png)

### 3. Press Set up this PS5

1. Open Payload Manager on the PS5 and close any game.
2. After **Connect**, the hub opens its **Setup** screen. Press **Set up this PS5** and wait until every step has a green check. That takes a minute or two.
3. Restart the PS5 and turn on homebrew again. From then on, the tools start by themselves.

![Setup](pictures/setup.png)

Setup downloads these tools from their own GitHub pages, checks each one against its checksum, and adds them to Payload Manager:

| Tool | What for |
|---|---|
| [nexHEN](https://github.com/ItsJokerZz/nexHEN) | Runs homebrew. Also gives the hub its file server (FTP). |
| [ShadowMountPlus](https://github.com/drakmor/ShadowMountPlus) | Puts PSXS5, PS5SX2, PS5SX3 and ProsperoSunshine on the home screen |
| [ps5-web-file-manager](https://github.com/owendswang/ps5-web-file-manager) | File Manager, and the free space in the hub |
| [garlic-savemgr](https://github.com/earthonion/garlic-savemgr) | Save Manager |
| `gta6-trainer.elf` and `controller-battery.elf` | This project's own two programs. The hub starts the battery one by itself. The trainer waits for you. |

**What is on your PS5 already stays.** Tools you have keep their version. If you have your own start order, it changes only if you tick **Use the suggested start order**, and your other payloads stay in it, except what would clash with nexHEN: another homebrew enabler, elfldr, ftpsrv or a second kstuff.

**On 14.00 to 14.42**, Setup also adds version 0.1.6 of [kstuff for 14.xx](https://github.com/Fenix46/kstuff-ng-14.xx), because the kstuff inside nexHEN 1.50 doesn't support these versions. It stays at 0.1.6, the version that has been tried here.

<details>
<summary><strong>Without the hub, or by hand</strong></summary>

- **With Payload Manager alone:** in its settings, turn on **Multiple Payload Sources**, open **Manage Sources** and add this link. The same tools are then ready to install there:

  ```
  https://raw.githubusercontent.com/Bueskyting/PS5-Hub/main/payloads.json
  ```

- **Start order**, in the **Autoload** tab: nexHEN, 20 seconds of delay, ShadowMountPlus, 10 seconds, File Manager, 10 seconds, Save Manager.
- **On 14.00 to 14.42:** start nexHEN once. Then copy the `kstuff.elf` of [version 0.1.6](https://github.com/Fenix46/kstuff-ng-14.xx/releases/tag/v0.1.6) by FTP (port 2121) to `/data/nexHEN/assets/services/kstuff.elf` and restart the PS5. Don't add a kstuff to autoload as well.
- **The two small programs** are also in the zip. Upload them in Payload Manager.

</details>

That's it. Everything below is optional.

## Play on the PC

1. Install [ProsperoSunshine](https://github.com/Darkatek7/ProsperoSunshine) on the PS5 as its page explains. Version 1.0.0-rc.5 is the one that works here on 14.42.
2. Download the portable version of [Moonlight](https://github.com/moonlight-stream/moonlight-qt/releases) and unpack it into a folder called `Moonlight` next to `PS5-Hub.exe`. For another folder, change **Folder with Moonlight** in the hub's settings.
3. On the PS5, open ProsperoSunshine and choose **Start host**.
4. Once only: open `Moonlight.exe` in that folder, add your PS5's address, and type the PIN it shows into the PS5 app. Close Moonlight.
5. Press **Play** in the hub.

| Keys | What they do |
|---|---|
| Ctrl+Alt+Shift+Z | Free the mouse, or catch it again |
| Ctrl+Alt+Shift+X | Full screen |
| Ctrl+Alt+Shift+Q | Stop |

Turn your controller off first if you want to play with keyboard and mouse. While it is on, the PC may only watch.

## GTA 6 keys

![The keys for GTA 6](pictures/keys.png)

Click a key to change it, or **+** to add one, then press **Save to PS5**. Switch from GTA 6 to another app and back once, so the PS5 loads the keys. They are made for the game's **Default** controls.

- **Caps Lock** switches between walking and driving. The PC can't see whether you are in a car. If it gets out of step, press **F10**.
- **Instant gas and steering** presses everything fully at once. Turn it off if steering is too twitchy.

The keys need ProsperoSunshine from the step above, because they go through the stream.

## GTA 6 Trainer

Works only with game version **01.003.001** (PPSA01547). On any other version it does nothing.

1. Save your game.
2. With GTA 6 running and your save loaded, open **GTA 6 Trainer** in the hub and press **Start the trainer**.
3. Turn on what you want. Everything starts off.

It also works from your phone: open `http://` + your PS5's address + `:6172`.

<img src="pictures/trainer-phone.png" alt="The trainer on a phone" width="300">

**Tried one by one in the game:** no damage, unlimited ammo, never wanted, police ignore you, best criminal profile, endless stamina, Dead Eye, no car damage, fuel, nitro, unlock cars, stop the clock, set the time, random car, drive to, and cars fly with cars, trucks, a plane and a bike.

**Measured in the running game:** run 5 times faster (30 to 37 m/s), super jump (about 8 m high), people fly (from the first hit), cars and trucks fly (about 100 m in the open, less if they hit something), rapid fire and super accuracy.

**Runs, but not checked one by one:** no recoil, one-hit kill, best relationship, and cars fly with helicopters.

Good to know:

- After a restart of the game or the PS5, start it again and turn your switches back on.
- **Drive to** works only while you sit in a car.
- **Random car** brings a parked car from nearby.
- **People fly** and **Cars fly** send away whoever or whatever you punch or kick. People fly from the first hit, also when you shoot them. Your partner never does, but story characters can, so switch both off for missions.
- **Rapid fire** works for guns in your hand, not for a jet's guns.
- **Super accuracy** and **no recoil** change the kind of gun you hold, so enemies with the same gun get them too.
- It changes only the game's data, never its program code. It can still crash the game, so save first.

## Add games

![Adding games](pictures/add-games.png)

Drop a game's folder, a folder full of games, or a disc image on the window, then press **Copy to the PS5**.

- **PS1** games go to [PSXS5](https://github.com/SynoPiia/PSXS5/releases). They need a `.cue` with its `.bin`, or a `.chd`, `.pbp` or `.iso`.
- **PS2** games go to [PS5SX2](https://github.com/Swordpdf/PS5SX2/releases). They need an `.iso`, `.chd`, `.cso`, `.zso`, `.bin` or `.img`. PS5SX2 also needs a BIOS from your own PS2: a 4 MB `.bin` file that you can drop on the window too.
- **PS3** games go to [PS5SX3](https://github.com/Swordpdf/PS5SX3/releases). They need a folder with `PS3_GAME` in it, or an `.iso`. An encrypted folder doesn't work, and an encrypted `.iso` needs its `.dkey` file next to it.

![The PS3 games](pictures/ps3.png)

Install the emulator first. PS5SX2 has its settings page in the hub while it is open. PS5SX3 has no page, so the hub shows your PS3 games and whether the PS3 software is installed.

If a copy is cut off, add the same game again and it goes on where it stopped.

## Saves

![Save backups](pictures/saves.png)

Close your games, then press **Back up**. Each save has one backup in the `Save backups` folder next to the program. A new one replaces the old one only after it has been checked. To put a save back, use Save Manager.

## Payloads

![Payloads](pictures/payloads.png)

## If something doesn't work

| Problem | Try this |
|---|---|
| Every dot stays grey | Turn on homebrew on the PS5 again (step 1). Check the PS5's address in the hub's settings. The PC and the PS5 must be in the same network. |
| "The PS5's file server (ftpsrv) isn't running" | In nexHEN Toolbox on the PS5, open **Configuration > Services** and turn on FTP. |
| No free space shown | Start File Manager from **Payloads**. |
| No battery shown, or the trainer is missing | Open **Setup** in the hub. It adds what isn't there. |
| Setup stops at a step | The step says why. Press the button again: it goes on where it stopped. |
| Play says the host is off | Open ProsperoSunshine on the PS5 and choose **Start host**. |
| No picture in Play | Open `Moonlight.exe` by itself once and pair it. Turn HDR off on the PS5. |
| The trainer doesn't connect | Load your save first. Check that the game's version is 01.003.001. |
| GTA 6 crashes soon after starting | In nexHEN Toolbox, turn off **Extra Memory for PS4 Games** and **120Hz for PS4 Games**. That helped here. |
| The PS5 crashed | Start it again, turn on homebrew, then make a **Crash report** in the hub. Look through it before you share it: logs can hold names and addresses. |

## What goes over the internet

The hub talks to your PS5 in your home network. It uses the internet only on two screens. **Updates** asks GitHub for the newest versions of the tools. **Setup**, when you press its button, reads the tool list of this project and downloads the tools that are missing, all from GitHub. It collects nothing about you.

## Build it yourself

**The hub**, on Windows with [Rust](https://rustup.rs) and Microsoft's C++ build tools:

```
cargo test
cargo build --release
```

The program is then in `target\release\PS5-Hub.exe`. Six tests need a real PS5 and are left out. To run them, set `PS5_HOST` to its address and use `cargo test -- --ignored`.

**The two PS5 programs**, on Linux or in WSL with clang 18, lld 18 and the [PS5 payload SDK](https://github.com/ps5-payload-dev/sdk):

```
bash trainer/build.sh
bash controller-battery/build.sh
```

`bash trainer/test/run.sh` tests the trainer on a PC with a pretend game. More about the trainer is in [trainer/README.md](trainer/README.md).

**The tool list** is [payloads.json](payloads.json). GitHub looks for newer versions once a day with `tools/update_list.py`. A new version goes in three days after its release, so that a broken or hijacked one gets noticed first. A hub for your own fork can use another list: set `PS5_HUB_LIST` to its address when you build.

## License and thanks

PS5 Hub, the trainer and the battery program are free software under the [GPL-3.0](LICENSE). There is no warranty. Please don't sell them.

The trainer stands on the work of many people. [THIRD-PARTY.md](THIRD-PARTY.md) names all of them. Thank you to everyone who shares their work, and to the authors of the tools this hub opens. None of those tools are included here: Setup gets them from their authors' pages.

Built together with [Claude Code](https://claude.com/claude-code).

This project has nothing to do with Sony, Rockstar Games or Take-Two, and isn't approved by them. PlayStation, PS5 and Grand Theft Auto are trademarks of their owners. The picture behind the trainer is a screenshot from GTA 6. It belongs to the game's owners and isn't covered by the license.
