# AnyConsole — shell design

Direction chosen by Juan on 2026-12-05: **"Spotlight"** ("Destaque"), a clean layout, in landscape, designed for controllers first and working well with touch.
Before it, three more conceptual directions were ruled out (Phosphor, Label, Archive), for being too "far out".

## Principles

1. **Always landscape.** The phone is already held sideways to play; the library is too. One screen, one reading axis: the game in focus at the top, horizontal rows below.
2. **Controller first, touch alongside.** Everything is reachable with the D-pad and A/B. Focus is always visible (outline + slight scale-up). With touch, the first tap selects and the second opens, like A on the controller.
3. **The game is the star.** Whatever is in focus takes the top of the screen. The surrounding UI is graphite and unobtrusive.
4. **Clean.** One typeface family, one accent color, no decorative gradients (only the fade that makes text readable over the art), no shadows.
5. **Its own identity.** It doesn't copy the Xbox, PlayStation, Switch or Steam dashboards: no blades, no colorful system tiles, no brand icons or colors.

## Tokens

The tokens live in `shell/src/main/java/com/anyconsole/shell/ui/theme/`. No screen uses a loose color, font or radius.

### Color

Colors come from a **palette** (`ui/theme/Palette.kt`). The user picks only four colors; the rest is derived from them, so any palette stays coherent:

| Token | Where it comes from | Graphite (default) | Use |
|---|---|---|---|
| `background` | picked | `#101216` | screen background |
| `surface` | picked ("Cards") | `#171A20` | cards, dialogs |
| `accent` | picked ("Accent") | `#EEF0F4` | main button, focus outline, active rail item |
| `text` | picked | `#EEF0F4` | main text |
| `surfaceRaised` | `surface` + 3.5% of `text` | `#1F2127` | focused card, fields |
| `line` | `surface` + 9% of `text` | `#2A2D33` | 1 dp dividers |
| `textSecondary` | `text` + 33% of `background` | `#A5A7AB` | supporting text |
| `textMuted` | `text` + 58% of `background` | `#6D6F73` | metadata, inactive icons |
| `onAccent` | `background` or `text`, whichever has more contrast with `accent`; black/white if neither reaches 4.5:1 | `#101216` | text on `accent` |
| `ghost` | `text` at 12% (20% pressed) | | secondary button |
| `danger` / `success` | fixed, darker on a light palette | `#FF6B6B` / `#4FD18B` | remove, error / core ready |

Graphite's grays used to be slightly bluish by hand; derived, they come out neutral (up to 16 steps less blue). The difference is small and the gain is that every palette follows the same rule.

The product's accent color **hasn't been chosen yet** (Juan is going to look for references). Meanwhile Graphite uses the UI's own white. Changing the default means changing `Presets.Graphite`.

Covers that don't exist yet are generated from the title: a color from a fixed palette of 8 dark, desaturated tones (picked by the title's hash), with simple geometric shapes and the console name. When there is real art, it goes in the same place.

### Typography

A single family: **Manrope** (SIL OFL; license in `assets/licenses/OFL-Manrope.txt`). It is bundled in three static weights (`res/font/manrope_medium|bold|extrabold.ttf`), generated from the variable font with fontTools, because Compose didn't apply the weight variation to a resource font and everything came out in the thinnest weight. Juan found the four candidates equivalent; Manrope stayed because it's compact, which helps with long game titles.

| Style | Size / weight | Use |
|---|---|---|
| `display` | 34 sp / 800 | spotlighted game title |
| `title` | 22 sp / 800 | screen title, empty state |
| `heading` | 15 sp / 700 | row title |
| `body` | 14 sp / 500 | running text |
| `label` | 13 sp / 700 | buttons, name on the tile |
| `overline` | 11 sp / 700, letter spacing 1.2 sp, uppercase | console · last played |
| `caption` | 12 sp / 500 | metadata |

### Shape and space

- Radii: 8 dp (chips, buttons), 12 dp (tiles and cards), 16 dp (dialogs, overlay panels).
- 4 dp grid. Side margin of the content: 24 dp after the 72 dp rail.
- Focus outline: 2 dp in `accent`, 3 dp away from the tile.

### Motion

| What | How |
|---|---|
| Tile focus | scale 1.00 → 1.06, spring with no bounce (`dampingRatio 1`, medium stiffness); outline appears in 120 ms |
| Spotlight change | 220 ms cross-fade on the art and the text |
| Screen change | 180 ms fade |
| Press | scale 0.96 while pressed |

