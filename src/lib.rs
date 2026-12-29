//! Simple Fog Control for Horizon — a port of Draradech's SimpleFogControl
//! (MIT): per-dimension fog begin and end as a percentage of view distance,
//! rain fog with an indoor begin and easing, water fog with a swamp end, and
//! the far-terrain ("voxy") density override.
//!
//! The original patches `AtmosphericFogEnvironment`, `WaterFogEnvironment` and
//! `FogRenderer`; all three end up in the same finished `FogData`, so this port
//! does it in one `render_fog` hook and edits no game code.
use mod_api::client::fog::{FogData, FogType};
use std::cell::RefCell;
use std::time::Instant;

pub const ID: &str = "fog_control";
pub const VERSION: &str = "2.0.3";
pub const DESCRIPTION: &str = "Control water, nether, end and terrain fog.";

/// The level names the game reports for the dimensions the original treats apart.
const NETHER: &str = "minecraft:the_nether";
const END: &str = "minecraft:the_end";
/// `Level.isRaining` is a rain level above this.
const RAINING: f32 = 0.2;
/// The vanilla water fog end below which the game is showing a murky biome
/// (the swamp's 60 against the usual 96); the original reads the same number
/// from `WATER_FOG_END_DISTANCE` and compares it with 90.
const SWAMP_END: f32 = 90.0;
/// `minecraft:visual/water_fog_end_distance`: the default, and the two swamps' multiplier.
const WATER_END: f32 = 96.0;
const SWAMP_FACTOR: f32 = 0.85;

/// The original's settings, with its defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// The view distance, in chunks, the percentages are of; 0 uses the real one.
    pub reference: f32,
    pub overworld: bool,
    pub overworld_start: f32,
    pub overworld_end: f32,
    pub overworld_far: f32,
    pub rain: bool,
    pub rain_start: f32,
    pub rain_indoor: f32,
    pub rain_end: f32,
    pub rain_far: f32,
    pub rain_speed: f32,
    pub nether: bool,
    pub nether_start: f32,
    pub nether_end: f32,
    pub nether_far: f32,
    pub end: bool,
    pub end_start: f32,
    pub end_end: f32,
    pub end_far: f32,
    pub water: bool,
    pub water_start: f32,
    pub water_end: f32,
    pub water_swamp: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            reference: 0.0,
            overworld: true,
            overworld_start: 70.0,
            overworld_end: 130.0,
            overworld_far: 0.0,
            rain: true,
            rain_start: 0.0,
            rain_indoor: 25.0,
            rain_end: 110.0,
            rain_far: 0.0,
            rain_speed: 1.0,
            nether: true,
            nether_start: 5.0,
            nether_end: 80.0,
            nether_far: 0.0,
            end: true,
            end_start: 70.0,
            end_end: 130.0,
            end_far: 0.0,
            water: true,
            water_start: -20.0,
            water_end: 90.0,
            water_swamp: 60.0,
        }
    }
}

impl Settings {
    fn read(host: &dyn mod_api::ClientHost) -> Self {
        let on = |key: &str, default: bool| host.setting_bool(key).unwrap_or(default);
        let at = |key: &str, default: f32| host.setting_f64(key).map_or(default, |v| v as f32);
        let d = Settings::default();
        Self {
            reference: at("reference", d.reference),
            overworld: on("overworld", d.overworld),
            overworld_start: at("overworld_start", d.overworld_start),
            overworld_end: at("overworld_end", d.overworld_end),
            overworld_far: at("overworld_far", d.overworld_far),
            rain: on("rain", d.rain),
            rain_start: at("rain_start", d.rain_start),
            rain_indoor: at("rain_indoor", d.rain_indoor),
            rain_end: at("rain_end", d.rain_end),
            rain_far: at("rain_far", d.rain_far),
            rain_speed: at("rain_speed", d.rain_speed),
            nether: on("nether", d.nether),
            nether_start: at("nether_start", d.nether_start),
            nether_end: at("nether_end", d.nether_end),
            nether_far: at("nether_far", d.nether_far),
            end: on("end", d.end),
            end_start: at("end_start", d.end_start),
            end_end: at("end_end", d.end_end),
            end_far: at("end_far", d.end_far),
            water: on("water", d.water),
            water_start: at("water_start", d.water_start),
            water_end: at("water_end", d.water_end),
            water_swamp: at("water_swamp", d.water_swamp),
        }
    }
}

