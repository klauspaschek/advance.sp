mod common;

use common::{app_playing_in, tmp_root_with_carts};
use slot::app::{App, Phase};
use slot_input::{Action, Btn};
use slot_store::{Platform, Shader, StateRing};
use slot_ui::{Draw, QuickMenuFaces, QuickRow, TexId, HINT_EDGE, MOUTH_H, OUT_H, OUT_W};
use tempfile::TempDir;

fn playing() -> (TempDir, App) {
    let d = tmp_root_with_carts(&["Emerald", "Fusion"]);
    let a = app_playing_in(d.path(), "Emerald");
    assert!(
        matches!(a.phase(), Phase::Playing { .. }),
        "{:?}",
        a.phase()
    );
    (d, a)
}

fn press(a: &mut App, btn: Btn) {
    a.apply(Action::GbaDown(btn));
    a.apply(Action::GbaUp(btn));
}

fn go_to(a: &mut App, row: QuickRow) {
    a.apply(Action::QuickMenu);
    let path: &[QuickRow] = match row.page() {
        p if p == QuickRow::PLAY => &[],
        p if p == QuickRow::MAIN => &[QuickRow::Settings],
        p if p == QuickRow::PLAY_SCREEN => &[QuickRow::Settings, QuickRow::Screen],
        p if p == QuickRow::GENERAL => &[QuickRow::Settings, QuickRow::General],
        _ => &[QuickRow::Settings, QuickRow::Game],
    };
    for step in path.iter().copied().chain([row]) {
        for _ in 0..16 {
            let current=a.in_game_menu().unwrap();if current==step{break;}
            if slot_ui::menu_grid::is_page(current.page()) {
                let hidden=a.in_game_hidden();let cols=slot_ui::menu_grid::columns(current,&hidden);
                let now=current.position(&hidden);let target=step.position(&hidden);
                let direction=if now%cols<target%cols{Btn::Right}else if now%cols>target%cols{Btn::Left}else{Btn::Down};press(a,direction);
            }else{press(a,Btn::Down);}
        }
        assert_eq!(a.in_game_menu(), Some(step), "never reached {step:?}");
        if step != row {
            press(a, Btn::A);
        }
    }
}

#[test]
fn a_tap_of_menu_in_game_opens_on_resume_over_the_running_cart() {
    let (_d, mut a) = playing();
    a.apply(Action::QuickMenu);
    assert_eq!(a.in_game_menu(), Some(QuickRow::Resume));
    assert!(matches!(a.phase(), Phase::Playing { cart } if cart == "Emerald"));
    assert_eq!(a.quick_menu(), None);
}

#[test]
fn resume_and_b_each_close_it_back_into_the_game() {
    for close in [Btn::A, Btn::B] {
        let (_d, mut a) = playing();
        a.apply(Action::QuickMenu);
        press(&mut a, close);
        assert_eq!(a.in_game_menu(), None, "{close:?}");
        assert!(matches!(a.phase(), Phase::Playing { .. }));
    }
}

#[test]
fn a_tap_of_menu_closes_it_from_any_page() {
    let (_d, mut a) = playing();
    go_to(&mut a, QuickRow::Rumble);
    a.apply(Action::QuickMenu);
    assert_eq!(a.in_game_menu(), None);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
}

#[test]
fn b_climbs_the_in_game_pages_and_never_the_shelf_ones() {
    let (_d, mut a) = playing();
    go_to(&mut a, QuickRow::Rumble);
    press(&mut a, Btn::B);
    assert_eq!(a.in_game_menu(), Some(QuickRow::Game));
    press(&mut a, Btn::B);
    assert_eq!(a.in_game_menu(), Some(QuickRow::Settings));
    press(&mut a, Btn::B);
    assert_eq!(a.in_game_menu(), None);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
}

#[test]
fn screen_shows_the_palette_only_when_palettes_are_live() {
    let (_d, mut a) = playing();
    let empty = [
        QuickRow::States,
        QuickRow::Screenshots,
        QuickRow::UndoSave,
        QuickRow::UndoLoad,
    ];
    assert_eq!(
        a.in_game_hidden(),
        [&[QuickRow::CartStudio, QuickRow::WallpaperTint, QuickRow::Palette, QuickRow::Bezel, QuickRow::PlayAchievements, QuickRow::LeftStick, QuickRow::Tilt][..], &empty].concat()
    );
    a.set_palette_live(true);
    assert_eq!(
        a.in_game_hidden(),
        [&[QuickRow::CartStudio, QuickRow::WallpaperTint, QuickRow::Bezel, QuickRow::PlayAchievements, QuickRow::LeftStick, QuickRow::Tilt][..], &empty].concat()
    );
}

#[test]
fn shader_edits_the_running_platforms_shader() {
    let (_d, mut a) = playing();
    let before = a.screen_shader();
    go_to(&mut a, QuickRow::Shader);
    press(&mut a, Btn::Right);
    assert_ne!(a.screen_shader(), before);
    assert_ne!(a.screen_shader(), Shader::Off);
    assert_eq!(
        a.quick_value(QuickRow::Shader),
        a.quick_value(QuickRow::GbaShader)
    );
}

