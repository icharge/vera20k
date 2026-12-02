//! Initial main-menu shell dialog 0xE2 layout and input state.

mod layout;
mod modern;
mod modern_panel;
mod state;
mod style;
mod style_spec;
mod typed_codes;

pub use layout::{
    MAIN_MENU_PAGE, MainMenuButtonRect, MainMenuMovieBase, MainMenuShellLayout, RA2TS_BASE_MOVIE,
    RIGHT_PANEL_TILE_H, RIGHT_PANEL_WIDTH, RectPx, SHELL_BASE_H, SHELL_BASE_W, compute_layout,
    compute_wide_layout, compute_widescreen_layout, movie_base_for_responsive_width,
    movie_base_for_screen_width,
};
pub(crate) use layout::{nodes, retail_column_fits};
pub(crate) use modern::{
    OPENING_CENTRE, TV_EDGE, TV_EDGE_V, TvPicture, compute_modern_layout, opening_bands, tv_scale,
    tv_x, tv_y,
};
pub(crate) use modern_panel::{
    MAIN_MENU_BUTTONS, ModernPanelLayout, buttons_fit, compute_modern_main_menu_layout,
    compute_modern_page_layout, modern_panel_layout,
};
pub(crate) use state::HAS_EDITION_SWITCH;
pub(crate) use style_spec::{FrameArt, PanelEnter, PanelHold, Placement, RadarSpec, StyleSpec};
pub use state::{
    MAIN_MENU_DIALOG, MainMenuControlId, MainMenuShellAction, MainMenuShellState,
    action_for_control, hovered_control, pressed_control, return_code_for_action,
};
pub(crate) use style::{
    MenuBackground, MenuHideAfter, MenuStyle, MenuStyleChoice, MenuStylePack, pack_name_ok,
};
pub use typed_codes::{MainMenuTypedCode, MainMenuTypedCodes, VideoCodeFlags};
