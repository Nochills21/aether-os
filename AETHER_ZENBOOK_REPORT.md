# Zenbook test report: ISO 4e8150b (2026-12-20)

Source: the owner booting `aetheros-2026-12-20-4e8150b.iso` live on the Zenbook 14
(Ryzen AI 7 445, Radeon 840M), reported through photos and voice. Status words:
OPEN (reported, not fixed), REPRODUCED (seen in VMware or captures too),
UNVERIFIED (cause not yet confirmed). Nothing here is fixed yet.

Good news first: the image boots on the real machine to the setup screen, and
Super opens the launcher. The earlier black screen was my VMware test VM, not the image.

## Blocking

| # | Report | Status |
|---|---|---|
| Z1 | Nothing responds to clicks anywhere (desktop, launcher); the cursor moves, Super works | OPEN, cause UNVERIFIED. Suspect pointer coordinates vs. surface scale on a high-DPI panel |
| Z2 | On first start only the left icon column shows; top bar, right widgets, dock and bottom-right cluster are missing. Changing Interface scale and Appearance in Settings makes them appear | OPEN. The startup scale/layout is wrong on the real panel and corrected only after a settings change |
| Z3 | Layout overflows: setup card sits low and its buttons are cut off; launcher cut off right and bottom; widgets run off the right edge (clock time clipped); Store window overflows the right edge | OPEN. Same family as Z2 |
| Z4 | Install AetherOS opens a bare text prompt asking for `/dev/vda`; Enter gives "Aether installer error: no disk entered". Needs a graphical installer: real disk list (NVMe), sizes, existing systems, install alongside Windows. The only drive holds Windows, so he has not installed | OPEN. Do not install yet |
| Z5 | After signing out the lock screen says "The password did not match this account" and he cannot sign back in. In a live session no password may ever have been set | OPEN |

## Look and feel

| # | Report | Status |
|---|---|---|
| Z6 | Text overlaps in many places: Store (category list: Flatpak/Internet/Gaming), Control Center ("All settings" over "Text 100%", "Output" over the slider) | OPEN. Audit every screen at the panel's real size and scale; add an automated overlap check |
| Z7 | Store and launcher show generic placeholder icons; the dock has no real app icons | OPEN |
| Z8 | Developer wording shown to users: "design/theme.toml", "precomposed fallback", "140 ms, opacity only" | OPEN. Remove from user-facing screens |
| Z9 | The mockup look (dock, right-hand widgets) is not reached on the real machine | OPEN, follows Z2/Z3 |
| Z10 | The boot menu and splash that replace Debian's look sloppy; the accent is still copper | OPEN. Rework the GRUB theme and Plymouth in violet |

## Behaviour

| # | Report | Status |
|---|---|---|
| Z11 | Top-bar Wi-Fi, volume and battery icons all open Control Center. Each should open its own popover (networks, volume and output, battery) | OPEN |
| Z12 | Control Center holds things that belong in Settings (appearance, Aether Flow, motion, transparency, contrast, theme file). It should hold only quick essentials: Wi-Fi picker, Bluetooth, volume and output, brightness, night light, battery | OPEN |
| Z13 | The calendar does not respond to clicks, in the widget or in the top bar date | OPEN (may be Z1) |
| Z14 | Brightness says "No backlight exposed" on the Zenbook (amdgpu backlight) | Source fix committed: strict brightnessctl device detection plus writable kernel sysfs fallback in both Display & Audio and Power; still OPEN pending a fresh ISO and physical ASUS test |
| Z15 | Network says "No interface" while the phone confirms the Wi-Fi works. Suspect the Wi-Fi driver or firmware is missing in the image. His Wi-Fi chip must be identified on Windows first | OPEN, UNVERIFIED |
| Z16 | No first-run experience like Windows or macOS (account, sign-in, connected accounts, Wi-Fi). What exists is a five-step wizard that does not ask him to sign in or connect accounts | OPEN. Needs a design decision: what accounts mean on AetherOS |

## Missing apps and regressions

| # | Report | Status |
|---|---|---|
| Z17 | The browser he built is not in the image; the image has Firefox ESR | FOUND, see below |
| Z18 | Phone pairing "Aether Connect" is not in the launcher | FOUND, see below. My regression |
| Z19 | Music app: he will supply the code | WAITING for the code |
| Z20 | Task app ("Tasky"), currently a website, should become a native app | WAITING; needs the web code |

### Z17 Browser
The repo's browser is **Zen-Lite** (`shell/src/browser.rs`, `shell/src/browser/`,
window id `Browser`): the tab and session model, sleeping tabs, bookmarks,
history, downloads, permissions and privacy preferences. Its pages are drawn by a
Gecko engine, which is the Firefox ESR in the image, so it is a front end over
Gecko, not an engine of its own. Git history (both branches) has only the
commits that built that module and its toggle. I found no separate browser
project in the repo. A different browser on this PC is still possible: the
owner needs to say where.

### Z18 Connect
`services/aether-connect` and the `Connect` window exist, and the `aether-connect`
binary is in the image. The rebuilt launcher (commit 465d82a) lists only 11
applications and dropped **Connect, Browser, Spaces, Hub, Skills, Dev, Gaming,
Builder, Timeline and Organization**, which the earlier launcher listed. That
was my mistake. They need a deliberate decision, one by one: restore, or hide
because they are developer tools.