#[test]
fn colour_correction_toggles_the_running_platform_and_asks_the_core() {
    let (_d, mut a) = playing();
    let before = a.colour_correction();
    go_to(&mut a, QuickRow::ColourCorrection);
    press(&mut a, Btn::Right);
    assert_eq!(a.colour_correction(), !before);
    assert_eq!(a.take_colour_correction(), Some(!before));
}

#[test]
fn palette_steps_the_palette_and_asks_the_core() {
    let (_d, mut a) = playing();
    a.set_palette_live(true);
    let before = a.gb_colors_label();
    go_to(&mut a, QuickRow::Palette);
    press(&mut a, Btn::Right);
    assert_ne!(a.gb_colors_label(), before);
    assert!(a.take_gb_colors().is_some());
}

#[test]
fn the_in_game_screen_page_ends_with_brightness_and_blue_light() {
    let (d, mut a) = playing();
    let (power, backlight) = common::panel(d.path(), std::time::Duration::from_secs(300));
    a.set_power(power);
    let shown = QuickRow::PlayBrightness.shown(&a.in_game_hidden());
    assert_eq!(
        shown[..2],
        [QuickRow::PlayBrightness, QuickRow::PlayBlueLight]
    );
    let before = a.brightness();
    go_to(&mut a, QuickRow::PlayBrightness);
    press(&mut a, Btn::Right);
    assert_eq!(a.brightness(), before + 1);
    assert_eq!(
        backlight.load(std::sync::atomic::Ordering::Relaxed),
        before + 2,
        "the row moved the number and not the backlight"
    );
    press(&mut a, Btn::Down);
    assert_eq!(a.in_game_menu(), Some(QuickRow::PlayBlueLight));
    press(&mut a, Btn::Right);
    assert_eq!(a.blue_light(), 1);
}

#[test]
fn the_palette_row_shows_with_auto_in_a_game_boy_only_game() {
    let (_d, mut a) = playing();
    a.set_palette_live(true);
    assert_eq!(a.gb_colors(), slot_store::GbColors::Auto);
    assert!(!a.in_game_hidden().contains(&QuickRow::Palette));
    go_to(&mut a, QuickRow::Palette);
    assert_eq!(a.gb_colors_label(), "Auto");
    press(&mut a, Btn::Right);
    let grey = slot_store::GbColors::Palette(slot_store::GbPalette::parse("Grayscale").unwrap());
    assert_eq!(a.gb_colors(), grey);
    assert_eq!(a.take_gb_colors(), Some(grey));
}

#[test]
fn states_is_hidden_until_a_state_is_saved() {
    let (_d, mut a) = playing();
    a.apply(Action::QuickMenu);
    assert!(a.in_game_hidden().contains(&QuickRow::States));
    a.apply(Action::QuickMenu);
    a.apply(Action::SaveState);
    a.apply(Action::QuickMenu);
    assert!(!a.in_game_hidden().contains(&QuickRow::States));
}

#[test]
fn states_is_hidden_while_linked() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    a.begin_link(0);
    a.apply(Action::QuickMenu);
    assert!(a.in_game_hidden().contains(&QuickRow::States));
    assert!(a.in_game_hidden().contains(&QuickRow::Screenshots));
}

#[test]
fn screenshots_is_hidden_until_a_shot_is_taken() {
    let (_d, mut a) = playing();
    a.apply(Action::QuickMenu);
    assert!(a.in_game_hidden().contains(&QuickRow::Screenshots));
    a.apply(Action::QuickMenu);
    a.shot_taken(4, 2, vec![0x80; 32]);
    a.flush_shots();
    a.apply(Action::QuickMenu);
    assert!(!a.in_game_hidden().contains(&QuickRow::Screenshots));
    let at = QuickRow::PLAY.iter().position(|r| *r == QuickRow::States);
    assert_eq!(
        at.map(|i| QuickRow::PLAY[i + 1]),
        Some(QuickRow::Screenshots),
        "Screenshots does not follow States"
    );
}

#[test]
fn a_state_under_another_core_does_not_show_states() {
    let (d, mut a) = playing();
    StateRing::new(d.path(), Platform::Gba, slot_store::Core::Gpsp, "Emerald")
        .push(&[1; 8], b"png", "2026-10-22_17-30-05")
        .expect("push");
    a.apply(Action::QuickMenu);
    assert!(a.in_game_hidden().contains(&QuickRow::States));
}

#[test]
fn states_opens_the_switcher_and_b_comes_back_to_the_menu() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    go_to(&mut a, QuickRow::States);
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Polaroids { .. }));
    press(&mut a, Btn::B);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert_eq!(a.in_game_menu(), Some(QuickRow::States));
}

#[test]
fn loading_from_states_lands_in_the_game_with_no_menu() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    go_to(&mut a, QuickRow::States);
    press(&mut a, Btn::A);
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert_eq!(a.in_game_menu(), None);
}

#[test]
fn undoing_a_load_from_states_lands_in_the_game_with_no_menu() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    go_to(&mut a, QuickRow::States);
    press(&mut a, Btn::A);
    press(&mut a, Btn::A);
    go_to(&mut a, QuickRow::States);
    press(&mut a, Btn::A);
    assert_eq!(a.undo_label(), Some("undo load"));
    press(&mut a, Btn::X);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert_eq!(a.in_game_menu(), None);
}