/// Which rules a frame gets: the original treats these three apart from any
/// other dimension.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dimension {
    Overworld,
    Nether,
    End,
}

impl Dimension {
    pub fn of(name: &str) -> Self {
        match name {
            NETHER => Self::Nether,
            END => Self::End,
            _ => Self::Overworld,
        }
    }
    fn enabled(self, s: &Settings) -> bool {
        match self {
            Self::Overworld => s.overworld,
            Self::Nether => s.nether,
            Self::End => s.end,
        }
    }
}

/// What the frame says, apart from the settings.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    /// View distance in blocks (`FogRenderer`'s `viewDistance`).
    pub view_distance: f32,
    pub dimension: Dimension,
    pub water: bool,
    /// The camera's biome has the murky swamp water.
    pub swamp: bool,
    pub raining: bool,
    pub indoor: bool,
    /// Real time since the last frame, in ticks.
    pub dt_ticks: f32,
}

/// Rain and indoor factors, eased as the original eases them.
#[derive(Default)]
pub struct Ease {
    pub rain: f32,
    pub indoor: f32,
}

pub fn apply(fog: &mut FogData, frame: &Frame, s: &Settings, ease: &mut Ease) {
    // The original's `FogRenderer` redirect: no render-distance fog wherever
    // the frame's dimension is being controlled. Both ends move, because the
    // game rejects the whole request when an end does not exceed its start.
    if frame.dimension.enabled(s) || (frame.water && s.water) {
        (fog.render_distance_start, fog.render_distance_end) = (1e5, 2e5);
    }
    if frame.water {
        if s.water {
            water(fog, frame, s);
        }
    } else if frame.dimension.enabled(s) {
        match frame.dimension {
            Dimension::Nether => fixed(
                fog,
                frame.view_distance,
                s.nether_start,
                s.nether_end,
                s.nether_far,
            ),
            Dimension::End => fixed(fog, frame.view_distance, s.end_start, s.end_end, s.end_far),
            Dimension::Overworld => overworld(fog, frame, s, ease),
        }
    }
    keep_valid(fog);
}

/// Nether and End: a fixed begin and end, without rain or sky blending.
fn fixed(fog: &mut FogData, view: f32, start_pct: f32, end_pct: f32, far: f32) {
    fog.environmental_start = view * start_pct * 0.01;
    let end = if far > 0.5 {
        far_end(fog.environmental_start, far, view)
    } else {
        view * end_pct * 0.01
    };
    fog.environmental_end = end;
    fog.sky_end = end;
    fog.cloud_end = end;
}

fn overworld(fog: &mut FogData, frame: &Frame, s: &Settings, ease: &mut Ease) {
    let view = frame.view_distance;
    if s.rain {
        let step = s.rain_speed * frame.dt_ticks * 0.01;
        ease.rain = approach(ease.rain, if frame.raining { 1.0 } else { 0.0 }, step);
        ease.indoor = approach(ease.indoor, if frame.indoor { 1.0 } else { 0.0 }, step);
        let rain_start = lerp(ease.indoor, s.rain_start, s.rain_indoor);
        let start = lerp(ease.rain, s.overworld_start, rain_start);
        // The frame's own cloud end is the clear-weather one the game computed.
        let clear = fog.cloud_end;
        let wet = if s.overworld_end.abs() > f32::EPSILON {
            clear * s.rain_end / s.overworld_end
        } else {
            clear
        };
        fog.environmental_start = view * start * 0.01;
        fog.cloud_end = lerp(ease.rain, clear, wet);
        let end = if s.overworld_far > 0.5 {
            far_end(fog.environmental_start, s.overworld_far, view)
        } else {
            view * s.overworld_end * 0.01
        };
        let rain_end = if s.rain_far > 0.5 {
            far_end(fog.environmental_start, s.rain_far, view)
        } else {
            view * s.rain_end * 0.01
        };
        fog.environmental_end = lerp(ease.rain, end, rain_end);
    } else {
        fog.environmental_start = view * s.overworld_start * 0.01;
        fog.environmental_end = if s.overworld_far > 0.5 {
            far_end(fog.environmental_start, s.overworld_far, view)
        } else {
            view * s.overworld_end * 0.01
        };
    }
    fog.sky_end = fog.environmental_end.min(view);
}

