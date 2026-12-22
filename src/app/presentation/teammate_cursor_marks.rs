//! VERA teammate cursors on the battlefield (`docs/en/teammate-cursors.md`):
//! the game's own arrow and the player's name, both in the House colour, at
//! the point each player on the local side last sent
//! (`app::match_runtime::teammate_cursors`).

use crate::app::match_runtime::network_match;
use crate::app::match_runtime::teammate_cursors::teammate_house;
use crate::app::persistence::options_profile::RetailOptionsProfile;
use crate::app::presentation::world::PresentationMatch;
use crate::app::types::CursorId;
use crate::render::batch::SpriteInstance;
use crate::render::bit_font::BitFont;
use crate::render::cursor_atlas::{SoftwareCursor, SoftwareCursorFrame};

/// The gap between the arrow's lower edge and the name.
const NAME_GAP_PX: f32 = 1.0;

/// The still arrow every teammate cursor draws, and its hotspot.
pub(crate) fn arrow(cursor: &SoftwareCursor) -> Option<(&SoftwareCursorFrame, [f32; 2])> {
    let sequence = cursor.get(CursorId::Default)?;
    Some((sequence.frames.first()?, sequence.hotspot))
}

/// `rgb` at full brightness, its hue kept, so a dark House stays readable
/// over the terrain; black turns white.
fn bright(rgb: [f32; 3]) -> [f32; 3] {
    let peak = rgb.into_iter().fold(0.0, f32::max);
    if peak <= 0.0 {
        return [1.0; 3];
    }
    rgb.map(|channel| channel / peak)
}

/// The arrows and the names over their black shadows, in world pixels.
pub(crate) fn instances(
    font: &BitFont,
    match_state: PresentationMatch<'_>,
    rules: Option<&crate::rules::ruleset::RuleSet>,
    settings: &RetailOptionsProfile,
    now_ms: u64,
) -> (Vec<SpriteInstance>, Vec<SpriteInstance>) {
    let (mut arrows, mut names) = (Vec::new(), Vec::new());
    let presentation = match_state.match_presentation;
    if !settings.teammate_cursors()
        || presentation
            .effects()
            .chrono_screen()
            .overrides_tactical_draw()
    {
        return (arrows, names);
    }
    let Some((frame, hotspot)) = presentation.atlases().software_cursor().and_then(arrow) else {
        return (arrows, names);
    };
    for (source, [x, y]) in presentation.teammate_cursors().positions(now_ms) {
        // Asked again here: an alliance may have ended since the message.
        let Some(house) = teammate_house(match_state.session, match_state.sim_runtime, source)
        else {
            continue;
        };
        let tint = bright(crate::app::input::messages::player_line_rgb(
            match_state.sim_runtime,
            presentation.house_color_map(),
            rules,
            house,
        ));
        let corner = [(x - hotspot[0]).round(), (y - hotspot[1]).round()];
        arrows.push(SpriteInstance {
            position: corner,
            size: [frame.width, frame.height],
            uv_origin: [0.0, 0.0],
            uv_size: [1.0, 1.0],
            tint,
            alpha: 1.0,
            ..Default::default()
        });
        let name = network_match::participant_name(match_state.session, source);
        for (offset, tint) in [(1.0, [0.0; 3]), (0.0, tint)] {
            names.extend(font.build_text(
                &name,
                corner[0] + frame.width + offset,
                corner[1] + frame.height + NAME_GAP_PX + offset,
                1.0,
                0.0,
                tint,
                [0.0, 0.0],
            ));
        }
    }
    (arrows, names)
}

#[cfg(all(test, tests_app_presentation))]
mod tests {
    use super::bright;

    #[test]
    fn a_dark_house_colour_is_brightened_with_its_hue_kept() {
        assert_eq!(bright([0.5, 0.25, 0.0]), [1.0, 0.5, 0.0]);
        assert_eq!(bright([1.0, 0.5, 0.0]), [1.0, 0.5, 0.0]);
        assert_eq!(bright([0.0; 3]), [1.0; 3]);
    }
}