#[test]
fn undo_save_sits_under_resume_only_after_a_save() {
    let (_d, mut a) = playing();
    a.apply(Action::QuickMenu);
    assert!(a.in_game_hidden().contains(&QuickRow::UndoSave));
    assert!(a.in_game_hidden().contains(&QuickRow::UndoLoad));
    a.apply(Action::QuickMenu);
    a.apply(Action::SaveState);
    a.apply(Action::QuickMenu);
    assert!(!a.in_game_hidden().contains(&QuickRow::UndoSave));
    assert!(a.in_game_hidden().contains(&QuickRow::UndoLoad));
    press(&mut a, Btn::Down);
    assert_eq!(a.in_game_menu(), Some(QuickRow::UndoSave));
}

#[test]
fn undo_save_from_the_menu_takes_the_save_back_and_resumes() {
    let (d, mut a) = playing();
    a.apply(Action::SaveState);
    go_to(&mut a, QuickRow::UndoSave);
    press(&mut a, Btn::A);
    let r = StateRing::new(d.path(), Platform::Gba, a.core(), "Emerald");
    assert!(r.list().unwrap().is_empty(), "the save was not undone");
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert_eq!(a.in_game_menu(), None);
    assert!(!a.undo_available(a.now()));
}

#[test]
fn undo_load_from_the_menu_replaces_undo_save_and_resumes() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    a.apply(Action::LoadState);
    a.apply(Action::QuickMenu);
    assert!(a.in_game_hidden().contains(&QuickRow::UndoSave));
    assert!(!a.in_game_hidden().contains(&QuickRow::UndoLoad));
    a.apply(Action::QuickMenu);
    go_to(&mut a, QuickRow::UndoLoad);
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert_eq!(a.in_game_menu(), None);
    assert!(!a.undo_available(a.now()));
}

#[test]
fn an_undo_row_that_expires_under_the_cursor_hands_it_to_resume() {
    let (_d, mut a) = playing();
    a.apply_at(Action::SaveState, 1_000);
    a.apply_at(Action::QuickMenu, 1_100);
    a.apply_at(Action::GbaDown(Btn::Down), 1_200);
    a.apply_at(Action::GbaUp(Btn::Down), 1_250);
    assert_eq!(a.in_game_menu(), Some(QuickRow::UndoSave));
    a.tick_ms(40_000);
    assert!(a.in_game_hidden().contains(&QuickRow::UndoSave));
    assert_eq!(a.in_game_menu(), Some(QuickRow::Resume));
}

#[test]
fn a_double_tap_inside_the_menu_opens_states() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    a.apply(Action::QuickMenu);
    a.apply(Action::Polaroids);
    assert!(matches!(a.phase(), Phase::Polaroids { .. }));
}

#[test]
fn a_double_tap_in_game_opens_the_switcher_and_b_goes_back_to_the_game() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    a.apply(Action::QuickMenu);
    a.apply(Action::Polaroids);
    assert!(matches!(a.phase(), Phase::Polaroids { .. }));
    press(&mut a, Btn::B);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert_eq!(a.in_game_menu(), None);
}

#[test]
fn a_refused_double_tap_in_game_leaves_the_game_playing() {
    let (_d, mut a) = playing();
    a.apply(Action::QuickMenu);
    a.apply(Action::Polaroids);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert_eq!(a.in_game_menu(), None);
}

#[test]
fn a_double_tap_inside_the_menu_comes_back_to_the_menu() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    go_to(&mut a, QuickRow::Settings);
    a.apply(Action::QuickMenu);
    a.apply(Action::Polaroids);
    assert!(matches!(a.phase(), Phase::Polaroids { .. }));
    press(&mut a, Btn::B);
    assert_eq!(a.in_game_menu(), Some(QuickRow::States));
}

#[test]
fn dozing_in_states_wakes_back_to_the_menu_and_forgets_it_after() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    go_to(&mut a, QuickRow::States);
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Polaroids { .. }));
    a.apply(Action::PowerTap);
    assert!(matches!(a.phase(), Phase::Doze { .. }));
    a.apply(Action::PowerTap);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert_eq!(a.in_game_menu(), Some(QuickRow::States));
    press(&mut a, Btn::B);
    for _ in 0..30 {
        a.update(1.0 / 60.0);
    }
    a.apply(Action::QuickMenu);
    a.apply(Action::Polaroids);
    press(&mut a, Btn::B);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert_eq!(a.in_game_menu(), None);
}

#[test]
fn the_menu_waits_for_the_screen_to_finish_powering_on() {
    let (_d, mut a) = playing();
    a.apply(Action::QuickMenu);
    a.apply(Action::PowerTap);
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    a.apply(Action::PowerTap);
    a.update(1.0 / 60.0);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert_eq!(a.in_game_menu(), Some(QuickRow::Resume));
    assert!(a.screen_power() < 1.0, "the screen was already fully on");
    let mut out = Vec::new();
    a.draw(&mut out);
    let scrim = out.iter().any(
        |d| matches!(d, slot_ui::Draw::RoundRect { colour, .. } if *colour == slot_ui::expressive::SURFACE && colour[3] > 0.1),
    );
    assert!(
        !scrim,
        "the menu drew over the slot while the screen powered on"
    );
    for _ in 0..120 {
        a.update(1.0 / 60.0);
    }
    let mut out = Vec::new();
    a.draw(&mut out);
    assert!(out.iter().any(|d| {
        matches!(d, slot_ui::Draw::RoundRect { colour, .. } if *colour == slot_ui::expressive::SURFACE && colour[3] > 0.1)
    }));
}

