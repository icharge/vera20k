//! VERA's Modern main menu (`MenuStyle::Modern`, docs/menu-styles.md): the
//! `0xE2` buttons as large captions over the battle behind the menu
//! (`frontend::menu_demo`), or over the RA2TS movie when no battle runs.
//!
//! Only the paint is VERA's own. The buttons are `0xE2`'s, on the rects
//! [`crate::ui::main_menu_shell::compute_modern_layout`] gives them: the
//! controller, the press sound and every action stay the retail page's.

use anyhow::Result;

use crate::app::BUILD_STAMP;
use crate::app::frontend::main_menu_shell_render::{
    Ra2tsDialogOwner, ensure_movie_for_current_layout, movie_draw,
    render_shell_message_box_over_page, step_ra2ts_movie,
};
use crate::app::frontend::menu_page_render::{FamilyPage, family_art_ready, help_text};
use crate::app::frontend::shell_pass::{
    ShellComposition, TexturedDraw, encode_shell_pass, software_cursor,
};
use crate::app::frontend::state::FrontendState;
use crate::app::match_runtime::state::MatchState;
use crate::app::persistence::PersistenceState;
use crate::app::process_assets::ProcessAssets;
use crate::app::renderer_state::RendererState;
use crate::app::state::PlatformState;
use crate::render::batch::SpriteInstance;
use crate::render::shell_paint::{self, CURSOR_DEPTH, PaintLabel};
use crate::render::shell_text::ShellTextDraw;
use crate::ui::main_menu_shell::{
    MAIN_MENU_PAGE, MainMenuControlId, ModernMenuRects, RA2TS_BASE_MOVIE, hovered_control,
    modern_menu_rects, pressed_control,
};
use crate::ui::shell::geom::{RectPx, ShellAlign};

/// The red of RA2's buttons, the slab behind the caption under the pointer.
const SLAB_RGB: [f32; 3] = [0.78, 0.08, 0.10];
const SLAB_PRESSED_RGB: [f32; 3] = [0.52, 0.04, 0.06];
/// RA2's caption yellow.
const ACCENT_RGB: [f32; 3] = [0.96, 0.83, 0.29];
const WHITE: [f32; 3] = [1.0, 1.0, 1.0];
const MUTED: [f32; 3] = [0.80, 0.80, 0.80];
const EDITION_RGB: [f32; 3] = [0.90, 0.16, 0.18];

/// Paint the Modern main menu; false when its art is missing, so the caller
/// shows the menu error as for the retail page.
pub(crate) fn render_modern_main_menu(
    platform: &mut PlatformState,
    renderer: &RendererState,
    frontend: &mut FrontendState,
    match_state: &mut MatchState,
    process_assets: &ProcessAssets,
    persistence: &PersistenceState,
    encoder: &mut wgpu::CommandEncoder,
    destination: &wgpu::Texture,
) -> Result<bool> {
    let demo = frontend.menu_demo.is_running();
    // Modern shows the battle, never the movie: while one is on its way the
    // menu waits on a dark backdrop. Only a battle that cannot play (none
    // could load, or a real match replaced it) leaves the movie behind it.
    let waiting = !demo && frontend.menu_demo.coming();
    if !demo && !waiting {
        ensure_movie_for_current_layout(
            renderer,
            frontend,
            process_assets,
            &persistence.options_profile,
            Ra2tsDialogOwner::MainMenu0xE2,
        )?;
    }
    if frontend.main_menu_shell_error.is_some()
        || !family_art_ready(
            renderer,
            frontend,
            process_assets,
            &persistence.options_profile,
        )
    {
        if !frontend.menu_demo.is_loading() {
            frontend
                .main_menu_shell_error
                .get_or_insert_with(|| crate::i18n::tr("VERA:MenuArtworkUnavailable"));
        }
        return Ok(false);
    }
    if !step_ra2ts_movie(platform, &renderer.gpu, frontend, !demo && !waiting) {
        return Ok(false);
    }
    // The page's button tree, on the Modern rects: hover and press read it.
    let _ = FamilyPage::MainMenu.tree(&renderer.gpu, frontend);
    // Modern shows no heading, but the dialog's heading reveal still runs
    // to its end, as it would on the retail page.
    let _ = frontend
        .shell_page_title
        .paint(crate::util::time::Instant::now());
    let boxed = frontend.shell_message_box.is_some();
    let (pointed, pressed) = if boxed {
        (None, None)
    } else {
        (
            hovered_control(&frontend.shell_controller),
            pressed_control(&frontend.shell_controller),
        )
    };
    let size = (renderer.gpu.config.width, renderer.gpu.config.height);
    let rects = modern_menu_rects(size.0, size.1);

    let Some(atlas) = frontend.skirmish_shell_chrome.as_ref() else {
        return Ok(false);
    };
    let mut draws = Vec::new();
    if !demo && !waiting {
        draws.extend(movie_draw(&frontend.main_menu_movie, cover(rects.screen)));
    }
    let panels = panel_quads(&rects, atlas.white_pixel, demo, waiting, pointed, pressed);
    draws.push(TexturedDraw {
        texture: &atlas.texture,
        instances: panels,
    });
    let card_control = pointed.unwrap_or(MainMenuControlId::WwOnline0x684);
    let text = text_draws(
        renderer,
        frontend,
        process_assets,
        &rects,
        card_control,
        demo,
    );
    let composition = ShellComposition {
        draws: &draws,
        text: &text,
        cursor: if boxed {
            None
        } else {
            software_cursor(
                platform,
                renderer,
                frontend,
                match_state,
                persistence,
                CURSOR_DEPTH,
            )
        },
        // The battle shows wherever the menu leaves it uncovered; the menu's
        // own shading keeps the opacity it is drawn with.
        demo_alpha: Some(1.0),
        ..Default::default()
    };
    encode_shell_pass(
        renderer,
        encoder,
        destination,
        "Modern Main Menu",
        composition,
    );
    if boxed {
        render_shell_message_box_over_page(
            platform,
            renderer,
            frontend,
            match_state,
            process_assets,
            persistence,
            encoder,
            destination,
        );
    }
    Ok(true)
}