/// The distance the percentages are of, in blocks.
fn view_distance(s: &Settings, render_distance: i32) -> f32 {
    let chunks = if s.reference >= 1.0 { s.reference } else { render_distance as f32 };
    chunks * 16.0
}

fn water(fog: &mut FogData, frame: &Frame, s: &Settings) {
    let view = frame.view_distance;
    // The game's own end is the biome's distance times `max(0.25, waterVision)`, so dividing the
    // distance out leaves the multiplier the original applies.
    let base = WATER_END * if frame.swamp { SWAMP_FACTOR } else { 1.0 };
    let vision = (fog.environmental_end / base).clamp(0.25, 1.0);
    fog.environmental_start = view * s.water_start * 0.01;
    let murky = base < SWAMP_END;
    let end = view * if murky { s.water_swamp } else { s.water_end } * 0.01 * vision;
    fog.environmental_end = end;
    fog.sky_end = end;
    fog.cloud_end = end;
}

/// The original's `voxyEnd`: the end that puts `density` percent of fog across
/// the far-terrain range, which reaches `sqrt(3)` times the view distance and
/// at least 20 chunks.
pub fn far_end(start: f32, density: f32, view: f32) -> f32 {
    let far = 3f32.sqrt() * view.max(20.0 * 16.0);
    start + (far - start) / (density.max(0.5) * 0.01)
}

/// The game drops the whole fog when a distance is not finite or a range does
/// not open, which would silently show vanilla fog; keep every value a
/// hand-edited config can produce from doing that.
fn keep_valid(fog: &mut FogData) {
    let open = |start: &mut f32, end: &mut f32| {
        if !start.is_finite() {
            *start = 0.0;
        }
        if !end.is_finite() || *end <= *start {
            *end = *start + 1.0;
        }
    };
    open(&mut fog.environmental_start, &mut fog.environmental_end);
    open(&mut fog.render_distance_start, &mut fog.render_distance_end);
    fog.sky_end = fog.sky_end.max(0.0);
    fog.cloud_end = fog.cloud_end.max(0.0);
}

fn approach(current: f32, target: f32, step: f32) -> f32 {
    if !current.is_finite() {
        return target;
    }
    if current < target {
        (current + step).min(target)
    } else {
        (current - step).max(target)
    }
}

fn lerp(t: f32, a: f32, b: f32) -> f32 {
    a + (b - a) * t
}

thread_local! {
    static SETTINGS: RefCell<Option<Settings>> = const { RefCell::new(None) };
    static EASE: RefCell<Ease> = RefCell::new(Ease { rain: 0.0, indoor: 0.0 });
    /// The last frame's time, for the real delta ticks the easing needs.
    static LAST: RefCell<Option<Instant>> = const { RefCell::new(None) };
}

#[derive(Default)]
struct FogControl;