#[test]
fn exit_game_ejects_like_holding_menu() {
    let (_d, mut a) = playing();
    go_to(&mut a, QuickRow::ExitGame);
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Ejecting { .. }));
    assert_eq!(a.in_game_menu(), None);
}

#[test]
fn holding_menu_with_the_menu_open_ejects_and_drops_it() {
    let (_d, mut a) = playing();
    a.apply(Action::QuickMenu);
    a.apply(Action::Eject);
    assert!(matches!(a.phase(), Phase::Ejecting { .. }));
    assert_eq!(a.in_game_menu(), None);
}

#[test]
fn play_chords_do_nothing_while_the_menu_is_open() {
    let (d, mut a) = playing();
    let shader = a.screen_shader();
    let colour = a.colour_correction();
    a.apply(Action::QuickMenu);
    a.apply(Action::SaveState);
    a.apply(Action::ShaderNext);
    a.apply(Action::ColourCorrectionToggle);
    assert_eq!(a.screen_shader(), shader);
    assert_eq!(a.colour_correction(), colour);
    let ring = StateRing::new(d.path(), Platform::Gba, a.core(), "Emerald");
    assert!(ring.list().unwrap_or_default().is_empty());
    assert_eq!(a.in_game_menu(), Some(QuickRow::Resume));
}

#[test]
fn the_shelf_menu_still_opens_from_the_shelf() {
    let (_d, mut a) = playing();
    a.apply(Action::Eject);
    for _ in 0..240 {
        a.update(1.0 / 60.0);
    }
    assert!(matches!(a.phase(), Phase::Shelf), "{:?}", a.phase());
    a.apply(Action::QuickMenu);
    assert_eq!(a.quick_menu(), Some(QuickRow::MAIN[0]));
    assert_eq!(a.in_game_menu(), None);
}

#[test]
fn exit_game_is_not_offered_with_only_one_cart() {
    let d = tmp_root_with_carts(&["Emerald"]);
    let mut a = app_playing_in(d.path(), "Emerald");
    a.apply(Action::SaveState);
    a.apply(Action::QuickMenu);
    let hidden=a.in_game_hidden();let shown=QuickRow::Resume.shown(&hidden);
    assert!(shown.contains(&QuickRow::Settings));assert!(shown.contains(&QuickRow::States));assert!(!shown.contains(&QuickRow::ExitGame));
    for current in shown {for (dx,dy) in [(1,0),(-1,0),(0,1),(0,-1)]{assert_ne!(slot_ui::menu_grid::navigate(current,&hidden,dx,dy),QuickRow::ExitGame);}}
    assert!(a.in_game_hidden().contains(&QuickRow::ExitGame));
}

#[test]
fn exit_game_is_offered_with_two_carts() {
    let (_d, a) = playing();
    assert!(!a.in_game_hidden().contains(&QuickRow::ExitGame));
}

#[test]
fn sound_opens_in_game_and_returns_to_the_same_settings_row() {
    let (_d, mut a) = playing();
    go_to(&mut a, QuickRow::Bluetooth);
    press(&mut a, Btn::A);
    assert!(a.bluetooth.is_some());
    assert_eq!(a.in_game_menu(), Some(QuickRow::Bluetooth));
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    press(&mut a, Btn::B);
    assert!(a.bluetooth.is_none());
    assert_eq!(a.in_game_menu(), Some(QuickRow::Bluetooth));
    press(&mut a, Btn::B);
    assert_eq!(a.in_game_menu(), Some(QuickRow::Settings));
}

#[test]
fn connected_audio_indicator_is_drawn_next_to_the_in_game_battery() {
    let (_d, mut a) = playing();
    a.bluetooth_state(Some("AA:BB:CC:DD:EE:FF".into()), true);
    let icon = slot_ui::TexId::from_raw(991);
    a.hud_audio_indicator = Some(icon);
    go_to(&mut a, QuickRow::Settings);
    a.update(2.0);
    let mut draws = vec![];
    a.draw(&mut draws);
    assert!(draws
        .iter()
        .any(|d| matches!(d, slot_ui::Draw::Tex {tex,y,..} if *tex == icon && *y < 40.0)));
}

const CART: TexId = TexId::from_raw(77);
const OUT_H_F: f32 = slot_ui::OUT_H as f32;

fn paint_carts(a: &mut App) {
    for shelf in 0..6 {
        for index in 0..8 {
            a.set_cart_face(shelf, index, CART);
        }
    }
}

fn frames(a: &mut App, n: u32) {
    for _ in 0..n {
        a.update(1.0 / 60.0);
    }
}

fn cart_y(a: &App) -> f32 {
    let mut out = Vec::new();
    a.draw(&mut out);
    out.iter()
        .filter_map(|d| match *d {
            Draw::Tex { y, tex, .. } if tex == CART => Some(y),
            _ => None,
        })
        .fold(None, |best, y| Some(best.map_or(y, |b: f32| b.max(y))))
        .expect("the seated cart is not drawn")
}