/// The movie's rect covering the whole window at the movie's own shape.
fn cover(screen: RectPx) -> RectPx {
    let shape = RA2TS_BASE_MOVIE;
    let (sw, sh) = (screen.w as f32, screen.h as f32);
    let scale = (sw / shape.w as f32).max(sh / shape.h as f32);
    let (w, h) = (shape.w as f32 * scale, shape.h as f32 * scale);
    RectPx::new(
        ((sw - w) / 2.0).round() as i32,
        ((sh - h) / 2.0).round() as i32,
        w.round() as i32,
        h.round() as i32,
    )
}

/// The shading, the slab behind the caption under the pointer and the card.
fn panel_quads(
    rects: &ModernMenuRects,
    white: Option<crate::render::skirmish_shell_chrome::SkirmishShellChromeEntry>,
    demo: bool,
    waiting: bool,
    pointed: Option<MainMenuControlId>,
    pressed: Option<MainMenuControlId>,
) -> Vec<SpriteInstance> {
    let Some(white) = white else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut fill = |rect: RectPx, rgb: [f32; 3], alpha: f32, depth: f32| {
        if rect.w > 0 && rect.h > 0 {
            out.push(shell_paint::quad(
                [rect.x as f32, rect.y as f32],
                [rect.w as f32, rect.h as f32],
                (white.uv_origin, white.uv_size),
                rgb,
                alpha,
                depth,
            ));
        }
    };
    let u = |value: f32| (value * rects.unit).round() as i32;
    let back = shell_paint::DIALOG_BACKGROUND_DEPTH;
    if waiting {
        fill(rects.screen, [0.02, 0.02, 0.03], 1.0, back + 0.00001);
    } else if !demo {
        // The movie is busy: hold it back behind the captions.
        fill(rects.screen, [0.0; 3], 0.55, back + 0.00001);
    }
    let shade = rects.shade;
    fill(shade, [0.0; 3], 0.62, back);
    // A softer band where the shading meets the battle.
    fill(
        RectPx::new(shade.x + shade.w, shade.y, u(48.0), shade.h),
        [0.0; 3],
        0.30,
        back,
    );
    let slab = shell_paint::STATIC_IMAGE_DEPTH;
    for &(id, rect) in &rects.big {
        // A thin red mark beside every caption; the pointed one gets a slab.
        fill(
            RectPx::new(rect.x, rect.y, u(6.0), rect.h),
            SLAB_RGB,
            0.95,
            slab,
        );
        if Some(id) == pointed {
            let rgb = if Some(id) == pressed {
                SLAB_PRESSED_RGB
            } else {
                SLAB_RGB
            };
            fill(rect, rgb, 0.94, slab + 0.00001);
        }
    }
    for &(id, rect) in &rects.small {
        if Some(id) == pointed {
            let line = RectPx::new(rect.x, rect.y + rect.h - u(3.0), rect.w, u(3.0));
            fill(line, SLAB_RGB, 1.0, slab);
        }
    }
    if let Some(card) = rects.card {
        fill(card, [0.04; 3], 0.82, slab);
        fill(
            RectPx::new(card.x, card.y, card.w, u(3.0)),
            ACCENT_RGB,
            1.0,
            slab - 0.00001,
        );
    }
    out
}

