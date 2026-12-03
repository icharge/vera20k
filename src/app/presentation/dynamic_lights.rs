//! VERA's dynamic lights, an experiment the debug lighting lab
//! (`app::debug_tools`) switches on: vehicles light the ground ahead of them,
//! and the map's lamps and lit buildings glow in their light's colour. Off
//! (the Classic shader) the picture is the original.
//!
//! Not gamemd. The lights are drawn by the tactical combat-light pass
//! ([`crate::render::combat_light`]) as extra records after the persistent
//! light vector: each brightens the composed battlefield through one of the
//! native round light masks. How strongly they show follows the map's own
//! ambient (`[Lighting] Ambient=`, or the lab's): a bright day map shows
//! nothing, a night map shows them fully. Presentation only: nothing here
//! reaches the simulation, a save, the network or a replay.

use crate::app::presentation::frame::PresentationFrame;
use crate::map::entities::EntityCategory;
use crate::map::lighting::{LightingProfileUnits, PointLight};
use crate::render::combat_light::CombatLightDrawRecord;
use crate::sim::projectile::ProjectileCoord;

/// The highest normal light mask (`combat_light`'s 64 round masks).
const MAX_MASK: i32 = 63;
/// `combat_light.wgsl`'s additive light flag; the colour rides in bits 8..31.
const ADDITIVE: u32 = 16;
/// The warm light round lit buildings, 0..=255 a channel.
const BUILDING_COLOUR: [i32; 3] = [255, 170, 90];
/// A headlight's warm white, 0..=255 a channel.
const HEADLIGHT_COLOUR: [i32; 3] = [255, 214, 96];
/// How far ahead of a vehicle's centre its headlights sit, in leptons: about
/// a vehicle's front.
const HEADLIGHT_REACH: f64 = 100.0;

/// The lab's choice of picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum LabShader {
    /// The original picture: no dynamic lights.
    #[default]
    Classic,
    /// Headlights and lamp glow over the original picture.
    Enhanced,
}

/// The lab's dynamic light settings; the debug panel sets them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DynamicLights {
    pub shader: LabShader,
    /// Headlight brightness, 0..=63; 18 is full colour on a dark map.
    pub headlights: i32,
    /// Lamp glow size, percent of the light's own radius, 0..=200.
    pub glow: i32,
    /// How many times each light draws, 1..=3: each draw brightens again.
    pub strength: i32,
    /// Soft sun shadow strength, percent, 0..=100; 0 is none.
    pub shadows: i32,
    /// Where the sun stands, degrees clockwise from north, 0..=359: shadows
    /// fall the other way.
    pub sun: i32,
    /// Shadow length in steps, 1..=4: a low sun casts longer shadows.
    pub shadow_length: i32,
}

impl Default for DynamicLights {
    fn default() -> Self {
        env_lab().1.unwrap_or(Self {
            shader: LabShader::Classic,
            headlights: 18,
            glow: 100,
            strength: 1,
            shadows: 100,
            sun: 200,
            shadow_length: 2,
        })
    }
}

/// `VERA20K_LIGHTING_LAB=<ambient>,<red>,<green>,<blue>[;enhanced,<headlights>,<glow>,<strength>[,<shadows>,<sun>,<shadow length>]]`
/// starts every match with those lab values (percent; the map keeps its own
/// Ground and Level) and dynamic lights, for captures, which have no debug
/// dashboard. Unset or unparsable leaves the lab off.
pub(crate) fn env_lab() -> (Option<[i32; 4]>, Option<DynamicLights>) {
    static ENV: std::sync::OnceLock<(Option<[i32; 4]>, Option<DynamicLights>)> =
        std::sync::OnceLock::new();
    *ENV.get_or_init(|| {
        std::env::var("VERA20K_LIGHTING_LAB")
            .ok()
            .map_or((None, None), |value| parse_env_lab(&value))
    })
}