fn legend_at(a: &App, id: usize) -> (f32, f32, f32) {
    let mut out = Vec::new();
    a.draw(&mut out);
    out.iter()
        .find_map(|d| match *d {
            Draw::Tex { x, y, w, tex, .. } if tex == TexId::from_raw(id) => Some((x, y, w)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("legend {id} is not drawn"))
}

fn menu_faces(a: &mut App) {
    let id = TexId::from_raw;
    a.set_quick_menu_faces(QuickMenuFaces {
        headings: vec![],
        labels: (0..QuickRow::ALL.len())
            .map(|i| [(id(100 + i), 80, 40), (id(130 + i), 80, 40)])
            .collect(),
        pointer: (id(700), 16, 40),
        values: Vec::new(),
        toggles: [false, true].map(|on| [false, true].map(|lit| (id(4000 + on as usize * 2 + lit as usize), 116, 40))),
        carets: [(id(300), 10, 40), (id(301), 10, 40)],
        legend: [
            (id(400), 70),
            (id(401), 110),
            (id(402), 80),
            (id(403), 90),
            (id(404), 85),
            (id(405), 75),
            (id(406), 95),
            (id(407), 90),
        ],
        legend_light: [
            (id(400), 70),
            (id(401), 110),
            (id(402), 80),
            (id(403), 90),
            (id(404), 85),
            (id(405), 75),
            (id(406), 95),
            (id(407), 90),
        ],
        descriptions: [(id(410), 300, 44), (id(411), 340, 44)],
    });
}

#[test]
fn the_pause_menu_slides_the_carousel_footer_up_and_back_down() {
    let (_d, mut a) = playing();
    paint_carts(&mut a);
    a.apply(Action::QuickMenu);
    frames(&mut a, 14);
    let rising = cart_y(&a);
    frames(&mut a, 20);
    let open = cart_y(&a);
    assert!(
        open < rising - 20.0,
        "the footer did not rise: {rising} -> {open}"
    );
    assert!(
        open >= OUT_H_F - MOUTH_H - 8.0,
        "the cart stands above the footer at {open}"
    );
    a.apply(Action::QuickMenu);
    frames(&mut a, 6);
    let falling = cart_y(&a);
    assert!(
        falling > open + 8.0,
        "closing the menu left the footer at {falling}, open was {open}"
    );
    frames(&mut a, 20);
    let mut out = Vec::new();
    a.draw(&mut out);
    assert!(
        !out.iter()
            .any(|d| matches!(*d, Draw::Tex { tex, .. } if tex == CART)),
        "the footer stayed up after the menu closed"
    );
}

#[test]
fn pause_legends_sit_on_the_link_line_at_either_end() {
    let (_d, mut a) = playing();
    menu_faces(&mut a);
    a.apply(Action::QuickMenu);
    frames(&mut a, 30);
    let (lx, ly, _) = legend_at(&a, 403);
    let (rx, ry, rw) = legend_at(&a, 402);
    let footer = OUT_H as f32 - MOUTH_H - slot_ui::MENU_HINT_H as f32 - 12.0;
    assert_eq!(ly, footer, "Resume does not fill the footer");
    assert_eq!(ry, footer, "Open does not fill the footer");
    assert!((lx - 16.0).abs() < 1.0, "Resume is not on the left: {lx}");
    let right = rx + rw - HINT_EDGE as f32;
    assert!(
        (right - (OUT_W as f32 - 16.0)).abs() < 1.0,
        "Open is not on the right: {right}"
    );
    assert!(legend_missing(&a, 400), "Back is drawn beside Resume");
}

fn legend_missing(a: &App, id: usize) -> bool {
    let mut out = Vec::new();
    a.draw(&mut out);
    !out.iter()
        .any(|d| matches!(*d, Draw::Tex { tex, .. } if tex == TexId::from_raw(id)))
}

#[test]
fn a_value_row_puts_change_on_the_right_of_the_footer() {
    let (_d, mut a) = playing();
    menu_faces(&mut a);
    go_to(&mut a, QuickRow::Shader);
    frames(&mut a, 30);
    let (lx, ly, _) = legend_at(&a, 400);
    let (rx, ry, rw) = legend_at(&a, 401);
    assert_eq!(
        (ly, ry),
        (
            OUT_H as f32 - MOUTH_H - slot_ui::MENU_HINT_H as f32 - 12.0,
            OUT_H as f32 - MOUTH_H - slot_ui::MENU_HINT_H as f32 - 12.0
        )
    );
    assert!((lx - 16.0).abs() < 1.0, "Back is not on the left: {lx}");
    let right = rx + rw - HINT_EDGE as f32;
    assert!(
        (right - (OUT_W as f32 - 16.0)).abs() < 1.0,
        "Change is not on the right: {right}"
    );
    assert!(
        legend_missing(&a, 403),
        "Resume stayed up off the play page"
    );
}

#[test]
fn closing_the_game_from_the_menu_keeps_the_footer_still_above_the_scaling_picture() {
    let (_d, mut a) = playing();
    paint_carts(&mut a);
    assert_eq!(a.screen_footer(), 0.0);
    a.apply(Action::QuickMenu);
    frames(&mut a, 34);
    a.apply(Action::Eject);
    let mut seen = 0.0;
    let mut y: Option<f32> = None;
    for _ in 0..40 {
        if a.screen_power() == 0.0 {
            break;
        }
        assert_eq!(a.screen_footer(), MOUTH_H);
        let at = cart_y(&a);
        if let Some(prev) = y {
            assert!(
                (at - prev).abs() < 0.5,
                "the footer moved from {prev} to {at} while the picture scaled"
            );
        }
        y = Some(at);
        seen = a.screen_power();
        a.update(1.0 / 60.0);
    }
    assert!(
        seen < 1.0 && seen > 0.0,
        "the picture never scaled, last {seen}"
    );
    let parked = y.expect("no footer during the close");
    assert!(
        parked >= OUT_H_F - MOUTH_H - 8.0,
        "the cart left the carousel footer at {parked}"
    );
}

#[test]
fn a_hotkey_eject_slides_the_footer_up_while_the_picture_closes() {
    let (_d, mut a) = playing();
    paint_carts(&mut a);
    a.apply(Action::Eject);
    let mut seen = Vec::new();
    for _ in 0..40 {
        a.update(1.0 / 60.0);
        if a.screen_power() == 0.0 {
            break;
        }
        seen.push(a.screen_footer());
    }
    assert!(
        seen.len() > 2,
        "the picture closed in {} frames",
        seen.len()
    );
    assert!(
        seen[0] < MOUTH_H / 2.0,
        "the footer jumped up to {} on the first frame",
        seen[0]
    );
    assert!(
        seen.windows(2).all(|w| w[1] >= w[0]),
        "the footer did not rise steadily: {seen:?}"
    );
    let last = *seen.last().unwrap();
    assert!(
        last > MOUTH_H * 0.8,
        "the footer was only at {last} when the picture went"
    );
}

fn cursor_on_a_shown_row(a: &App) {
    let row = a.in_game_menu().expect("the menu closed");
    assert!(
        !a.in_game_hidden().contains(&row),
        "the cursor sits on hidden {row:?}"
    );
}

#[test]
fn deleting_the_last_state_closes_and_hides_the_row() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    go_to(&mut a, QuickRow::States);
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Polaroids { .. }));
    press(&mut a, Btn::Y);
    press(&mut a, Btn::X);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert!(a.in_game_hidden().contains(&QuickRow::States));
    cursor_on_a_shown_row(&a);
}