#[mod_api::horizon_mod]
impl mod_api::Hooks for FogControl {
    fn register(&self, registrar: &mut dyn mod_api::Registrar, _: &mod_api::RegistrationContext) {
        let d = Settings::default();
        let toggle = |key: &str, label: &str, on: bool| mod_api::SettingSpec::toggle(key, label, on);
        let percent = |key: &str, label: &str, default: f32| {
            mod_api::SettingSpec::range(key, label, -100.0, 2000.0, 1.0, f64::from(default))
        };
        let density = |key: &str, label: &str, default: f32| {
            mod_api::SettingSpec::range(key, label, 0.0, 100.0, 1.0, f64::from(default))
        };
        for spec in [
            mod_api::SettingSpec::range(
                "reference",
                "Percentages are of (chunks, 0 = render distance)",
                0.0,
                128.0,
                1.0,
                f64::from(d.reference),
            ),
            toggle("overworld", "Overworld fog", d.overworld),
            percent("overworld_start", "Overworld: fog begin (%)", d.overworld_start),
            percent("overworld_end", "Overworld: fog end (%)", d.overworld_end),
            density(
                "overworld_far",
                "Overworld: far fog density (%, 0 uses the end)",
                d.overworld_far,
            ),
            toggle("rain", "Rain fog", d.rain),
            percent("rain_start", "Rain: fog begin (%)", d.rain_start),
            percent("rain_indoor", "Rain: fog begin indoors (%)", d.rain_indoor),
            percent("rain_end", "Rain: fog end (%)", d.rain_end),
            density("rain_far", "Rain: far fog density (%)", d.rain_far),
            mod_api::SettingSpec::range(
                "rain_speed",
                "Rain: fog apply speed",
                0.0,
                20.0,
                1.0,
                f64::from(d.rain_speed),
            ),
            toggle("nether", "Nether fog", d.nether),
            percent("nether_start", "Nether: fog begin (%)", d.nether_start),
            percent("nether_end", "Nether: fog end (%)", d.nether_end),
            density("nether_far", "Nether: far fog density (%)", d.nether_far),
            toggle("end", "End fog", d.end),
            percent("end_start", "End: fog begin (%)", d.end_start),
            percent("end_end", "End: fog end (%)", d.end_end),
            density("end_far", "End: far fog density (%)", d.end_far),
            toggle("water", "Water fog", d.water),
            percent("water_start", "Water: fog begin (%)", d.water_start),
            percent("water_end", "Water: fog end (%)", d.water_end),
            percent("water_swamp", "Water: fog end in swamps (%)", d.water_swamp),
        ] {
            let _ = registrar.register_setting(spec);
        }
    }

    fn setting_changed(
        &self,
        host: &mut dyn mod_api::ClientHost,
        _: &mut mod_api::SettingChangedEvent,
    ) {
        SETTINGS.with_borrow_mut(|s| *s = Some(Settings::read(host)));
    }