fn parse_env_lab(value: &str) -> (Option<[i32; 4]>, Option<DynamicLights>) {
    let numbers = |part: &str| -> Option<Vec<i32>> {
        part.split(',').map(|n| n.trim().parse().ok()).collect()
    };
    let mut parts = value.split(';');
    let lab = parts
        .next()
        .and_then(numbers)
        .and_then(|n| <[i32; 4]>::try_from(n).ok());
    let lights = parts.next().and_then(|part| {
        let (shader, rest) = part.split_once(',')?;
        let values = numbers(rest)?;
        let [headlights, glow, strength] = <[i32; 3]>::try_from(values.get(..3)?).ok()?;
        let [shadows, sun, shadow_length] =
            <[i32; 3]>::try_from(values.get(3..6).unwrap_or(&[100, 200, 2])).ok()?;
        Some(
            DynamicLights {
                shader: match shader.trim() {
                    "enhanced" => LabShader::Enhanced,
                    _ => LabShader::Classic,
                },
                headlights,
                glow,
                strength,
                shadows,
                sun,
                shadow_length,
            }
            .clamped(),
        )
    });
    (lab, lights)
}

impl DynamicLights {
    /// The settings with every value inside its range.
    pub(crate) fn clamped(self) -> Self {
        Self {
            shader: self.shader,
            headlights: self.headlights.clamp(0, MAX_MASK),
            glow: self.glow.clamp(0, 200),
            strength: self.strength.clamp(1, 3),
            shadows: self.shadows.clamp(0, 100),
            sun: self.sun.rem_euclid(360),
            shadow_length: self.shadow_length.clamp(1, 4),
        }
    }
}

/// A picture the sun shadow layer marks ([`crate::render::shadow_layer`]):
/// its atlas, the instance as the battlefield draw built it, and how.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DivertedShadow {
    pub target: crate::app::presentation::render::draw_plan_lowering::ObjectTexture,
    pub instance: crate::render::batch::SpriteInstance,
    pub kind: crate::render::shadow_layer::MarkKind,
}

/// The sun shadow layer's darkness (0..1): its black's alpha over the
/// battlefield. The game's own shadow halves the encoded colour, which this
/// alpha blend reaches at 0.782 (`sprite_voxel_shader.wgsl`); a full slider
/// matches it, and night leaves 40% of it.
pub(crate) fn shadow_darkness(settings: DynamicLights, lit: LightingProfileUnits) -> f32 {
    (f64::from(settings.shadows) / 100.0 * (1.0 - 0.6 * darkness(lit)) * 0.782) as f32
}

/// How the sun shadow layer lays a picture down (`shadow_layer.wgsl`'s
/// `lean`): the screen direction shadows fall, then per row of height the
/// slide along it and the drop. A longer shadow is a lower sun.
pub(crate) fn shadow_lean(settings: DynamicLights) -> [f32; 4] {
    // Away from the sun, on screen: a ground step (x, y) draws at screen
    // (x - y, (x + y) / 2).
    let away = f64::from((settings.sun + 180).rem_euclid(360)).to_radians();
    let ground = [away.sin(), -away.cos()];
    let screen = [ground[0] - ground[1], (ground[0] + ground[1]) / 2.0];
    let length = screen[0].hypot(screen[1]).max(1e-6);
    [
        (screen[0] / length) as f32,
        (screen[1] / length) as f32,
        0.35 * settings.shadow_length as f32,
        0.6,
    ]
}