/// The caption a main-menu control shows, from the string table.
fn caption(process_assets: &ProcessAssets, id: MainMenuControlId) -> String {
    if id == MainMenuControlId::SwitchEdition {
        return crate::i18n::tr(if crate::util::ra2_launch::enabled() {
            "VERA:SwitchToYR"
        } else {
            "VERA:SwitchToRA2"
        });
    }
    MAIN_MENU_PAGE
        .buttons()
        .find(|button| button.id == id.resource_id())
        .map(|button| process_assets.csf_text(button.csf_key))
        .unwrap_or_default()
}

/// The status help a main-menu control shows.
fn help(process_assets: &ProcessAssets, id: MainMenuControlId) -> String {
    if id == MainMenuControlId::SwitchEdition {
        return crate::i18n::tr("VERA:SwitchEditionHelp");
    }
    let key = MAIN_MENU_PAGE
        .buttons()
        .find(|button| button.id == id.resource_id())
        .map(|button| button.tooltip_key);
    help_text(process_assets, key)
}

/// Every text the menu shows, each group at its own size.
fn text_draws(
    renderer: &RendererState,
    frontend: &FrontendState,
    process_assets: &ProcessAssets,
    rects: &ModernMenuRects,
    card_control: MainMenuControlId,
    demo: bool,
) -> Vec<ShellTextDraw> {
    let font = &renderer.bit_font;
    let unit = rects.unit;
    let u = |value: f32| (value * unit).round() as i32;
    let left = ShellAlign::V_CENTER;
    let label = |text: String, rect: RectPx, rgb: [f32; 3], align: ShellAlign| PaintLabel {
        text: text.into(),
        rect,
        align,
        rgb,
        path_a_reveal: None,
    };
    let mut out = Vec::new();

    let edition = crate::i18n::tr(if crate::util::ra2_launch::enabled() {
        "VERA:ModernTitleRA2"
    } else {
        "VERA:ModernTitleYR"
    });
    out.extend(shell_paint::paint_labels_scaled(
        font,
        &[label(edition, rects.title, WHITE, left)],
        3.4 * unit,
    ));
    out.extend(shell_paint::paint_labels_scaled(
        font,
        &[label(
            BUILD_STAMP.to_owned(),
            rects.subtitle,
            EDITION_RGB,
            left,
        )],
        1.3 * unit,
    ));

    let big: Vec<_> = rects
        .big
        .iter()
        .map(|&(id, rect)| {
            let inset = RectPx::new(rect.x + u(28.0), rect.y, rect.w - u(28.0), rect.h);
            label(
                caption(process_assets, id).to_uppercase(),
                inset,
                WHITE,
                left,
            )
        })
        .collect();
    out.extend(shell_paint::paint_labels_scaled(font, &big, 2.9 * unit));

    let small: Vec<_> = rects
        .small
        .iter()
        .map(|&(id, rect)| {
            label(
                caption(process_assets, id).to_uppercase(),
                rect,
                MUTED,
                left,
            )
        })
        .collect();
    out.extend(shell_paint::paint_labels_scaled(font, &small, 1.5 * unit));

    if let Some(card) = rects.card {
        let pad = u(18.0);
        let heading = RectPx::new(card.x + pad, card.y + u(14.0), card.w - 2 * pad, u(34.0));
        let body = RectPx::new(
            card.x + pad,
            card.y + u(54.0),
            card.w - 2 * pad,
            card.h - u(64.0),
        );
        out.extend(shell_paint::paint_labels_scaled(
            font,
            &[label(
                caption(process_assets, card_control).to_uppercase(),
                heading,
                ACCENT_RGB,
                left,
            )],
            1.9 * unit,
        ));
        out.extend(shell_paint::paint_labels_scaled(
            font,
            &[label(
                help(process_assets, card_control),
                body,
                MUTED,
                ShellAlign::NONE,
            )],
            1.2 * unit,
        ));
    }

    let mut footer = Vec::new();
    if let Some(active) = frontend.mods.active.as_ref() {
        footer.push(crate::i18n::tr_fill(
            "VERA:MainMenuMod",
            &[("mod", &active.title)],
        ));
    }
    if demo {
        footer.push(crate::i18n::tr("VERA:ModernBattleBehind"));
    }
    if !footer.is_empty() {
        out.extend(shell_paint::paint_labels_scaled(
            font,
            &[label(footer.join("   "), rects.footer, MUTED, left)],
            1.1 * unit,
        ));
    }
    out
}

#[cfg(all(test, tests_app_frontend))]
mod tests {
    use super::cover;
    use crate::ui::shell::geom::RectPx;

    #[test]
    fn the_movie_covers_a_wide_and_a_tall_window() {
        for screen in [RectPx::new(0, 0, 1920, 1080), RectPx::new(0, 0, 900, 1200)] {
            let rect = cover(screen);
            assert!(rect.x <= 0 && rect.y <= 0, "{rect:?}");
            assert!(
                rect.x + rect.w >= screen.w && rect.y + rect.h >= screen.h,
                "{rect:?}"
            );
        }
    }
}