Nothing moves by itself: no auto-carousel and no looping animation.

### Tone

Short, direct and in the second person ("Your games", "Add your first game"). Buttons are verbs ("Play", "Add game"). Errors say what happened and what to do. Strings in English by default, with a translation in `values-pt-rBR`.

## Screens

### Library (home)

```
┌────┬──────────────────────────────────────────────────────────┐
│ ▦  │  PS2 · PLAYED YESTERDAY                          21:40   │
│ ⌁  │  Lunar Drift                       (game art             │
│    │  ARMSX2                              fills the top)      │
│ ＋ │  [ Play ]  [ Details ]                                   │
│    │                                                          │
│    │  Recently played                                         │
│    │  [▣▣▣▣]  [▢▢▢]  [▢▢▢]  [▢▢▢]  [▢▢▢]  →                  │
│    │  PlayStation 2                                           │
└────┴──────────────────────────────────────────────────────────┘
```

- **Rail** (72 dp): Games, Cores, Theme, and "Add game" separately at the bottom. The active item has a 3 dp bar in `accent`.
- **Spotlight**: shows the game in focus (D-pad) or the last one tapped. By default, the last one played. Overline with the console and "played X ago", a large title, the core name, **Play** and **Details** buttons.
- **Rows**: "Recently played" (if any) and then one row per console, in alphabetical order. 16:9 tiles, 176 × 99 dp.
- **Details** (button, or Y on the controller): dialog with file, console, core and **Remove from library**.
- **Controller:** the first direction key takes focus to the main button (Play/Continue), not to the rail. The focused row always sits against the top of the list, with its title in view.
- **Add game**: the system file picker. The shell keeps the URI's persistent permission and picks the core by extension (`library/CoreMatch`): the core that declares the extension wins over the generic one (`*`). If more than one specific core opens the file, it asks which to use. If none opens it, it explains which extension was missing. At play time, the choice is made again: if the stored core was uninstalled, or it was generic and now there is a specific one, the game opens in the best candidate.

### Cores

List of installed cores in wide cards: console abbreviation, core name, version, accepted extensions and the state ("Ready"). Each card has **App info**, which opens the system screen, where it can be uninstalled. At the end, a card explaining what a core is and why it's a separate app.

### Theme