/// Under the Enhanced shader, the game's own shadows of objects on the ground
/// move to the sun shadow layer: a voxel unit's picture casts away from the
/// lab's sun in place of its footprint stencil, and each painted SHP shadow
/// frame (infantry, buildings, trees) keeps its shape and place, softened.
/// Flying objects keep the game's own shadows. The Classic shader, or no
/// shadow, changes nothing.
pub(crate) fn divert_shadows(
    settings: DynamicLights,
    layers: &mut [crate::app::presentation::render::draw_plan_lowering::ObjectLayerPass],
) -> Vec<DivertedShadow> {
    use crate::app::presentation::render::draw_plan_lowering::ObjectTexture;
    use crate::render::draw_state::FX_SHADOW;
    use crate::render::shadow_layer::MarkKind;
    use crate::render::terrain_draw::TerrainPiece;
    let mut diverted = Vec::new();
    if settings.shader != LabShader::Enhanced || settings.shadows <= 0 {
        return diverted;
    }
    // Display layers 0..=2 stand on the ground; Air (3) and Top (4) objects
    // fly, and keep the game's own shadow on the terrain below them.
    for pass in layers.iter_mut().take(3) {
        let crate::app::presentation::render::draw_plan_lowering::ObjectLayerPass {
            instances,
            runs,
            building_base_runs,
            static_tree_runs,
            ..
        } = pass;
        for run in runs
            .iter()
            .chain(building_base_runs.iter())
            .chain(static_tree_runs.iter())
        {
            let range = run.start as usize..(run.start + run.count) as usize;
            let Some(pieces) = instances.get_mut(range) else {
                continue;
            };
            match run.target {
                // A voxel unit's own stencil is only its footprint under the
                // body: its picture casts instead.
                ObjectTexture::UnitAtlasPage(_) | ObjectTexture::UnitPosePage(_) => {
                    for instance in pieces.iter_mut() {
                        if instance.draw_state.fx_flags & FX_SHADOW != 0 {
                            instance.alpha = 0.0;
                        } else if instance.alpha > 0.0 {
                            diverted.push(DivertedShadow {
                                target: run.target,
                                instance: *instance,
                                kind: MarkKind::Voxel,
                            });
                        }
                    }
                }
                // A painted shadow frame (infantry, buildings, trees, anims)
                // keeps its shape and place, softened by the layer; the
                // battlefield draw gets an empty quad.
                ObjectTexture::TerrainShp(TerrainPiece::Shadow)
                | ObjectTexture::SpriteAtlasEdit(_, TerrainPiece::Shadow) => {
                    for instance in pieces.iter_mut() {
                        diverted.push(DivertedShadow {
                            target: run.target,
                            instance: *instance,
                            kind: MarkKind::Painted,
                        });
                        instance.size = [0.0, 0.0];
                    }
                }
                _ => {}
            }
        }
    }
    diverted
}

/// How dark the lit profile makes the map, 0.0 (day) ..= 1.0 (night): full at
/// an ambient of 0.40 and below, none from 0.85 up.
pub(crate) fn darkness(lit: LightingProfileUnits) -> f64 {
    ((85.0 - f64::from(lit.ambient_percent)) / 45.0).clamp(0.0, 1.0)
}

