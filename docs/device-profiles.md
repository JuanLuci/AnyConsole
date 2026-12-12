# Device profiles

The app picks some core options by itself from what the phone can take: a
strong phone gets a higher internal resolution, a weak one keeps the core's
defaults. The code is in `shell/src/main/java/com/anyconsole/shell/profile`, the
rules in `shell/src/main/assets/device_profiles.json`.

## Tiers

Every device gets one tier: `LOW`, `MID`, `HIGH` or `TOP`.

- A chip in the known list (`DeviceTiers`, by `Build.SOC_MODEL`) has its tier.
  Snapdragon and Dimensity part numbers also match with a suffix (`SM8550P`,
  `SM8550-AB`), but not as another number (`SM85501`). Below Android 12 there is
  no `SOC_MODEL`, so the board name stands in for it (Qualcomm boards are named
  after the chip, `kona` is the SM8250).
- Any other chip is judged by its RAM: under 3.5 GiB is `LOW`, anything else
  `MID`. Only the chip list gives `HIGH` or `TOP`: cheap phones with plenty of
  RAM and a weak GPU are common, and a strong phone missing from the list only
  keeps the cores' defaults.
- Under 3.5 GiB of RAM is `LOW` whatever the chip.

## The rules file

```json
{
  "format": 1,
  "rules": [
    {
      "id": "ppsspp-resolution-high",
      "match": { "tiers": ["HIGH"], "core": "ppsspp", "console": "psp" },
      "options": { "ppsspp_internal_resolution": "960x544" },
      "source": "https://github.com/hrydgard/ppsspp/blob/<commit>/libretro/libretro_core_options.h#L325-L346"
    }
  ]
}
```

| Field | |
|---|---|
| `id` | Unique name. Shown later as the reason an option was set. |
| `match.tiers` | Tiers it applies to. Missing: any tier. |
| `match.chip` | Regular expression for the whole `SOC_MODEL`, ignoring case. |
| `match.core` | The core's id in the catalog (`ppsspp`, `dolphin`). |
| `match.console` | Console id (`psp`, `gc`, `wii`). |
| `options` | Core option key to value. Strings only. |
| `source` | Link, at a pinned commit, to where the core declares the option. |

A missing condition matches anything. Every rule in the shipped file names a core and a source
(checked by `DeviceProfilesAssetTest`).

Anything wrong in the file (broken JSON, another `format`, an unknown field, a
wrong type, a bad regular expression, a repeated `id`) makes the whole file give
no options. Nothing crashes, and half a file never applies.

## Which rule wins

Each option is decided on its own. Of the rules that match and set it:

1. The most specific wins. A condition outweighs all the ones below it together:
   `chip`, then `core`, then `console`, then `tiers`.
2. Between equally specific rules, the later one in the file wins.

## Adding a rule

- Read the option in the core's own libretro code, at the commit the cores
  repository builds, and link that place in `source`. No guessed keys or values.
- Be conservative. When unsure, leave the core's default: a wrong value costs
  the user speed in every game.

## When a game starts

`GameActivity` sends the core options before `loadGame`, weakest first
(`CoreOptionLayers`):

1. the core's own default and the plugin's default (the core starts with them;
   nothing is sent);
2. the device profile;
3. what the user chose for the core;
4. what the user chose for the game.

The user's choice always wins. Profile values are never saved in
`CoreOptionStore`: they would look like the user's choice and stop following the
rules.

- **Which core.** A downloaded core is its catalog id. A plugin APK is ours when
  its package is `works.emucore.<id>` or `com.anyconsole.core.<id>` (the older
  name) with a single segment after the prefix; any other plugin is a third-party
  core and gets no profile, because its options may differ (`ProfileCores`).
  Saved options keep using the core key they always had.
- **The switch.** Settings, "Automatic settings for this phone", on by default.
  Off sends exactly what was sent before device profiles existed.
- **The game menu.** A core option whose value came from the profile says
  "Automatic for this phone". After the user changes one, an "Automatic" button
  forgets that choice where the menu is saving (all games or this game only) and
  sends the profile's value again. In "this game only", it is offered only when no
  choice for the whole core would win instead.
- **Problem reports.** They carry the switch, the tier, whether the chip is in the
  list, the raw `SOC_MANUFACTURER`, `SOC_MODEL`, `BOARD` and total RAM, and the
  rules each installed core gets. The game's log line `device profile:` says what
  that game got.
- **Online play.** Not handled yet: see the pull request for issue #8.
