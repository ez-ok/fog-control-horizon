# Simple Fog Control 2.0.3

A port of [SimpleFogControl](https://github.com/Draradech/SimpleFogControl) by Manuel Kasten (MIT),
rewritten in Rust for Horizon on Minecraft 26.4.1. The original patches three vanilla fog classes; this
port does the same work in Horizon's `render_fog` hook, so it changes no game code and needs no mixin.

Built for Horizon Nightly 2026-12-28 (`a397caeaceaf33013856fcc42e439022effa5edb`).

## Settings (Options > Mods > Simple Fog Control)

Every begin and end is a percentage of the view distance, as in the original.

| Setting | Default | What it does |
| --- | --- | --- |
| Percentages are of (chunks) | 0 | The view distance the percentages are of. 0 follows the render distance; a number keeps the fog where it is when the render distance changes |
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

- **Water vision is worked out from the fog.** The mod API doesn't offer `waterVision`, but the game's
  own water fog end is the biome's distance times it (0.25 at least), so the port divides the biome's
  distance out and scales its own fog end by the rest, as the original does.
- **Swamps are recognised by their biome.** A client mod can't read the world's `water_fog_end_distance`
  attribute, so a camera in a biome whose name ends in `swamp` gets the swamp value.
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