#[test]
fn undoing_the_only_save_from_states_hides_the_row() {
    let (_d, mut a) = playing();
    a.apply(Action::SaveState);
    go_to(&mut a, QuickRow::States);
    press(&mut a, Btn::A);
    assert!(matches!(a.phase(), Phase::Polaroids { .. }));
    press(&mut a, Btn::X);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    assert!(a.in_game_hidden().contains(&QuickRow::States));
    cursor_on_a_shown_row(&a);
}

#[test]
fn a_refused_double_tap_in_the_menu_with_no_states_stays_on_a_shown_row() {
    let (_d, mut a) = playing();
    a.apply(Action::QuickMenu);
    assert_eq!(a.in_game_menu(), Some(QuickRow::Resume));
    a.apply(Action::QuickMenu);
    a.apply(Action::Polaroids);
    assert!(matches!(a.phase(), Phase::Playing { .. }));
    cursor_on_a_shown_row(&a);
}

#[test]
fn settings_opens_the_same_complete_four_column_home_as_the_carousel() {
    let (_d,mut a)=playing();go_to(&mut a,QuickRow::Settings);press(&mut a,Btn::A);
    assert_eq!(a.in_game_menu(),Some(QuickRow::General));
    assert_eq!(slot_ui::menu_grid::columns(QuickRow::General,&a.in_game_hidden()),4);
    for row in QuickRow::MAIN {common::navigate_in_game_menu(&mut a,row);assert_eq!(a.in_game_menu(),Some(row));}
    assert!(matches!(a.phase(),Phase::Playing{..}));
}
#[test]
fn about_and_clock_return_to_the_same_paused_game_without_powering_it_down() {
    for row in [QuickRow::About,QuickRow::DateTime] {
        let (_d,mut a)=playing();a.update(1.0);a.apply(Action::QuickMenu);
        common::navigate_in_game_menu(&mut a,QuickRow::Settings);press(&mut a,Btn::A);
        common::navigate_in_game_menu(&mut a,QuickRow::General);
        press(&mut a,Btn::A);for _ in 0..16 {if a.in_game_menu()==Some(row){break;}press(&mut a,Btn::Down);}
        assert_eq!(a.in_game_menu(),Some(row));press(&mut a,Btn::A);a.update(1.0);
        assert!(matches!((row,a.phase()),(QuickRow::About,Phase::About)|(QuickRow::DateTime,Phase::SetClock{..})));
        assert_eq!(a.screen_power(),1.0);
        press(&mut a,Btn::B);assert!(matches!(a.phase(),Phase::Playing{cart}if cart=="Emerald"));assert_eq!(a.in_game_menu(),Some(row));
        press(&mut a,Btn::B);assert_eq!(a.in_game_menu(),Some(QuickRow::General));
    }
}

fn slot_y(a:&App,id:TexId)->f32 {
    let mut out=vec![];a.draw(&mut out);
    let ys:Vec<_>=out.iter().filter_map(|d|match d {Draw::Tex{tex,y,..}|Draw::Part{tex,y,..} if *tex==id=>Some(*y),_=>None}).collect();
    assert!(!ys.is_empty(),"hardware strip disappeared");
    assert!(ys.iter().all(|y|(*y-ys[0]).abs()<0.01),"a second strip bypassed the slide: {ys:?}");
    ys[0]
}