    fn render_fog(&self, host: &dyn mod_api::ClientHost, event: &mut mod_api::RenderFogEvent<'_>) {
        let settings = SETTINGS.with_borrow_mut(|s| *s.get_or_insert_with(|| Settings::read(host)));
        let view_distance = view_distance(&settings, host.graphics_options().render_distance as i32);
        let dimension = Dimension::of(host.dimension());
        let level = host.level(host.dimension());
        let raining = level
            .and_then(|level| level.weather(host as &dyn mod_api::Host))
            .is_some_and(|(rain, _)| rain > RAINING);
        let camera = event.camera;
        let water = event.fog_type == FogType::Water;
        let swamp = water
            && level
                .and_then(|level| {
                    level.client_biome(host, camera.map(|v| v.floor() as i32))
                })
                .is_some_and(|biome| biome.ends_with("swamp"));
        let indoor = host
            .client_surface_heights(
                &[(camera[0].floor() as i32, camera[2].floor() as i32)],
                mod_api::Heightmap::WorldSurface,
            )
            .ok()
            .and_then(|heights| heights.first().copied().flatten())
            .is_some_and(|surface| camera[1] < f64::from(surface));
        let now = Instant::now();
        let dt_ticks = LAST.with_borrow_mut(|last| match last.replace(now) {
            Some(then) => then.elapsed().as_secs_f32().min(0.25) * 20.0,
            None => 0.0,
        });
        let frame = Frame {
            view_distance,
            dimension,
            water,
            swamp,
            raining,
            indoor,
            dt_ticks,
        };
        EASE.with_borrow_mut(|ease| apply(event.fog, &frame, &settings, ease));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vanilla() -> FogData {
        FogData {
            color: [0.5, 0.6, 0.7, 1.0],
            environmental_start: 0.0,
            environmental_end: 1024.0,
            render_distance_start: 220.0,
            render_distance_end: 240.0,
            sky_end: 240.0,
            cloud_end: 320.0,
        }
    }

    fn frame(dimension: Dimension) -> Frame {
        Frame {
            view_distance: 240.0,
            dimension,
            water: false,
            swamp: false,
            raining: false,
            indoor: false,
            dt_ticks: 0.0,
        }
    }

    #[test]
    fn a_reference_distance_keeps_the_fog_in_place() {
        // The frame's distance is the reference's, whatever the render distance is.
        let s = Settings {
            reference: 10.0,
            overworld_start: 30.0,
            overworld_end: 550.0,
            ..Settings::default()
        };
        assert_eq!(view_distance(&s, 48), 160.0);
        assert_eq!(view_distance(&Settings::default(), 48), 768.0);
        let at = Frame { view_distance: view_distance(&s, 48), ..frame(Dimension::Overworld) };
        let mut fog = vanilla();
        apply(&mut fog, &at, &s, &mut Ease::default());
        assert_eq!((fog.environmental_start, fog.environmental_end), (48.0, 880.0));
    }

    #[test]
    fn water_opens_up_with_the_players_water_vision() {
        let s = Settings::default();
        for (vision, end) in [(0.0, 54.0), (0.6, 129.6), (1.0, 216.0)] {
            let mut fog = FogData {
                environmental_end: 96.0 * f32::max(vision, 0.25),
                ..vanilla()
            };
            let wet = Frame { water: true, ..frame(Dimension::Overworld) };
            apply(&mut fog, &wet, &s, &mut Ease::default());
            assert!((fog.environmental_end - end).abs() < 0.01);
        }
    }

    #[test]
    fn dimensions_are_the_three_the_original_splits() {
        assert_eq!(Dimension::of(NETHER), Dimension::Nether);
        assert_eq!(Dimension::of(END), Dimension::End);
        assert_eq!(Dimension::of("minecraft:overworld"), Dimension::Overworld);
        assert_eq!(Dimension::of("mymod:custom"), Dimension::Overworld);
    }

    #[test]
    fn nether_and_end_take_their_own_ends() {
        let s = Settings::default();
        let mut fog = vanilla();
        let mut ease = Ease::default();
        apply(&mut fog, &frame(Dimension::Nether), &s, &mut ease);
        assert_eq!(fog.environmental_start, 240.0 * 0.05);
        assert_eq!(fog.environmental_end, 240.0 * 0.8);
        assert_eq!((fog.sky_end, fog.cloud_end), (192.0, 192.0));
        let mut fog = vanilla();
        apply(&mut fog, &frame(Dimension::End), &s, &mut ease);
        assert_eq!(fog.environmental_end, 240.0 * 1.3);
    }

    #[test]
    fn a_clear_overworld_uses_the_plain_ends() {
        let mut fog = vanilla();
        apply(
            &mut fog,
            &frame(Dimension::Overworld),
            &Settings::default(),
            &mut Ease::default(),
        );
        assert_eq!(fog.environmental_start, 168.0);
        assert_eq!(fog.environmental_end, 312.0);
        assert_eq!(fog.sky_end, 240.0, "the sky end stays within the view distance");
        assert_eq!(fog.cloud_end, 320.0, "the clear cloud end is kept");
    }

    #[test]
    fn rain_eases_in_and_pulls_the_fog_and_clouds_closer() {
        let s = Settings::default();
        let mut fog = vanilla();
        let mut ease = Ease::default();
        let wet = Frame {
            raining: true,
            dt_ticks: 100.0,
            ..frame(Dimension::Overworld)
        };
        apply(&mut fog, &wet, &s, &mut ease);
        assert_eq!(ease.rain, 1.0, "eased all the way in one long frame");
        assert_eq!(fog.environmental_start, 0.0);
        assert_eq!(fog.environmental_end, 240.0 * 1.1);
        assert!(fog.cloud_end < 320.0);
        // Clearing again comes back to the clear-weather values. The game builds
        // the frame's fog afresh each time, so does the test.
        let mut fog = vanilla();
        apply(
            &mut fog,
            &Frame {
                dt_ticks: 100.0,
                ..frame(Dimension::Overworld)
            },
            &s,
            &mut ease,
        );
        assert_eq!(fog.environmental_end, 312.0);
        assert_eq!(fog.cloud_end, 320.0);
    }

    #[test]
    fn indoors_lifts_the_rain_begin() {
        let s = Settings {
            rain_speed: 20.0,
            ..Settings::default()
        };
        let mut ease = Ease {
            rain: 1.0,
            indoor: 1.0,
        };
        let mut fog = vanilla();
        apply(
            &mut fog,
            &Frame {
                raining: true,
                indoor: true,
                ..frame(Dimension::Overworld)
            },
            &s,
            &mut ease,
        );
        // Rain begins at the indoor 25% rather than the outside 0%.
        assert_eq!(fog.environmental_start, 240.0 * 0.25);
    }

    #[test]
    fn water_uses_the_swamp_end_for_a_murky_biome() {
        let s = Settings::default();
        let mut ease = Ease::default();
        let mut clear = vanilla();
        apply(
            &mut clear,
            &Frame {
                water: true,
                ..frame(Dimension::Overworld)
            },
            &s,
            &mut ease,
        );
        assert_eq!(clear.environmental_start, -48.0);
        assert_eq!(clear.environmental_end, 216.0);
        let mut murky = FogData {
            environmental_end: 96.0 * 0.85,
            ..vanilla()
        };
        apply(
            &mut murky,
            &Frame {
                water: true,
                swamp: true,
                ..frame(Dimension::Overworld)
            },
            &s,
            &mut ease,
        );
        assert_eq!(murky.environmental_end, 144.0);
    }

    #[test]
    fn far_density_replaces_the_end() {
        assert_eq!(far_end(0.0, 100.0, 240.0), 3f32.sqrt() * 320.0);
        let mut fog = vanilla();
        let s = Settings {
            overworld_far: 10.0,
            ..Settings::default()
        };
        apply(
            &mut fog,
            &frame(Dimension::Overworld),
            &s,
            &mut Ease::default(),
        );
        assert!(fog.environmental_end > 312.0);
    }

    #[test]
    fn every_hand_edited_setting_still_leaves_a_valid_fog() {
        for settings in [
            Settings {
                overworld_start: 300.0,
                overworld_end: -100.0,
                ..Settings::default()
            },
            Settings {
                nether_start: 300.0,
                nether_end: 300.0,
                ..Settings::default()
            },
            Settings {
                water_start: 300.0,
                water_end: -100.0,
                ..Settings::default()
            },
            Settings {
                rain_end: 0.0,
                rain_speed: 0.0,
                ..Settings::default()
            },
        ] {
            for water in [false, true] {
                for dimension in [Dimension::Overworld, Dimension::Nether, Dimension::End] {
                    let mut fog = vanilla();
                    apply(
                        &mut fog,
                        &Frame {
                            water,
                            raining: true,
                            indoor: true,
                            dt_ticks: 1.0,
                            ..frame(dimension)
                        },
                        &settings,
                        &mut Ease::default(),
                    );
                    assert!(fog.environmental_end > fog.environmental_start);
                    assert!(fog.render_distance_end > fog.render_distance_start);
                    assert!(fog.sky_end >= 0.0 && fog.cloud_end >= 0.0);
                }
            }
        }
    }
}
