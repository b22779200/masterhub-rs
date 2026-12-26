# Starlatch quick start

[繁體中文](USER_GUIDE.md) · English · [简体中文](USER_GUIDE.zh-Hans.md) · [日本語](USER_GUIDE.ja.md) · [Deutsch](USER_GUIDE.de.md)

You need neither the hardware nor any developer tools. Get to know the program with virtual modules first, then decide whether to connect a real device. This guide is for the portable version for Windows x64.

## Three steps to start

**The easiest way**: download `MasterHub-Setup-x64.exe` from the [Releases](https://github.com/b22779200/starlatch/releases), close the official software and double-click it. It installs for the current user only and needs no administrator rights. To update, install the new version the same way; your settings stay. To remove it, open “Settings → Apps” in Windows and choose “Starlatch”. The settings remain in `%LOCALAPPDATA%\masterhub-rs`. The program is not signed, so Windows or your antivirus may ask first.

To use it without installing, or to try it with virtual modules, take the portable version:

1. Download the Windows ZIP and `SHA256SUMS.txt` from the [Releases](https://github.com/b22779200/starlatch/releases) of this project. Run these commands in PowerShell in the download folder and check that both hashes are the same. Then **extract the whole ZIP** to a folder of your own; do not start anything from inside the ZIP.

   ```powershell
   Get-FileHash .\masterhub-rs-windows-x64.zip -Algorithm SHA256
   Get-Content .\SHA256SUMS.txt
   ```

2. With a device: close the official software, then double-click “Start MasterHub.cmd”. Without one: double-click “Try without a device.cmd”. It runs as a normal user and opens the Starlatch window when it is ready (the browser on a computer without WebView2), usually after a few seconds and at most 30. The program is not signed, so Windows may ask the first time whether to run it. If you used a test version, its settings are copied at the first start; the originals stay as they are.

   You can also start the demo from PowerShell:

   ```powershell
   powershell -NoProfile -File .\scripts\start-masterhub.ps1
   ```

3. Click a key or knob in the picture and choose an action. When you see “Saved automatically”, it is done. To see what it does, switch to “Try it” at the top.

**Language:** the program starts in the language of Windows. Choose another one next to the globe at the top right: English, 繁體中文, 简体中文, 日本語 or Deutsch. The window, the names on the keys, the menu of the tray icon and all messages change at once. Names that you typed yourself stay as they are.

**Closing the window is not the same as quitting.** The first time you click the X, you are asked. “Keep running beside the clock” leaves the keys working; double-click the icon there to open the window again. “Quit completely” stops the keys and gives the device back to its built-in mode. Your choice is kept and can be changed under “Settings → Computer and engine”. “Quit completely” is also at the bottom of the window, on that settings card and in the menu of the icon.

When you start it from PowerShell, add `-Tray` to get the icon:

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Tray
```

Only one Starlatch runs per sign-in. Starting it again opens the console that is already there. To change the mode, choose “Quit completely” from the tray icon first and start again. Without a tray icon, use the `taskkill /PID <PID>` that the launcher shows, with the number of that run. This is a normal end: settings are saved, held keys are released and the modules get control back. Do not add `/F`; that is a forced stop, only for when nothing else works.

## The window

- **Edit / Try it**: the large switch above the picture. While editing, a click only opens the settings. While trying, you can press, turn and push; the result follows your settings but happens only on the page. No action runs and nothing is written to a device. Esc leaves it.
- **Settings**: at the top right. Language, pausing, connected services, sharing and backup, computer and engine, and about are all here.
- **The first time**: choose what you will use it for (work, coding and AI, games, streaming, or do it yourself). The picture shows the keys before anything changes; “Use this set” applies them. Nobody who already has keys sees this.
- **Base lights**: click the light strip around the base in the picture. It has the colour that you chose.
- **Remind me with the light**: further down on the page of the base lights. The strip can breathe slowly when Claude Code waits for your answer (violet), when Claude Code or Codex has finished (green) and when an AI limit is almost used up (orange). Each can be switched and tried on its own. They are off at first; only when they are on is this read, and only on this computer. The red flashing at the end of a countdown can be switched off here as well.
- **Undo**: works after a mistake, clearing, deleting a set or an import. After you close or reload the page, earlier steps cannot be undone any more.
- **Change the whole key set**: all 15 keys at once: developer, AI, monitoring, work, games, streaming, info board, and also everyday, meetings, video editing, coding, slides and videos. Click one to see what each key does, then choose “Replace this page” or “Add as a new page”. On a new page, holding the bottom right key goes to the next page and holding the bottom left key to the previous one.
- **My panels**: save the 15 keys of this page under a name and use them on any page later, up to 30 of them. They stay on this computer and are not part of an exported profile.
- **Clear this page**: at the bottom of “Change the whole key set”. Removes actions, pictures, names and values of the 15 keys of this page. Other pages, knobs, rollers, faders and lights stay. It asks first and can be undone.
- **Deleting a page or a set**: under “Change the whole key set → Name, pages, switch with a program”. Page 1 cannot be deleted alone, nor can the last set. Both can be undone.
- **Key sets**: you can have several key sets. Enter the file name of a program under “Follow a program”, and the set changes by itself when that program opens.
- **Swapping and copying keys**: drag a key onto another to swap them; hold Ctrl when you let go to copy. Or choose a key, press “Copy this one” (Ctrl+C), then paste it on another one (Ctrl+V). Action, name, picture and look go along.

### More than 15 keys: pages

A key set can have up to 10 pages. Add them under “This key set → Pages”. Each page has its own 15 keys; knobs, rollers, faders and lights are the same on all pages. To turn pages on the device, put “Previous page”, “Next page” or “Back to the first page” on keys. You can also choose “After a key press on another page, return to page 1”, or let a key show the number of the page.

Icons and names in the picture appear on the 15-key display by themselves; see [Icons on the module screens](#icons-on-the-module-screens). The colours of lights in the picture are only a hint.

### Board builder: rebuild your base step by step

Press “Board builder”, choose the modules and how the base stands. You get every layout that fits and gets power, the best first: no gaps and upright text come first, then the fewest modules to move.

- **Build it**: choose a layout and the page tells you which module comes next, which cell it goes to and where its purple corner points. With the real device it turns green and goes on by itself; in the virtual demo press “It is on”.
- **It is on, but nothing happens**: a module can fit and still have no power. The computer cannot see such a module at all, so the page lists what to check: the purple corner, one cell off, not pressed down.
- **By hand**: while you drag, the line above says whether it fits, whether it gets power and where to move it.
- **My layouts**: save up to 20. Choose a key set for one and it is switched on when you really build that layout; every module needs power and has to match in place and direction. Key settings belong to the modules and are not lost. Two modules of the same model share their settings.

Contacts and pins are worked out from published measurements and photos. If your base differs, trust the real one.

### Making the picture match your desk

The console finds out which modules are connected, where they sit on the base and which way they face. It follows within seconds when you plug, unplug or move one, or stand the base up. If it differs from your desk, or to look at a module that is not connected, arrange them yourself; your arrangement stays until that module is really moved. To start over from what was found, press “Arrange as in reality” under “Board builder” → “By hand”. The virtual demo has no real base, so new modules go to a free place.

- **Drag**: while editing, drag a module on the base to another place, or off the base to take it down. Modules beside the base can be dragged onto it. The places where the contacts meet light up: a filled dot is free, an empty circle is taken and can be swapped.
- **Click**: click a module beside the base, then a dot on the base.
- **Turn**: press “Rotate” under “Board builder” → “By hand”, or the round arrow at the lower right corner of the module. It only turns to directions that fit. If it does not fit where it is, it moves to the nearest free place and tells you.
- **Keyboard**: press Enter on a module beside the base, choose a place with the arrow keys and press Enter again; Esc cancels. For a module on the base, choose it under “Board builder” → “By hand”: Enter moves, R turns, Delete takes it down. R also works while choosing a place.

**Which port the USB cable is in**: the base does not report it, so you mark it once. In the board builder, click the port in the picture or choose it below. It lights up and is remembered. Click the new port when you change it, or the same one again to remove the mark.

One base cannot hold all modules. If something is in the way, the page explains why and offers to swap. The base can lie or stand; the modules turn with it.

A module fits only where the contacts meet, so not every place and direction works. The places of the contacts come from the data of cmh-sdk; if your base differs, the real one is right. The picture only offers places that lie fully on the base. If a real module hangs over the edge, it is drawn at the nearest place and you are told. The numbers of knobs, rollers and faders belong to the module: turning it changes neither numbers nor settings.

Modules that are not connected can be placed too. They are marked “Preview only” and can be set up and tried. If detection fails, they are marked “Unknown”, which does not mean that they are not connected. The arrangement is kept in this browser only and is not part of a profile.

## Connecting real modules

Save your work, quit the official control software, connect the device and run:

```powershell
powershell -NoProfile -File .\scripts\start-masterhub.ps1 -Mode native -Tray
```

The 15-key display and the display dial report keys only after this engine has taken over. When it does, **the screens go black first; that is normal**. The icon of every key appears within seconds. Quitting from the tray gives the modules back to their built-in mode. If the program was forced to stop and the screens stay black, unplug the USB cable of the base and plug it in again. It does not matter if you have only some of the modules; plugging and unplugging is noticed. While the official software runs, this engine does not touch the modules.

Real mode really runs the actions. Test with harmless keys first; while editing you can switch on “Edit guard” under “Settings → Computer and engine”.

Tried on real devices: keys and pictures of the 15-key display, turning and pressing of the three knobs and their places, the dual roller, the positions of the five faders, turning, pressing, pictures and brightness of the display dial, and the detected places and directions with the base lying down. Not confirmed yet: a base that stands. Other firmware may behave differently, so do not see this as a full replacement for the official software. Quit this engine before you go back to the official software. Normal use needs no administrator rights, and the program never asks for them by itself.

## Headphones, speakers and the volume of one sound

Choose a key and one of these under “Sound”:

- **Change to headphones or speakers**: choose the device and press “Use this”. The key always changes to that device.
- **Speakers or headphones**: choose two devices; each press changes to the other. It looks at what is in use now, so changing it elsewhere does no harm. It tells you if a device is not connected.
- **Louder, Quieter, Set a certain volume**: for the computer, the microphone, the program in front, a certain program, or one certain device; then louder, quieter, a fixed volume or mute. For a program, enter only the file name, such as `Spotify.exe`.

If a device that you have just connected is missing, refresh the list. Two devices with the same name cannot be told apart and are disabled in the list; rename one in the sound settings of Windows. The virtual demo shows invented devices and never changes the sound of the computer.

### Knobs and rollers: a different action for each direction

Click a knob and choose what turning it should do: the volume, the brightness of the screens, or switching the dial view. One click sets everything; for the volume, right is louder, left is quieter and pressing mutes. To give “Turn right”, “Turn left” and “Press” an action each, open “More settings”; rollers have “Roll up” and “Roll down”. Dragging “Louder” or “Quieter” onto a knob does the same.

Knobs that you set up before keep working: those for volume now always get louder to the right and quieter to the left; other actions still do the same in every direction until you set them separately. A knob has one name and one usual picture.

### Several uses for one knob

The three knobs and the display dial can each have up to 4 uses, such as volume, brightness and changing tracks. Click a knob and add a use; after that, **pressing the knob changes to the next use**, and the display dial shows which one it is. Turning is set for each use, the other actions are shared. With two or more uses, “Press” always changes the use; for something else take “Hold” or “Double press”.

You can also set an action for turning while pressed, for example volume when turning and next track when turning while pressed.

### Hold, double press, taking turns

Keys and knobs can have separate actions for “Press”, “Hold” and “Double press”. With only “Press”, it runs at once; with one of the others, it has to wait a moment to tell them apart.

“Two actions in turn” makes a key do one thing the first time and another the second time. If one did not work, the next press tries the same one again.

When an action fails, its key flashes red for two seconds and the page explains why.

### Lights of knobs and faders

Click a knob or fader and choose under “Lights”:

- **Leave alone**: Starlatch leaves the light alone. It shines as the module likes, usually changing through the rainbow after being plugged in.
- **One fixed colour, Breathing**: choose a colour, or mix your own with the last box.
- **Slow colour change, Rainbow**: the module changes the colours by itself.
- **Off**.

Each key set can have its own lights, or a whole module can be the same. This is not stored in the module; Starlatch sets it again when it is connected. After you quit, the lights stay as they were last and return to normal after unplugging.

### Faders

Click a fader and choose what it controls: the sound of the computer, the microphone, the sound of one program or the brightness of the monitors. Its position is the value, and each of the five can control another program. A program has to be playing sound. With any other action, such as play, each push runs it once.

### What the display dial shows

Click the display dial. At the top, choose the icon of the action, your own picture, clock, volume, temperature or load of CPU and GPU, memory, network speed, the song that is playing, date, weather, or the status and limits of Claude Code and Codex. Every key set can differ, or press “Show this in every key set”. While you change volume or brightness, the number is shown, and 1.5 seconds later the usual picture is back; if you chose a picture for that action, that one is shown instead.

The CPU temperature is the one that Windows gives for the mainboard, not for each core. For graphics cards, only NVIDIA can be read. “--” means that there is no value.

- **The song that is playing**: cover and title; long titles scroll, at a speed that you choose. Without music, the icon of the action is shown.
- **Weather**: choose a place first; nothing goes online before that. While something shows the weather, it asks about every 20 minutes and sends only the rough coordinates of that place. Source: Open-Meteo.com (CC BY 4.0). “Do not fetch the weather” stops it.
- **Claude Code and Codex**: working, waiting for you, done, idle or not running. Only the status that these programs leave on the computer is read, never the chats, and their settings are not changed. While one waits for you, the key or dial flashes orange until you answer.
- **AI limits**: what is left of the 5 hours and of the week for Claude, Codex and Antigravity, also both together. The number is **what is left**: orange from 30%, red from 10%. The dial also says how long until it resets. “Time to reset” has one line for each limit: `5D14H` is 5 days and 14 hours, `3H07M` is 3 hours and 7 minutes, `45M` is 45 minutes. The limits are asked from the official program of each service (Claude Code, Codex CLI, Antigravity CLI), which has to be installed and signed in. The page “AI limits” lets you sign in, add another account, choose which account is shown, switch off what you do not use, and set the interval: 1 to 60 minutes or only when you press the button; Antigravity at most every 2 minutes and with one account for now. You sign in inside the official program; this program neither sees nor stores passwords or credentials. After a failure the last number stays, and the page says when it was updated; once a limit has reset, “--” is shown instead of an old number.
- **Several accounts**: after a second account is added under “AI limits”, every key and every view of the display dial can show an account of its own under “Which account?”. Without a choice they follow the page “AI limits”. Each account has a name and a colour. You can rename it on that page; up to eight letters are easiest to read. “5 h, all accounts” and “week, all accounts” show up to three at once.
- **Free disk space**: of the drive with Windows, in GB.

### Several views on the display dial

After the first choice, “Add a view” adds another one, up to 10. You can change their order.

- **With a knob or roller**: click it and choose “Use it to change what the display dial shows”. Clockwise is the next view, counter-clockwise the previous one, and the last is followed by the first. The display dial itself can still control the volume.
- **By itself**: choose every how many seconds (3 to 60) the next one comes, or “Do not change by itself”. After you turn to a view, the time starts again there.
- A key can do it too; the actions are under “More”.

### Values on keys, and the idle screen

Click a key and choose what pressing it should do: the most used actions are there at once, everything else is sorted by kind, or just type. Hold, double press, picture and name are under “More settings”. For a key that always shows the time, a temperature or an AI limit, choose “Show information”; every choice is drawn as it will look. Pressing the key still runs its action. If the key was empty, it gets one that fits: Task Manager for values of the computer, the usage page for Claude and Codex, the Explorer for the disk, the calendar for the date, a weather page for the weather and mute for the volume; none for the clock.

Under “Idle screen” on the first page you choose what each of the 15 keys shows when nobody has used them for a while; the others stay black. While it is shown, **the first press only brings the icons back**; press again to run the action. Knobs, rollers and faders are not affected.

### Timers

“Countdown or Pomodoro”: press to start; the key shows the time left and the lights flash at the end. “Stopwatch”: press to start or pause, hold to reset.

### Opening a program

Choose “Open a program” for a key and take a program from the list of the Start menu, or paste the full path of a program, file or folder. The key gets the icon of that program, which you can change. In an imported profile, such keys run only after you agree.

### Typing a text

Choose “Type a text” and enter the text. A press types it into the window in front without touching the clipboard. Up to 500 characters; a line break presses Enter. A clean export empties the text. **Never enter a password.**

### Brightness

“Screen brightness and direction” on the first page sets the 15-key display and the display dial, and when and how far they dim if not used. Touching any control brings them back, and that touch still counts. The same page sets the monitors of the computer, all together; external ones have to support DDC/CI, which some need switched on in their own menu. Knobs, rollers, faders and keys can do this as well.

When the computer is locked, asleep or its screens are off, the screens and lights of the device go off too and come back by themselves; you can switch this off on the same page. “Turn off screens and lights” can also be put on a key; touch anything to bring them back.

Pictures are turned upright to match how the module sits. If one is still crooked on the device, press “Turn pictures by 90 degrees” on the same page; “Back to automatic” undoes it. Only the picture on the device changes; the preview is always upright.

Keys remember devices by name, and an export contains it. If the name contains yours, rename the device or remove that key before sharing. On a computer without a device of that name, it has to be chosen again.

## Icons on the module screens

The 15-key display and the display dial show icons and names by themselves, just as in the picture on the page. After a change they follow within seconds; there is nothing to send. Keys without an action are plain dark.

To use your own picture, choose a key or the display dial and press “Choose my own picture”.

- PNG, JPG, WebP, GIF and BMP of any size up to 20 MB. Photos are turned upright and never stretched.
- “Fill and crop” fills the key and cuts off the rest; “Show all of it” shows the whole picture and fills the gaps with a colour.
- Drag to move, use the wheel to zoom, or the arrow keys and + and −.
- The name is written on the picture. Untick “Show the name on the picture of the key” to leave it out, on the usual icon, too.
- Without your own picture, “Icon, background and text” changes the icon, the background and the size and place of the text, or shows only one of them. “Use this background and text for every key on this page” applies it to the whole page.
- Changes are saved and sent by themselves. “Back to the default icon” goes back.
- An animated picture on a key can have up to 1.5 MB. Transparent parts get a background colour. For a film across all keys, see the video wall below.
- When you turn or press the display dial, the icon of that action is shown for 1.5 seconds. To use your own picture for it, choose the action first and then its picture.

Please note:

- “Sent” means that the computer has sent the picture. The module does not report whether it is shown, so look at the device.
- If sending fails, it is tried again a few times. If it still fails, check the cable and press “Send again”.
- Pictures come back after closing the page, a restart, a replug or a pause.
- Pictures are kept in the settings folder of this computer. An exported profile does not contain them; your friends see the usual icons.
- The display dial is round, so the corners are cut off. The circle that you see when cropping is what it shows.

### Icon style

Press “Icon style” and choose one of 30. The keys and the screen of the dial change together, in the picture and on the device, with their background, icons, colour of the text and ring. The first time, a style takes a few seconds to get ready.

- **Moving (10)**: Star latch, Tide, Equalizer, Clockwork, Bloom, Star path, Reel, Surge, Iris and Paper plane. The keys move gently. On the dial, volume, brightness, temperatures, AI limits and reset times each have a scene of their own, and turning right, turning left, one press, two presses, holding, and turning while held each have a movement of their own.
- **Still (20)**: Circuit, Steel, Two-tone, Titanium, Arcade, Compass, Critters, Gale, Gauge, Folded light, Starlatch, Index, Sashiko, Diner, Neon tube, Pudding, Red seal, Misty peaks, Marquee and Vinyl.
- **As before**: the earlier look.

If you would rather have no movement, or want to save resources, switch off “Let moving styles move”. Closing the window does not stop it.

Each style draws all 153 icons in its own way. Your own pictures, names and chosen colours stay.

**Figures behind the AI limits**: a faint original figure is behind the numbers, one for each service. At the end of the same page you can choose “My own picture” or “None”. Your own picture stays on this computer and is not part of an export.

## 15-screen video wall

“15-screen video wall” on the first page spreads a picture or film over the 15 key screens. It is centred and cropped by itself; you can drag, zoom or fit it, then press “Put it on the 15 screens”.

- Up to 8 walls. They can take turns, or play only with a certain key set; a set without its own plays those for every set.
- Any key brings the icons back. **The first press only does that**; press again to run the action. Knobs, rollers and faders are not affected.
- It plays again after 30 seconds without a press; you can change the time or switch this off. Editing a key brings the icons back, too.
- Films can be 30 seconds long, have no sound and repeat. Choose 10, 15 or 20 pictures per second; 15 is usually fine, and more is more work for the computer. For a longer film you choose where to start.
- Films that the browser cannot read (WMV, AVI and others) are converted by Windows: the first 5 minutes, files up to 1 GB, and temporary files are deleted afterwards. Without a decoder in Windows it does not work, and the page says so.
- Each screen has only 72 × 72 dots and the gaps hide a little, so small text is hard to read.
- The computer sends the film all the time, so it stops when the computer sleeps or Starlatch ends. Playing for many hours has not been tested.
- If the module is turned later, choose the file again.
- With “Edit guard” or a pause, keys cannot bring the icons back; press “Back to the icons” on the page.

## Did the volume change?

When a key or knob changes the volume of the computer, the volume bar of Windows appears. In these cases it does not, but the volume still changes as set:

- The computer is muted, and stays muted.
- A fixed volume that is already set.
- Ctrl, Shift, Alt or the Windows key is held.
- It was the volume of a program or the microphone; Windows never shows those.

While the page is open, it says below the picture which control was used, what it did and how loud it is now.

## Record actions: do it once, then repeat it with one key

Choose a key and then “Record actions”. The action it had becomes the first step. Steps can be recorded or added by hand, also mixed.

Instead of recording you can open “Use a ready-made one”: copy the whole page, copy to another window, paste and send, save and look at the page, click on and on, scroll down slowly, reload regularly. Every step can be changed afterwards.

### Recording

1. Press “Start recording”. A red “● Recording” sign appears at the top of the screen. Until it is gone, everything done with keyboard and mouse is recorded, in other programs, too.
2. Do what you want to record.
3. Press **Ctrl+F12** or click the red sign. Back on the page, the steps have been added.

- For the keyboard only, untick “Record the mouse, too” first.
- Usually it is tidied up into steps such as “Press Ctrl + C” or “Double click”. To keep how long each key was held, for games or drawing, tick the box for that.
- The waits between steps can be as you made them, always 0.1 seconds, or none.
- Clicks go to **a fixed place on the screen**. If the window moves or changes its size, they miss. A shortcut is more reliable where there is one.
- At most five minutes or 1,000 actions; then it stops by itself.
- Windows does not let normal programs record or control windows that run as administrator.
- What was recorded is kept as text in the settings. **Never record a password.**

### Building

- **Add a step**: any action, a wait, holding or releasing a key, the mouse, or a repeated part. Open a step first to add the new one after it.
- **Change a step**: click it. Drag the dots on the left to change the order, or use ↑ ↓. Every step can be copied or removed.
- **A place for the mouse**: choose “Always in the same place”, press “Use the mouse position in 3 seconds” and move the mouse there.
- **Repeat**: the whole sequence once, several times or on and on. To repeat only some steps, add a repeated part and drag the steps into it; these can be up to four deep.

### Stopping

**Press the same key again to stop at once.** All held keys and mouse buttons are released. The stop button on the page, a pause from the tray and unplugging the device stop it, too. Other keys keep working during a long sequence. Only one long sequence runs at a time; starting another one stops the first.

### Snippets

Save steps that you use often as a snippet with a name and use it in the sequences of other keys. Changing the snippet changes all of them. If you delete it, those sequences keep its steps. A snippet cannot contain another one.

A sequence can have 512 steps and five minutes of waiting in total, not counting repeats; there can be 100 snippets. “Try it” only shows it on the page and never touches keyboard or mouse. Searching for pictures or colours on the screen is not offered.

## Backup and earlier settings

Under “Settings → Sharing and backup”:

- **Full backup**: keys, pictures and video walls in one file, for a new computer. It is for yourself; **do not share it**. Use the clean export for that.
- **Go back to earlier settings**: before you begin to change something, the state is kept, up to the last 10 times. Choose one to go back; the state before going back is kept, too. This covers keys and pictures, not video walls.

## Starting with Windows

Switch on “Get the keys ready when I sign in” under “Settings → Computer and engine”. Starlatch then starts in real mode in the background at the next sign-in, without a black window; use the tray icon to control or quit it. This is off by default and needs no administrator rights.

After an update or after moving the folder, you are asked to switch it on again. If you disable it in the Task Manager, Windows does not tell Starlatch, and the console still shows it as on.

## Profiles from other people

Get a JSON profile for this program (under 256 KB) from a source that you trust. Go to “Settings → Sharing and backup”, save your own settings with “Export clean profile file” first, then press “Import a profile file safely” and choose the file.

You see which keys are safe, which need your consent and which cannot be used. For the first time choose “Import safe keys only”. Choose “Approve and import all” only if you understand and trust every program, command and control of other software in the list. If you are not sure, close it; choosing a file changes nothing. The check is valid for ten minutes.

An import adds key sets. Those with the same name are renamed, and all of yours are kept. For sharing, use only “Export clean profile file”. Never send the settings folder, passwords, tokens, private paths, serial numbers or screenshots with personal data. A clean export may leave out actions that cannot be shared.

## Checking a plugin

Open the manifest (JSON) of a plugin and paste all of it into “Settings → About → Check a plugin manifest”, then press “Check this manifest”.

You see its name, the number of actions, the permissions that it asks for and whether it is high-risk. Plugins that use the network, start programs, or read or write files are. A manifest with a wrong format, one that tries to reach other folders and one that hides its risk are blocked.

Only the text is checked. Nothing is downloaded, installed or run, and Starlatch cannot run plugins yet. The author wrote the manifest, so **passing the check does not make a plugin safe**. Use only sources that you trust.

## OBS on this computer

In OBS, open “Tools → WebSocket Server Settings”, enable the server and authentication. OBS needs WebSocket v5. Note the port (usually `4455`) and the password. Do not open your router or firewall for it.

Enter the same port and password under “Settings → Connected services” in “OBS connection on this computer” and press “Save and connect”; a little later press “Check the connection”. When it is connected, give a key an OBS action. Choose the scene or the source of sound from the list of what OBS has; while OBS is closed you can also type exactly the same name. If OBS is opened later or once more, Starlatch connects again by itself.

The virtual demo only simulates this. To control OBS, use real mode, and test with a harmless scene first. The port of OBS has nothing to do with `17890` of the console.

The password is kept in the Windows Credential Manager of this account, apart from what you share. An empty field keeps it; to remove it, tick “Delete the saved password” and save. Only `127.0.0.1` is used; other computers cannot be entered.

## Streamlabs Desktop on this computer

1. Open Streamlabs Desktop.
2. Under “Settings → Connected services”, press “Save and connect” in “Streamlabs connection on this computer”. Usually no token is needed.
3. When it is connected, give a key a Streamlabs action: scene, streaming, recording or mute. Names have to be exactly as in Streamlabs.

If Streamlabs is opened later or closed in between, Starlatch tries again every 10 seconds. “Disconnect” ends that.

## Discord on this computer

Discord limits voice control strictly. Please read this first:

- You need the ID of an application that you made on the Discord developer site and a token with `rpc`, `rpc.voice.read` and `rpc.voice.write`. Starlatch does not get the token for you.
- Only partners approved by Discord can offer this to everybody. Any other application works only for accounts on its list of testers.
- Tokens expire. The console then says that Discord does not accept it, and you have to save a new one.

Enter both under “Settings → Connected services” in “Discord voice connection” and press “Save and connect”. Then keys can mute, deafen and change the voice mode.

**Without a token:** set a shortcut for mute or deafen in Discord under “User Settings → Keybinds”, and give a key “Own shortcut” with the same shortcut in Starlatch. This needs no connection.

Both connections use only programs on this computer. Tokens are kept in the Windows Credential Manager, never in a profile or an export, and are not shown again. Both were tested with simulated programs and not yet with the real Discord and Streamlabs; reports without personal data are welcome.

## Settings and problems

Settings are in `%LOCALAPPDATA%\masterhub-rs\<mode>-<port>\`; the virtual demo uses `virtual-17890`. Another mode or port has other settings; nothing is lost. To move keys, use the clean export and import. Quit the engine before you back up the folder, and never publish connection data.

| Problem | What to do |
| --- | --- |
| It says that it is already running | That is normal, and the console opens. To restart or change the mode, choose “Quit completely” from the tray icon first. Use `-AllowMultipleInstances` with another `-Port` only if you really want two copies. |
| The engine is not found | Extract the whole ZIP; `hub-daemon.exe` has to be beside `scripts` and must not be in quarantine. Check source and hash again. Do not switch off your virus scanner. |
| PowerShell scripts are not allowed | Check source, hash and content, then unblock the file in its properties if your organisation allows it. If scripts are forbidden, ask your administrator; do not change the policy of the computer. You can also start the program directly, see below. |
| The port is in use | Another program uses it. Take `-Port 17891`. The launcher never opens an unknown service. |
| No browser opens | If the launcher says that it is ready, open `http://127.0.0.1:17890` yourself, with your port. |
| The engine ends or times out | Start it directly as shown below to see the error. Do not run it as administrator. Report version, mode and the error without personal data. |
| OBS is not connected or the password is wrong | Check that OBS is open and port and password are the same, then save again. Never put the password into a report. |
| Streamlabs is not connected | Check that Streamlabs Desktop is open and both programs run as a normal user. If a token was refused, tick “Delete the saved token” and save. |
| Discord does not accept ID or token | Check the ID, that the token has not expired and has the three permissions, and that the account is on the list of testers. Otherwise use a shortcut. |
| The page says that the engine is not running | Start it again; the page reconnects within ten seconds and tells you if the last change was not saved. |
| The modules are in the wrong place | The arrangement is kept in the browser. After changing the browser or port or clearing its data, arrange them again. |
| The modules do nothing | The default is the virtual demo; use `-Mode native -Tray`. Check for a pause, the edit guard and the official software. Windows may block control of programs that run as administrator. |
| Lights, pictures or directions are wrong | Quit the engine and keep the settings. Report the model and firmware version, never the serial number or the full device path. |

To start without a script, run this in PowerShell in the extracted folder and open the browser yourself. Settings are saved in the current folder, which has to be writable:

```powershell
.\hub-daemon.exe --serve --mode virtual --port 17890
```

Errors are shown in that window. `Ctrl+C` ends it; closing the window ends the engine, too. If Starlatch is already running, the second copy explains that and ends. The files are not signed yet. If Windows asks, check source and hash first; a hash does not replace a source that you trust.

## More

You do not need to know the parts of Starlatch to use it. If you are curious:

- [All parts](https://github.com/b22779200/starlatch/blob/main/README.md)
- [`hub-probe`, capturing hardware data](https://github.com/b22779200/starlatch/blob/main/docs/HARDWARE_CAPTURE_GUIDE.md): a command-line tool that is not in the portable version
- [`hub-plugins`, the format of plugins](https://github.com/b22779200/starlatch/blob/main/docs/plugin-sdk.md)
- [The local API](https://github.com/b22779200/starlatch/blob/main/docs/daemon-ipc.md)