Third destination on the rail ("Theme", painter's palette icon). A vertical list:

1. **In use**: a card with the thumbnail and name of the current palette and the actions that apply to it: **Customize** (ready-made: opens the editor with a copy), **Edit** and **Delete** (user's) and **Restore default** (when it isn't Graphite). Customize/Edit is the main button, which gets focus on the controller's first key press.
2. **Ready-made**: Graphite, Midnight, Ember, Moss, Arcade and Paper (the only light one). Each card is a thumbnail of the library painted with the palette: rail, spotlight with buttons, a card in `surface` and the row of tiles with the first one in focus.
3. **Your palettes**: "New palette" (starts from the palette in use) and the ones the user created.

Tapping a card (or A) **applies it right away**, to the whole app: the result is the screen itself. Y on a card opens its editor directly. Delete asks for confirmation; if the deleted palette was in use, it goes back to Graphite.

**Palette editor** (takes the content area; back cancels):

- On the left: name (empty becomes "My palette N"), the four colors as dots (Background, Cards, Accent, Text; starts on Accent) and, for the chosen color, **hue, saturation and brightness** bars and a **hex** field. The bars work with touch (tap or drag) and the controller (left/right, holding repeats).
- On the right: a **preview** with real text (a miniature library and a details card), a readability notice and **Save** / **Cancel**.
- The editor's controls use the theme in use; only the preview uses the draft. That way a bad palette never makes the editor unreadable.
- **Readability** (WCAG contrast): text against background and cards below 3:1 **blocks saving** ("Text can't be read..."); between 3 and 4.5:1 it only warns; accent against the background below 2:1 warns that the focus outline will disappear.

Stored in `SharedPreferences` "theme" (id of the palette in use + the user's palettes as JSON, colors in hex). The window background follows the palette, so Graphite doesn't flash behind the camera cutout.

### Empty states

| Situation | Title | Action |
|---|---|---|
| No core | "Install your first core" + an explanation that each emulator is a separate app | **Search again** |
| Cores, but no game | "Add your first game" + extensions accepted by the installed cores | **Add game** |

In place of the spotlight art, the empty state shows a geometric illustration (three overlapping shapes: cartridge, disc and handheld, outline only).

## In game (designed, not implemented yet)

Input and `GameActivity` belong to another session. This section defines only the look and behavior. The mockup is in [`docs/design/ingame.html`](design/ingame.html).

### Pause overlay

- **How it opens:** the controller's menu button (`KEYCODE_BUTTON_MODE`), Start + Select together, the back gesture, or the discreet handle at the top center of the screen (a 40 × 6 dp pill at 30% opacity).
- **Layout:** the game frame shrinks to about 58% and slides to the right, dimmed to 60%, so you can see where you stopped. On the left, a 320 dp panel in `surface` with:
  - game title, console · core;
  - **Resume** (initial focus), **Save state**, **Load state**, **Switch core**, **Controller**, **Quit game**.
- **Save states:** when focusing Save or Load, a row of 4 slots opens to the right of the menu with a thumbnail (captured from the Surface with `PixelCopy`, on the shell side), time and "empty". Saving to an occupied slot asks for confirmation on the slot itself ("Replace?", A again).
- **Switch core:** lists the cores that open the game's extension, with the current one marked. Switching restarts the game, and the notice says so beforehand. Save states don't migrate between cores.
- **Motion:** opens in 200 ms (the frame shrinks and the panel comes in from the left); closes in 160 ms.

Dependencies for the IPC/input session (I didn't edit any of this):
- the contract has no `pause()`/`resume()`; the overlay needs to pause the core;
- save thumbnail via `PixelCopy` on the `SurfaceView` (can be done in the shell alone);
- switching core = shutting down the current one and reconnecting with another `CoreInfo` using the same URI.

### On-screen controller

Designed for 20:9 in landscape, with a 24 dp margin from the edges and outside the camera hole area.

```
 [L2][L1]                    ═                    [R1][R2]

                                                     (Y)
   ┌─┐                                           (X)     (B)
 ┌─┘ └─┐   ( ◯ floating analog stick )              (A)
 └─┐ ┌─┘
   └─┘              [select] [start]
```

- **Left:** cross D-pad (132 dp) in the bottom corner. The analog stick is **floating**: it appears where the thumb touches, in the lower-left half outside the D-pad, with a 56 dp radius.
- **Right:** diamond of 60 dp buttons. The position follows the `BUTTON_*` mask (A at the bottom, B on the right, X on the left, Y at the top). The label may change per core, without using brand symbols.
- **Shoulders:** L1/L2 and R1/R2 as 72 × 40 dp pills in the top corners.
- **Center:** Select and Start as small pills at the bottom; the menu handle at the top.
- **Look:** 1.5 dp outline in white at 35%, white fill at 8%, label in Manrope 700. Pressed: fill at 30%, scale 0.94 and a short haptic tick.
- **Settings:** overall opacity (default 70%), size (80–130%) and an edit mode (drag to move, pinch to resize), saved per console.
- **Hides by itself** when a physical controller is used and comes back on the next touch on the screen.

## Where it is in the code

| File | What |
|---|---|
| `ui/theme/Theme.kt` | `AcColors`, `AcType`, `AcShapes`, `AcMotion` and `AnyConsoleTheme` |
| `ui/theme/Palette.kt` | ready-made palettes, token derivation, contrast, hex and HSV (pure Kotlin, tested in `PaletteTest`) |
| `ui/theme/ThemeStore.kt` | palette in use and the user's palettes |
| `ui/appearance/` | Theme screen, palette editor, color bars, thumbnails and preview |
| `ui/components/` | rail, tile, buttons, generated cover, icons, focus modifier |
| `ui/library/` | library, spotlight, details and core choice dialogs |
| `ui/cores/` | cores screen |
| `ui/empty/` | empty states and illustration |
| `library/` | `GameLibrary` (added games, in `SharedPreferences`) and the console catalog |

## Screenshots (POCO F6 Pro, 2026-12-05)

In `docs/design/screens/`. The library uses test games (fake files opened by the `testpattern` core, with the console swapped in the seed just to show the rows).

| File | Screen |
|---|---|
| `00-no-cores.png` | empty state with no core at all |
| `01-no-games.png` | empty state with a core, no games |
| `02-library.png` | library, with the most recent game in the spotlight |
| `03-cores.png` | cores screen |
| `04-details.png` | game details dialog |
| `05-dpad-focus.png` | D-pad navigation: focus on the second row, aligned at the top |
| `06-library-mgba.png` | library with the test ROM added through the picker and mGBA chosen by extension |
| `07-mgba-running.png` | the same game opened in the mGBA core from the library |