/// The frame's dynamic light records, in draw order: lamp glow, then
/// headlights. Empty for the Classic shader or a bright map.
pub(crate) fn records(
    settings: DynamicLights,
    lit: LightingProfileUnits,
    frame: &PresentationFrame,
    binary_frame: u32,
    point_lights: impl Iterator<Item = (PointLight, i32)>,
    types: Option<(
        &crate::sim::intern::StringInterner,
        &crate::rules::ruleset::RuleSet,
    )>,
) -> Vec<CombatLightDrawRecord> {
    let mut records = Vec::new();
    let dark = darkness(lit);
    if settings.shader != LabShader::Enhanced {
        return records;
    }
    let repeat = settings.strength.clamp(1, 3) as usize;
    for (light, z) in point_lights {
        if !light.active || light.intensity <= 0 {
            continue;
        }
        // A light's radius in leptons to world pixels across: a cell is 256
        // leptons and 60 pixels wide, and a mask of layer L is 2L+1 pixels
        // in radius.
        let radius_px = f64::from(light.radius_leptons) * 60.0 / 256.0 / 2.0;
        let layer = (radius_px * f64::from(settings.glow) / 100.0 * dark / 2.0).round() as i32;
        if layer < 3 {
            continue;
        }
        let record = CombatLightDrawRecord {
            coord: ProjectileCoord::new(light.center_x, light.center_y, z),
            surface_index: layer.min(MAX_MASK),
            flags: additive(light_colour(light.tint), 0.55 * dark),
        };
        records.extend(std::iter::repeat_n(record, repeat));
    }
    // Warm light spilling round lit buildings, as wide as their foundation.
    // VERA's look, not a gamemd light: every structure bigger than a wall.
    let spill = f64::from(settings.glow) / 100.0 * dark;
    if let Some((interner, rules)) = types.filter(|_| spill >= 0.05) {
        for (object, _) in crate::app::presentation::instances::drawn_display_entities(frame) {
            if object.category() != EntityCategory::Structure {
                continue;
            }
            let Some((width, height)) = interner
                .object_type(object.type_ref(), rules)
                .map(|kind| kind.foundation.dimensions())
            else {
                continue;
            };
            if u32::from(width) * u32::from(height) <= 1 {
                continue;
            }
            let coord = crate::sim::movement::ground_pose::position_world_coord(&object.position);
            let record = CombatLightDrawRecord {
                coord: ProjectileCoord::new(
                    coord.x + (i32::from(width) - 1) * 128,
                    coord.y + (i32::from(height) - 1) * 128,
                    coord.z,
                ),
                surface_index: (i32::from(width.max(height)) * 11).min(MAX_MASK),
                flags: additive(BUILDING_COLOUR, 0.38 * spill.min(1.5)),
            };
            records.extend(std::iter::repeat_n(record, repeat));
        }
    }
    // The beam's brightness: the slider's 18 is full colour on a dark map.
    let beam = f64::from(settings.headlights) / 18.0 * dark;
    if beam >= 0.1 {
        for (object, _) in crate::app::presentation::instances::drawn_display_entities(frame) {
            // A sleeping vehicle (mission Sleep) keeps its lights off; any
            // other order, moving or guarding, turns them on.
            let asleep = object.mission.effective().known()
                == Some(crate::rules::mission_data::MissionType::Sleep);
            if object.category() != EntityCategory::Unit
                || object.in_tube
                || object.on_carryall
                || asleep
            {
                continue;
            }
            let coord = crate::sim::movement::ground_pose::position_world_coord(&object.position);
            let facing = object.body_facing.current(binary_frame);
            let [dx, dy] = ahead(facing);
            let record = CombatLightDrawRecord {
                coord: ProjectileCoord::new(
                    coord.x + (dx * HEADLIGHT_REACH) as i32,
                    coord.y + (dy * HEADLIGHT_REACH) as i32,
                    coord.z,
                ),
                surface_index: crate::render::headlight_beam::layer_for(facing),
                flags: additive(HEADLIGHT_COLOUR, beam.min(1.5)),
            };
            records.extend(std::iter::repeat_n(record, repeat));
        }
    }
    records
}

/// The world direction a 16-bit DirStruct faces, as (x, y) leptons per
/// lepton: 0 is north (-y), a quarter turn east (+x).
fn ahead(dir: u16) -> [f64; 2] {
    let radians = f64::from(dir) / 65536.0 * std::f64::consts::TAU;
    [radians.sin(), -radians.cos()]
}

/// A light's `tint` (1000 a full channel) as a colour whose strongest
/// channel is 255.
fn light_colour(tint: [i32; 3]) -> [i32; 3] {
    let top = tint.iter().copied().max().unwrap_or(0).max(1);
    tint.map(|channel| channel.max(0) * 255 / top)
}

/// The additive record flags for `colour` at `scale` (0.0..=1.0).
fn additive(colour: [i32; 3], scale: f64) -> u32 {
    let [r, g, b] = colour.map(|channel| (f64::from(channel) * scale).clamp(0.0, 255.0) as u32);
    ADDITIVE | r << 8 | g << 16 | b << 24
}

#[cfg(all(test, tests_app_presentation))]
mod tests {
    use super::*;

    #[test]
    fn darkness_follows_the_map_ambient() {
        let lit = |ambient_percent| LightingProfileUnits {
            ambient_percent,
            red_percent: 100,
            green_percent: 100,
            blue_percent: 100,
            ground_units: 0,
            level_units: 0,
        };
        assert_eq!(darkness(lit(100)), 0.0);
        assert_eq!(darkness(lit(40)), 1.0);
    }

    #[test]
    fn headlights_point_where_the_vehicle_faces() {
        let [x, y] = ahead(0);
        assert!(x.abs() < 1e-9 && y < -0.99);
        let [x, _] = ahead(0x4000);
        assert!(x > 0.99);
    }

    #[test]
    fn a_lamp_adds_its_own_colour() {
        assert_eq!(light_colour([1000, 500, 0]), [255, 127, 0]);
        assert_eq!(
            additive([255, 127, 0], 1.0),
            ADDITIVE | 255 << 8 | 127 << 16
        );
    }
}
