# Simple Fog Control 2.0.3

A port of [SimpleFogControl](https://github.com/Draradech/SimpleFogControl) by Manuel Kasten (MIT),
rewritten in Rust for Horizon on Minecraft 26.4.1. The original patches three vanilla fog classes; this
port does the same work in Horizon's `render_fog` hook, so it changes no game code and needs no mixin.

Built for Horizon Nightly 2026-12-24 (`ee172b7b26ebc080a62d0914363e5e3c4de68c84`).

## Settings (Options > Mods > Simple Fog Control)

Every begin and end is a percentage of the view distance, as in the original.

| Setting | Default | What it does |
| --- | --- | --- |
| Overworld fog | on | Controls the overworld and any other dimension that isn't the Nether or the End |
| Overworld: fog begin / end (%) | 70 / 130 | Where the terrain fog starts and ends |
| Overworld: far fog density (%) | 0 | When above 0, the fog end is replaced by the distance that puts this much fog across the far-terrain range |
| Rain fog | on | Vanilla's rain fog replaced by these values, eased in and out |
| Rain: fog begin / begin indoors / end (%) | 0 / 25 / 110 | The rain values; indoors counts as under a roof |
| Rain: far fog density (%) | 0 | As above, for the rain end |
| Rain: fog apply speed | 1 | How fast the rain fog fades in and out, per tick |
| Nether fog | on | The Nether's own begin and end |
| Nether: fog begin / end (%) | 5 / 80 | Closer than the overworld, as the original has it |
| Nether: far fog density (%) | 0 | As above |
| End fog | on | The End's own begin and end |
| End: fog begin / end (%) | 70 / 130 | |
| End: far fog density (%) | 0 | As above |
| Water fog | on | Fog while the camera is in water |
| Water: fog begin / end (%) | -20 / 90 | The begin is negative, as the original's is: the fog starts behind the camera |
| Water: fog end in swamps (%) | 60 | Used where the game's own water fog is the murky one |

## Differences from the original

- **No `waterVision` multiplier.** The original scales the water fog end by the player's water vision
  (0.25 at least). The mod API doesn't offer that number to a client mod, so conduit power and water
  breathing don't clear the water fog further here; the vanilla fog they produce is replaced.
- **Swamps are recognised from the fog.** The original reads the world's `water_fog_end_distance`
  attribute (swamp: 60, elsewhere 96) and compares it with 90. A client mod can't read that
  attribute, so the port makes the same comparison on the water fog end the game computed for the
  frame: below 90 counts as a swamp.
- **Far terrain density replaces the "voxy" setting.** The original's `*EndVoxy` options exist for
  the Voxy mod's far chunks. Horizon has far terrain of its own, so the same density formula is
  applied to the frame's view distance; the label says "far fog density".
- **Lava and powder snow are left alone**, as the original leaves them; blindness and darkness fog
  stay vanilla too.
- **No mod menu.** The settings live in Horizon's own Options > Mods page, and are saved by the game.

## Notes

- The fog is applied per frame from the values the game computed, so another mod that also changes
  fog later in the frame wins.
- The rain and indoor factors ease over real time (`rainFogApplySpeed` per tick, 20 ticks a second),
  not per frame, so the fade looks the same at any frame rate.
- A fog the game would reject (a NaN, or an end not past its begin) is repaired before it is
  returned, because a rejected request shows vanilla fog with nothing said.

MIT licensed (see `LICENSE`): the upstream copyright notice is kept, and `horizon-mod.toml` declares
`license = "MIT"`.