#[test]
fn production_menu_hardware_slides_up_and_keeps_its_depth_order() {
    let (_d,mut a)=playing();menu_faces(&mut a);paint_carts(&mut a);frames(&mut a,40);
    let back=TexId::from_raw(8000);let front=TexId::from_raw(8001);a.set_slot_faces(back,front);
    a.apply(Action::QuickMenu);frames(&mut a,13);
    let first=slot_y(&a,front);frames(&mut a,3);let middle=slot_y(&a,front);frames(&mut a,40);let end=slot_y(&a,front);
    assert!(first>middle+1.0&&middle>end+1.0,"slot popped in: {first}, {middle}, {end}");
    assert!((end-(OUT_H as f32-MOUTH_H)).abs()<0.1);
    a.apply(Action::QuickMenu);frames(&mut a,4);assert!(slot_y(&a,front)>end+1.0);
}

#[test]
fn hold_menu_exit_slides_the_slot_up_on_native_and_framed_panels() {
    for panel in [(640,480),(720,720)] {
        let (_d,mut a)=playing();a.set_panel(panel);menu_faces(&mut a);paint_carts(&mut a);frames(&mut a,40);
        let front=TexId::from_raw(8001);a.set_slot_faces(TexId::from_raw(8000),front);
        a.apply(Action::Eject);assert!(matches!(a.phase(),Phase::Ejecting{..}));
        let first=slot_y(&a,front);frames(&mut a,4);let middle=slot_y(&a,front);frames(&mut a,20);let end=slot_y(&a,front);
        assert!(first>middle+1.0&&middle>end+1.0,"exit slot popped in on {panel:?}: {first}, {middle}, {end}");
    }
}

#[test]
fn about_from_in_game_settings_keeps_the_game_behind_the_card() {
    let (_d,mut a)=playing();a.set_game_ready(true);menu_faces(&mut a);frames(&mut a,40);
    go_to(&mut a,QuickRow::About);frames(&mut a,40);press(&mut a,Btn::A);frames(&mut a,40);
    assert!(matches!(a.phase(),Phase::About));let mut out=vec![];a.draw(&mut out);
    assert!(matches!(out.first(),Some(Draw::Game)),"About replaced the game backdrop: {:?}",out.first());
    assert!(!out.iter().any(|d|matches!(d,Draw::Lava{..})),"launcher wallpaper leaked into About");
    press(&mut a,Btn::B);assert!(matches!(a.phase(),Phase::Playing{..}));assert_eq!(a.in_game_menu(),Some(QuickRow::About));
}

#[test]
fn the_game_menu_uses_one_translucent_tint_to_the_bottom_edge_before_its_card() {
    for light in [false,true] {
        let (d,mut a)=playing();
        if light {let mut state=slot_store::read_slot_state(d.path());state.appearance=slot_store::Appearance::Light;slot_store::write_slot_state(d.path(),&state).unwrap();a=App::boot(d.path());a.set_snapshot(common::StubSnapshot::boxed());a.on_core_ready();frames(&mut a,120);}
        a.set_game_ready(true);menu_faces(&mut a);a.apply(Action::QuickMenu);frames(&mut a,50);
        let mut out=vec![];a.draw(&mut out);let game=out.iter().position(|d|matches!(d,Draw::Game)).unwrap();
        assert!(matches!(out[game+1],Draw::Rect{x:0.0,y:0.0,w,h,colour} if w==a.canvas().w&&h==480.0&&colour[3]>0.5&&colour[3]<0.7));
        assert_eq!(out.iter().filter(|d|matches!(d,Draw::Rect{x:0.0,y:0.0,w,h,colour} if *w==a.canvas().w&&*h==480.0&&colour[3]>0.5&&colour[3]<0.95)).count(),1);
    }
}

fn unique_hardware_rect(out: &[Draw], id: TexId) -> [f32; 4] {
    let draws: Vec<_> = out.iter().filter_map(|d| match *d {
        Draw::Tex { x, y, w, h, tex, .. } | Draw::Part { x, y, w, h, tex, .. }
            if tex == id => Some([x, y, w, h]),
        _ => None,
    }).collect();
    assert_eq!(draws.len(), 1, "expected one carried hardware layer for {id:?}, got {draws:?}");
    draws[0]
}

#[test]
fn about_carries_one_seated_cartridge_and_its_interior_with_the_shell() {
    for platform in [Platform::Gba, Platform::Gb, Platform::Gbc] {
        let d = match platform {
            Platform::Gba => common::tmp_root_with_carts(&["First", "Second"]),
            Platform::Gb => common::tmp_root_with_gb_carts(&["First", "Second"]),
            Platform::Gbc => common::tmp_root_with_gbc_carts(&["First", "Second"]),
        };
        std::fs::write(d.path().join(slot_store::CART_SHELL_FILE), "First = auto 8090a0 clear\n").unwrap();
        slot_store::write_slot_state(d.path(), &slot_store::SlotState {
            clock_set: true, cart: Some("First".into()), cart_platform: Some(platform),
            ..Default::default()
        }).unwrap();
        let mut a = App::boot(d.path());
        a.set_snapshot(common::StubSnapshot::boxed());
        a.on_core_ready();
        frames(&mut a, 120);
        a.set_game_ready(true);
        menu_faces(&mut a);
        let (back, front, interior) = (TexId::from_raw(9200), TexId::from_raw(9201), TexId::from_raw(9202));
        a.set_slot_faces(back, front);
        a.set_about_body_face(TexId::from_raw(9203));
        a.set_sticker_face(TexId::from_raw(9204));
        for shelf in 0..6 {
            for index in 0..8 {
                a.set_cart_face(shelf, index, CART);
                a.set_cart_interior(shelf, index, interior);
            }
        }
        go_to(&mut a, QuickRow::About);
        frames(&mut a, 60);
        let mut initial = vec![];
        a.draw(&mut initial);
        let resting = unique_hardware_rect(&initial, CART);
        let mouth_resting = unique_hardware_rect(&initial, front);
        press(&mut a, Btn::A);
        frames(&mut a, 8);
        let mut raised = vec![];
        a.draw(&mut raised);
        let cart = unique_hardware_rect(&raised, CART);
        let behind = unique_hardware_rect(&raised, interior);
        let mouth = unique_hardware_rect(&raised, front);
        assert_eq!(cart, behind, "the transparent interior separated from the {platform:?} cartridge");
        assert!(mouth[1] < mouth_resting[1] && cart[1] < resting[1], "the {platform:?} cart stayed stationary as the shell rose");
        let layer = |id| raised.iter().position(|d| matches!(d, Draw::Tex { tex, .. } | Draw::Part { tex, .. } if *tex == id)).unwrap();
        assert!(layer(back) < layer(interior) && layer(interior) < layer(CART) && layer(CART) < layer(front), "the {platform:?} cartridge escaped the slot depth layers");
        press(&mut a, Btn::B);
        frames(&mut a, 90);
        let mut returned = vec![];
        a.draw(&mut returned);
        assert_eq!(unique_hardware_rect(&returned, CART), resting, "{platform:?} seating changed after About");
        assert_eq!(unique_hardware_rect(&returned, front), mouth_resting);
        assert!(matches!(a.phase(), Phase::Playing { cart } if cart == "First"));
    }
}

// #209: the tall GB/GBC cartridge used to be appended after the pause card.
#[test]
fn pause_cards_and_labels_occlude_the_entire_seated_slot_assembly() {
    for platform in [Platform::Gba, Platform::Gb, Platform::Gbc] {
        for light in [false, true] {
            for panel in [(640, 480), (720, 480)] {
                let d = match platform {
                    Platform::Gba => common::tmp_root_with_carts(&["First", "Second"]),
                    Platform::Gb => common::tmp_root_with_gb_carts(&["First", "Second"]),
                    Platform::Gbc => common::tmp_root_with_gbc_carts(&["First", "Second"]),
                };
                std::fs::write(d.path().join(slot_store::CART_SHELL_FILE), "First = auto 8090a0 clear\n").unwrap();
                slot_store::write_slot_state(d.path(), &slot_store::SlotState {
                    clock_set: true, cart: Some("First".into()), cart_platform: Some(platform),
                    appearance: if light { slot_store::Appearance::Light } else { slot_store::Appearance::Dark },
                    ..Default::default()
                }).unwrap();
                let mut a = App::boot(d.path());
                a.set_snapshot(common::StubSnapshot::boxed());
                a.on_core_ready();
                a.set_panel(panel);
                a.set_game_ready(true);
                frames(&mut a, 120);
                menu_faces(&mut a);
                paint_carts(&mut a);
                let (back, interior, front) = (TexId::from_raw(9200), TexId::from_raw(9201), TexId::from_raw(9202));
                a.set_slot_faces(back, front);
                for shelf in 0..6 { for index in 0..8 { a.set_cart_interior(shelf, index, interior); } }
                a.apply(Action::QuickMenu);
                // Opening, focus changes, Settings expansion and closing all
                // share the same stack. Check every animation frame, not just rest.
                for (step, button) in [None, Some(Btn::Right), Some(Btn::A), Some(Btn::B), Some(Btn::B)].into_iter().enumerate() {
                    if let Some(button) = button { press(&mut a, button); }
                    for frame in 0..60 {
                        frames(&mut a, 1);
                        let mut out = vec![];
                        a.draw(&mut out);
                        let layer = |id| out.iter().position(|d| matches!(d, Draw::Tex { tex, .. } | Draw::Part { tex, .. } if *tex == id));
                        let Some(cart) = layer(CART) else { continue; };
                        let front = layer(front).unwrap();
                        assert!(layer(back).unwrap() < layer(interior).unwrap());
                        assert!(layer(interior).unwrap() < cart && cart < front);
                        let labels: Vec<_> = out.iter().enumerate().filter_map(|(i, d)| match d {
                            Draw::Tex { tex, .. } | Draw::Part { tex, .. }
                                if (0..QuickRow::ALL.len()).any(|r| *tex == TexId::from_raw(100+r) || *tex == TexId::from_raw(130+r)) => Some(i),
                            _ => None,
                        }).collect();
                        if labels.is_empty() { continue; }
                        assert!(labels.iter().all(|i| *i > front), "{platform:?} {panel:?} light={light} step={step} frame={frame}: cart covers menu ink");
                        assert!(out[front+1..].iter().any(|d| matches!(d, Draw::RoundRect { w, colour, .. } if *w > 100.0 && colour[3] > 0.0)),
                            "{platform:?} {panel:?} step={step} frame={frame}: card surface must cover cartridge too");
                    }
                }
            }
        }
    }
}
