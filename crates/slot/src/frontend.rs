use std::time::{Duration, Instant};

use slot_gfx::{Compositor, Draw, OUT_H, OUT_W, ScreenEffect, TexId};

const PAPER: &[u8] = include_bytes!("../assets/paper.png");
use crate::shot_loader::{ShotLoader, Want};
use slot_input::{InputSource, Millis};
use slot_power::{Platform, Power};
use slot_store::{BezelPick, Platform as Console, ShellColour, format_stamp};
use slot_ui::{
    ALERT_PX, CartFace, GbShell, HUD_ICON_PX, HUD_INK, Icon, LEGEND, LinkBadge,
    PowerChoice, QuickMenuFaces, QuickRow, QuickValue, RebuildScreen, StickerFields, Toast,
    UndoFace, badge_face, bezel_face, cart_shadow, chip_face, chip_shadow_face,
    core_button_legends, default_game_bezel_face, delete_legends, footer_ink,
    game_bezel_face, gb_cart_shadow, hint_face, icon_face, link_button_legends,
    menu_detail_face, menu_face, photo_face, prompt_legends, quick_caret_face,
    quick_description_face, quick_label_face, quick_legend_faces, quick_pointer_face,
    quick_value_face, rebuild_count_face, rebuild_title_face,
    repair_legends, set_clock_hint_face, socket_face, sticker_face, title_face, toast_face,
    wallpaper_face,
};

use crate::app::{App, LinkRow, Phase};
use crate::build_info::Build;
use crate::cart_faces::CartFaces;
use crate::face_builder::FaceBuilder;
use crate::label_cache::{self, Rebuild};
use crate::link_art_builder::LinkArtBuilder;
use crate::link_screen::{LinkSprites, Sprite};
use crate::link_start::{LinkFail, LinkStep};
use crate::session::Session;

const DOZE_TIMEOUT: Duration = Duration::from_secs(180);

const ALERT_INK: [u8; 3] = [0xf0, 0xb4, 0x3c];

pub struct Frontend {
    menu_chrome_cache: Vec<(slot_ui::UndoFace,TexId,usize)>,
    kid_meter_tex:Option<TexId>,kid_meter_key:Option<(u64,u64,bool)>,
    hud_meter_tex:[Option<TexId>;2],hud_meter_key:Option<(slot_ui::HudKind,u8,Icon,bool)>,
    network_meter_tex:Option<TexId>,network_meter_key:Option<(String,u64,u64,bool,bool)>,
    studio_gallery_tex:Option<TexId>,
    studio_art_tex:Option<TexId>,
    studio_cart_tex:Option<TexId>,
    studio_tex: Option<TexId>,
    studio_old_tex: Option<TexId>,
    studio_page: Option<u64>,
    network_tex: Option<TexId>,
    network_old_tex: Option<TexId>,
    network_page: Option<u64>,
    bluetooth_tex: Option<TexId>,
    bluetooth_old_tex: Option<TexId>,
    bluetooth_page: Option<u64>,
    bluetooth_spinner: Vec<TexId>,
    spinner_frames: Option<std::sync::mpsc::Receiver<Vec<slot_ui::UndoFace>>>,
    ra_sync_icon: Option<TexId>,
    radio_icon: Option<TexId>,
    pad_icon: Option<TexId>,
    wifi_connecting_icon: Option<TexId>,
    hud_wifi_connecting_icon: Option<TexId>,
    wifi_icon: Option<TexId>,
    hud_wifi_icon: Option<TexId>,
    audio_icon: Option<TexId>,
    hud_audio_icon: Option<TexId>,
    audio_icon_key: Option<(u8, bool)>,
    mute_icon: Option<TexId>,
    hud_mute_icon: Option<TexId>,
    mute_icon_key: Option<bool>,
    bluetooth_lines: Vec<String>,
    settings_notice: slot_ui::SettingsNotice,
    settings_notice_tex: Option<TexId>,
    settings_notice_face: Option<(TexId,u32,u32)>,
    settings_notice_text: String,
    session: Session,
    start: Instant,
    last: Instant,
    draws: Vec<Draw>,
    polaroid_texes: Vec<TexId>,
    title_tex: Option<TexId>,
    faces: FaceBuilder,
    cart_faces: CartFaces,
    rebuild: Option<Rebuild>,
    stale_check: Option<std::sync::mpsc::Receiver<Vec<slot_store::Cart>>>,
    ui_faces: Option<std::sync::mpsc::Receiver<UiFaces>>,
    rebuild_faces: RebuildFaces,
    link_art: LinkArtBuilder,
    link_art_done: bool,
    core_asked: Option<(String,u64)>,
    core_tex: CoreTextures,
    core_built: Option<(String,u64)>,
    undo_tex: Option<TexId>,
    switcher: Switcher,
    clocks: Clocks,
    about: AboutFace,
    quick_clock: QuickClock,
    quick_palette: QuickPalette,
    schedule_tex: Option<TexId>,
    schedule_old_tex: Option<TexId>,
    schedule_page: Option<u64>,
    kid_tex: Option<TexId>,
    kid_old_tex: Option<TexId>,
    kid_page: Option<u64>,
    kid_lines: Vec<String>,
    wallpaper: WallpaperSync,
    game_bezel: BezelSync,
    look: Option<ShelfLook>,
    link_shot: Option<TexId>,
    link_shot_size: (u32, u32),
    link_shot_shown: bool,
    boot_intro_cancelled: bool,
    boot_intro_requested: bool,
    boot_intro: Option<(crate::boot_motion::BootMotion, Option<Instant>)>,
}

#[derive(Default)]
struct RebuildFaces {
    title: Option<(TexId, u32, u32)>,
    count: Option<TexId>,
    count_size: (u32, u32),
    shown: Option<usize>,
}

#[derive(Default)]
struct QuickClock {
    dim: Option<TexId>,
    lit: Option<TexId>,
    shown: String,
}

#[derive(Default)]
struct QuickPalette {
    dim: Option<TexId>,
    lit: Option<TexId>,
    shown: &'static str,
}

#[derive(Default)]
struct BezelSync {
    tex: Option<TexId>,
    image: Option<(Console, BezelPick, (u32, u32))>,
    /// The TV bezel uploaded to the compositor: system, file and the TV framebuffer's size.
    tv: Option<(Console, String, (u32, u32))>,
    labels: [String; 3],
    faces: [(Option<TexId>, Option<TexId>); 3],
}

#[derive(Default)]
struct WallpaperSync {
    header_light:[bool;3],
    footer_light:[bool;2],
    tex: Option<TexId>,
    image: Option<(String, (u32, u32))>,
    label: String,
    dim: Option<TexId>,
    lit: Option<TexId>,
}

#[derive(Default)]
struct AboutFace {
    tex: Option<TexId>,
    battery: Option<u8>,
    body: Option<TexId>,
    colour: Option<ShellColour>,
}

#[derive(Default)]
struct Clocks {
    line: Option<TexId>,
    hint: Option<TexId>,
    shelf: Option<TexId>,
    picked: Option<String>,
    shown: String,
    battery: String,
    battery_tex: Option<TexId>,
    platform: String,
    platform_tex: Option<TexId>,
    title: String,
    title_tex: Option<TexId>,
    ink: [u8; 3],
}

struct ShelfLook {
    slot: [[TexId; 2]; 4],
    bolt: [TexId; 2],
    port: [Option<TexId>; 4],
    legend: [Vec<(TexId, u32)>; 2],
    applied: Option<(bool, ShellColour, bool, bool)>,
}

#[derive(Default)]
struct Switcher {
    open: bool,
    titled: Option<String>,
    shot: Option<TexId>,
    loader: Option<ShotLoader>,
    opened: u64,
    window: Vec<std::path::PathBuf>,
    thumbs: std::collections::HashMap<std::path::PathBuf, TexId>,
    spare: Vec<TexId>,
    full_wanted: Option<std::path::PathBuf>,
    full_pending: Option<std::path::PathBuf>,
    full_asked: Option<std::time::Instant>,
    first_window: Option<std::time::Instant>,
    counted: Option<String>,
    count: Option<TexId>,
    prompted: Option<(String, &'static str)>,
    prompt_title: Option<TexId>,
    prompt_detail: Option<TexId>,
}

impl Frontend {
    pub fn boot(platform: Box<dyn Platform>) -> Self {
        Self::boot_with(platform, crate::audio::opened_sink())
    }

    pub fn boot_with(platform: Box<dyn Platform>, sink: Box<dyn crate::audio::AudioSink>) -> Self {
        let now = Instant::now();
        let cart_faces = CartFaces::spawn(platform.root().to_path_buf());
        let mut session = Session::boot_with(platform.root().to_path_buf(), sink);
        crate::boot_time::mark("session");
        let stale_check =
            Self::check_labels(platform.root(), session.app().carts().cloned().collect());
        session
            .app_mut()
            .set_power(Power::new(platform, DOZE_TIMEOUT));
        Frontend {
            menu_chrome_cache:Vec::new(),kid_meter_tex:None,kid_meter_key:None,hud_meter_tex:[None;2],hud_meter_key:None,
            network_meter_tex:None,network_meter_key:None,network_tex: None,studio_tex:None,studio_art_tex:None,studio_cart_tex:None,studio_gallery_tex:None,studio_old_tex:None,studio_page:None,
            network_old_tex: None,
            network_page: None,
            bluetooth_tex: None,
            bluetooth_old_tex: None,
            bluetooth_page: None,
            bluetooth_spinner: Vec::new(),
            spinner_frames: Some({
                let (tx,rx)=std::sync::mpsc::channel();
                std::thread::spawn(move || {let _=tx.send((0..slot_ui::LOADING_FRAMES).map(|f|slot_ui::loading_face_at(f,96)).collect());});
                rx
            }),
            ra_sync_icon: None,
            radio_icon: None,
            pad_icon: None,
            wifi_connecting_icon: None,
            hud_wifi_connecting_icon: None,
            wifi_icon: None,
            hud_wifi_icon: None,
            audio_icon: None,
            hud_audio_icon: None,
            audio_icon_key: None,
            mute_icon: None,
            hud_mute_icon: None,
            mute_icon_key: None,
            bluetooth_lines: Vec::new(),
            settings_notice: slot_ui::SettingsNotice::default(),
            settings_notice_tex: None,
            settings_notice_face: None,
            settings_notice_text: String::new(),
            session,
            start: now,
            last: now,
            draws: Vec::new(),
            polaroid_texes: Vec::new(),
            title_tex: None,
            faces: FaceBuilder::spawn(),
            cart_faces,
            rebuild: None,
            stale_check,
            ui_faces: None,
            rebuild_faces: RebuildFaces::default(),
            link_art: LinkArtBuilder::spawn(),
            link_art_done: false,
            core_asked: None,
            core_tex: CoreTextures::default(),
            core_built: None,
            undo_tex: None,
            switcher: Switcher::default(),
            clocks: Clocks::default(),
            about: AboutFace::default(),
            quick_clock: QuickClock::default(),
            quick_palette: QuickPalette::default(),
            schedule_tex: None,
            schedule_old_tex: None,
            schedule_page: None,
            kid_tex: None,
            kid_old_tex: None,
            kid_page: None,
            kid_lines: Vec::new(),
            wallpaper: WallpaperSync::default(),
            game_bezel: BezelSync::default(),
            look: None,
            link_shot: None,
            link_shot_size: (0, 0),
            link_shot_shown: false,
            boot_intro: None,
            boot_intro_cancelled: false,
            boot_intro_requested: false,
        }
    }

    fn upload_paper(compositor: &mut Compositor) {
        let mut dec = png::Decoder::new(std::io::Cursor::new(PAPER));
        dec.set_transformations(png::Transformations::normalize_to_color8());
        let Ok(mut reader) = dec.read_info() else {
            return;
        };
        let mut buf = vec![0u8; reader.output_buffer_size()];
        let Ok(info) = reader.next_frame(&mut buf) else {
            return;
        };
        if info.color_type != png::ColorType::Grayscale || info.width != info.height {
            return;
        }
        compositor.set_paper(info.width, &buf[..info.buffer_size()]);
    }

    pub fn upload_faces(&mut self, compositor: &mut Compositor) {
        self.upload_boot_faces(compositor);
        if let Some(faces) = self.ui_faces.take().and_then(|rx| rx.recv().ok()) {
            self.place_ui_faces(compositor, faces);
        }
    }

    pub fn upload_boot_faces(&mut self, compositor: &mut Compositor) {
        Self::upload_paper(compositor);
        crate::boot_time::mark("paper");
        if self.rebuild.is_none() {
            self.cart_faces.sync(self.session.app_mut(), compositor);
        }
        crate::boot_time::mark("cart faces");
        let (tx, rx) = std::sync::mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("slot-ui-faces".into())
            .spawn(move || {
                let _ = tx.send(UiFaces::build());
            });
        match spawned {
            Ok(_) => self.ui_faces = Some(rx),
            Err(_) => self.place_ui_faces(compositor, UiFaces::build()),
        }
        let icons = Icon::ALL
            .iter()
            .map(|i| {
                let f = match i {Icon::Volume|Icon::VolumeZero|Icon::VolumeMuted|Icon::Brightness|Icon::BlueLight|Icon::Bluetooth|Icon::BluetoothMuted|Icon::Headphones|Icon::HeadphonesMuted=>slot_ui::control_icon_face(*i,HUD_ICON_PX as u32,HUD_INK),_=>icon_face(*i, HUD_ICON_PX, HUD_INK)};
                compositor.create_ui_texture(f.w, f.h, &f.rgba)
            })
            .collect();
        self.session.app_mut().set_icon_faces(icons);
        let alert = icon_face(Icon::Alert, ALERT_PX, ALERT_INK);
        let alert = compositor.create_ui_texture(alert.w, alert.h, &alert.rgba);
        self.session.app_mut().set_alert_face(alert);
        let legend = legend_faces(compositor, &LEGEND);
        self.session.app_mut().set_legend_faces(legend);
        let shot_hints = slot_ui::gallery_button_legends().iter().map(|f| {
            let tex=compositor.create_ui_texture(f.w,f.h,&f.rgba);compositor.mark_hint_texture(tex,0);(tex,f.w)
        }).collect();
        self.session.app_mut().set_shot_hint_faces(shot_hints);
        let tick = slot_ui::tick_cap_face();
        let tick = (
            compositor.create_ui_texture(tick.w, tick.h, &tick.rgba),
            tick.w,
            tick.h,
        );
        self.session.app_mut().set_shot_tick_face(tick);
        let hint = set_clock_hint_face();
        let tex=compositor.create_ui_texture(hint.w,hint.h,&hint.rgba);compositor.mark_hint_texture(tex,1);
        self.clocks.hint=Some(tex);
        let back = slot_ui::prompt_legends(slot_ui::HUD_INK,"Back","Save").into_iter().next().unwrap();
        let tex = compositor.create_ui_texture(back.w, back.h, &back.rgba);
        compositor.mark_hint_texture(tex,0);
        self.session.app_mut().set_clock_back_face((tex, back.w));
        let removal = slot_ui::favorite_remove_face();
        let tex = compositor.create_ui_texture(removal.w, removal.h, &removal.rgba);
        self.session
            .app_mut()
            .set_favorite_remove_face(tex, removal.w, removal.h);
        let removal = slot_ui::kid_remove_face();
        let tex = compositor.create_ui_texture(removal.w, removal.h, &removal.rgba);
        self.session.app_mut().set_kid_remove_face(tex, removal.w, removal.h);
        let star = slot_ui::star_face(slot_ui::STAR_SCALE, slot_ui::STAR_INK);
        let id = compositor.create_texture(star.w, star.h, &star.rgba);
        self.session.app_mut().set_star_face(id, star.w, star.h);
        let smiley = slot_ui::kid_smiley_face();
        let id = compositor.create_texture(smiley.w, smiley.h, &smiley.rgba);
        self.session.app_mut().set_kid_face(id, smiley.w, smiley.h);
        let smiley=slot_ui::kid_status_face();
        self.session.app_mut().kid_status_icon=Some(compositor.create_ui_texture(smiley.w,smiley.h,&smiley.rgba));
        let shadow = cart_shadow();
        let id = compositor.create_texture(shadow.w, shadow.h, &shadow.rgba);
        self.session.app_mut().set_cart_shadow(id);
        let notched = gb_cart_shadow(GbShell::Notched);
        let notched = compositor.create_texture(notched.w, notched.h, &notched.rgba);
        let rounded = gb_cart_shadow(GbShell::Rounded);
        let rounded = compositor.create_texture(rounded.w, rounded.h, &rounded.rgba);
        self.session.app_mut().set_gb_cart_shadows(notched, rounded);
        let board = slot_ui::cart_backing(None);
        let board = compositor.create_texture(board.w, board.h, &board.rgba);
        self.session.app_mut().set_cart_backing(board);
        let notched = slot_ui::cart_backing(Some(GbShell::Notched));
        let notched = compositor.create_texture(notched.w, notched.h, &notched.rgba);
        let rounded = slot_ui::cart_backing(Some(GbShell::Rounded));
        let rounded = compositor.create_texture(rounded.w, rounded.h, &rounded.rgba);
        self.session
            .app_mut()
            .set_gb_cart_backings(notched, rounded);
        let slot = {
            let mut upload =
                |bytes: &[u8]| compositor.create_texture(slot_ui::SLOT_TEXTURE_W, slot_ui::SLOT_TEXTURE_H, bytes);
            ShellColour::FINISHES.map(|colour| slot_ui::shell_slot_faces(colour).map(&mut upload))
        };
        let dark_bolt = slot_ui::status_icon_face(Icon::Charging, HUD_INK);
        let light_bolt = slot_ui::status_icon_face(Icon::Charging, HUD_INK);
        let bolt = [
            compositor.create_ui_texture(dark_bolt.w, dark_bolt.h, &dark_bolt.rgba),
            compositor.create_ui_texture(light_bolt.w, light_bolt.h, &light_bolt.rgba),
        ];
        self.look = Some(ShelfLook {
            slot,
            bolt,
            port: [None; 4],
            legend: [Vec::new(), Vec::new()],
            applied: None,
        });
        self.apply_look();
        crate::boot_time::mark("shelf faces");
        self.upload_ground(compositor);
    }

    fn upload_ground(&mut self, compositor: &mut Compositor) {
        let Some(rgba) = slot_ui::default_background() else {
            return;
        };
        let id = compositor.create_background_texture(OUT_W, OUT_H, rgba);
        self.session.app_mut().set_ground(id);
        if let Some(rgba) = slot_ui::blur_background() {
            let id = compositor.create_background_texture(OUT_W, OUT_H, rgba);
            self.session.app_mut().set_blur(id);
        }
    }

    fn apply_look(&mut self) {
        let light = self.session.app().light();
        let colour = self.session.app().shell_colour();
        let ready = self.look.as_ref().map(|look| {
            let i = usize::from(light);
            let legend_ready = !look.legend[i].is_empty();
            let port_ready = look.port[colour.finish_index()].is_some();
            (
                look.applied == Some((light, colour, legend_ready, port_ready)),
                look.slot[colour.finish_index()],
                look.bolt[i],
                look.bolt[0],
                look.port[colour.finish_index()],
                look.legend[i].clone(),
                legend_ready,
                port_ready,
            )
        });
        let Some((done, slot, bolt, hud_bolt, port, legend, legend_ready, port_ready)) = ready
        else {
            return;
        };
        if done {
            return;
        }
        self.session.app_mut().set_slot_faces(slot[0], slot[1]);
        self.session.app_mut().set_bolt_face(bolt);
        self.session.app_mut().set_hud_bolt_face(hud_bolt);
        if let Some(tex) = port {
            self.session.app_mut().set_link_port(tex);
        }
        if legend_ready {
            self.session.app_mut().set_link_legend_faces(legend);
        }
        if let Some(look) = &mut self.look {
            look.applied = Some((light, colour, legend_ready, port_ready));
        }
    }

    fn poll_ui_faces(&mut self, compositor: &mut Compositor) {
        let Some(rx) = &self.ui_faces else {
            return;
        };
        match rx.try_recv() {
            Ok(faces) => {
                self.ui_faces = None;
                self.place_ui_faces(compositor, faces);
                crate::boot_time::mark("ui faces");
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
            Err(std::sync::mpsc::TryRecvError::Disconnected) => self.ui_faces = None,
        }
    }

    fn place_ui_faces(&mut self, compositor: &mut Compositor, faces: UiFaces) {
        let mut cart = |f: CartFace| compositor.create_texture(f.w, f.h, &f.rgba);
        let link_badges = faces.link_badges.into_iter().map(&mut cart).collect();
        let sockets = faces.sockets.into_iter().map(&mut cart).collect();
        let chips = faces.chips.into_iter().map(&mut cart).collect();
        let blank = cart(faces.blank_chip);
        let shadow = cart(faces.chip_shadow);
        let power_switch = ShellColour::FINISHES.map(|colour|slot_ui::power_switch_faces_for(colour).map(|f|compositor.create_texture(f.w,f.h,&f.rgba)));
        let toasts=faces.toasts.into_iter().map(|f|compositor.create_ui_texture(f.w,f.h,&f.rgba)).collect();
        let mut up = |f: UndoFace| (compositor.create_ui_texture(f.w, f.h, &f.rgba), f.w, f.h);
        let lines = faces.shutdown.into_iter().map(&mut up).collect();
        let repair = faces.repair.into_iter().map(&mut up).collect();
        let reset = faces.reset.into_iter().map(&mut up).collect();
        let delete = faces.delete.into_iter().map(&mut up).collect();
        let delete_shot = faces.delete_shot.into_iter().map(&mut up).collect();
        let labels = faces
            .quick_labels
            .into_iter()
            .map(|l| l.map(&mut up))
            .collect();
        let headings:Vec<_> = faces.quick_headings.into_iter().map(|(r, f)| (r, up(f))).collect();
        let pointer = up(faces.quick_pointer);
        let values = faces
            .quick_values
            .into_iter()
            .map(|v| v.map(&mut up))
            .collect();
        let toggles = faces.quick_toggles.map(|pair| pair.map(&mut up));
        let carets = faces.quick_carets.map(&mut up);
        let descriptions = faces.descriptions.map(&mut up);
        let mut pack_legend = |faces: [UndoFace; 8]| {
            faces.map(|f| {
                let (tex, w, _) = up(f);
                (tex, w)
            })
        };
        let legend = pack_legend(faces.quick_legend);
        let legend_light = pack_legend(faces.quick_legend_light);
        let core_legend = faces
            .core_legend
            .into_iter()
            .map(|f| {
                let (tex, w, _) = up(f);
                (tex, w)
            })
            .collect();
        let roles = faces.link_roles.into_iter().map(&mut up).collect();
        let linked = up(faces.linked);
        let mut pack = |faces: Vec<UndoFace>| -> Vec<(TexId, u32)> {
            faces
                .into_iter()
                .map(|f| {
                    let (tex, w, _) = up(f);
                    (tex, w)
                })
                .collect()
        };
        let link_legend = pack(faces.link_legend);
        let link_legend_light = pack(faces.link_legend_light);
        let steps = faces.link_steps.into_iter().map(&mut up).collect();
        let fails = faces.link_fails.into_iter().map(&mut up).collect();
        if let Some(look) = &mut self.look {
            look.legend = [link_legend.clone(), link_legend_light];
            look.applied = None;
        }
        for (_, (tex,_,_)) in &headings {compositor.mark_backdrop_texture(*tex,2);}
        for legends in [&legend,&legend_light] {for (i,(tex,_)) in legends.iter().enumerate(){compositor.mark_hint_texture(*tex,if matches!(i,0|3|7){0}else{1});}}
        let app = self.session.app_mut();
        app.set_link_badge_faces(link_badges);
        app.set_shutdown_faces(lines);
        app.set_shell_switch_faces(power_switch);
        app.set_repair_faces(repair);
        app.set_reset_faces(reset);
        app.set_delete_faces(delete);
        app.set_delete_shot_faces(delete_shot);
        app.set_quick_menu_faces(QuickMenuFaces {
            headings,
            labels,
            pointer,
            values,
            toggles,
            carets,
            legend,
            legend_light,
            descriptions,
        });
        app.set_core_part_faces(sockets, chips, blank, shadow);
        app.set_core_legend_faces(core_legend);
        app.set_link_menu_faces(roles);
        app.set_link_linked_face(linked);
        app.set_link_legend_faces(link_legend);
        app.set_link_step_faces(steps);
        app.set_link_fail_faces(fails);
        app.set_toast_faces(toasts);
    }

    pub fn upload_bezel(&mut self, compositor: &mut Compositor, panel: (u32, u32)) {
        self.session.app_mut().set_panel(panel);
        if !slot_gfx::framed(panel) {
            return;
        }
        let Some(path) = self
            .session
            .app()
            .root()
            .and_then(|root| crate::bezel::pick(root, panel))
        else {
            return;
        };
        if let Some(rgba) = bezel_face(&path, panel.0, panel.1) {
            let tex = compositor.create_texture(panel.0, panel.1, &rgba);
            self.session.app_mut().set_sp_strip(Some(tex));
            eprintln!("advance: bezel {}", path.display());
        }
    }

    pub fn enable_boot_intro(&mut self, compositor: &mut Compositor) {
        if self.boot_intro_requested {
            return;
        }
        self.boot_intro_requested = true;
        // Avoid decoding/uploading the mark when motion is disabled, input has
        // already dismissed the intro, or a game is resuming automatically.
        if !self.session.app().boot_animation_enabled()
            || self.boot_intro_cancelled
            || self.session.app().wallpaper() == slot_store::WallpaperPick::Static
            || !matches!(self.session.app().phase(), crate::app::Phase::Shelf)
        {
            return;
        }
        self.boot_intro =
            crate::boot_motion::BootMotion::upload(compositor).map(|brand| (brand, None));
    }

    pub fn render(&mut self, compositor: &mut Compositor, window: (u32, u32)) {
        self.session.app_mut().set_panel(window);
        compositor.fit(window);
        if let Some((mut brand,started))=self.boot_intro.take() {
            let elapsed=started.map_or(0,|start|start.elapsed().as_millis()as u64);
            if !self.boot_intro_cancelled && elapsed<crate::boot_motion::BOOT_MS
                && matches!(self.session.app().phase(),crate::app::Phase::Shelf) {
                self.compose_boot_frame(compositor,&mut brand,elapsed);
                // First-frame texture setup can be expensive on the handheld.
                // Start motion only after the static firmware frame is built.
                self.boot_intro=Some((brand,Some(started.unwrap_or_else(Instant::now))));
            } else {brand.release(compositor);self.compose(compositor);}
        } else {self.compose(compositor);}
        compositor.end_frame(window);
    }

    fn grab_link_shot(&mut self, compositor: &mut Compositor) {
        let open = self.session.app().game_menu_open();
        if !open {
            if self.link_shot_shown {
                self.link_shot_shown = false;
                self.session.app_mut().set_link_shot(None);
            }
            return;
        }
        if self.link_shot_shown {
            return;
        }
        let (w, h) = compositor.frame_size();
        if w == 0 || h == 0 {
            return;
        }
        let rgba = compositor.read_frame();
        if rgba.len() < (w * h * 4) as usize {
            return;
        }
        let tex = match self.link_shot {
            Some(id) if self.link_shot_size == (w, h) => {
                compositor.update_texture(id, w, h, &rgba);
                id
            }
            _ => {
                let id = compositor.create_texture_nearest(w, h, &rgba);
                self.link_shot = Some(id);
                self.link_shot_size = (w, h);
                id
            }
        };
        self.session.app_mut().set_link_shot(Some(tex));
        self.link_shot_shown = true;
    }

    pub fn compose(&mut self, compositor: &mut Compositor) {
        self.compose_scene(compositor,None);
    }

    pub fn compose_boot_frame(&mut self,compositor:&mut Compositor,motion:&mut crate::boot_motion::BootMotion,ms:u64) {
        motion.prepare(compositor,self.session.app().canvas());
        self.compose_scene(compositor,Some((&*motion,ms)));
    }

    fn compose_scene(&mut self,compositor:&mut Compositor,intro:Option<(&crate::boot_motion::BootMotion,u64)>) {
        let light = self.session.app().light();
        compositor.set_light_ui(light);
        if self.mute_icon_key != Some(light) {
            let face = |ink| {
                let f = slot_ui::status_icon_face(Icon::VolumeMuted, ink);
                UndoFace {
                    rgba: f.rgba,
                    w: f.w,
                    h: f.h,
                }
            };
            upload(compositor, &mut self.mute_icon, face(HUD_INK));
            upload(compositor, &mut self.hud_mute_icon, face(HUD_INK));
            self.mute_icon_key = Some(light);
        }
        self.session.app_mut().mute_indicator = self.mute_icon;
        self.session.app_mut().hud_mute_indicator = self.hud_mute_icon;
        let connecting = self.session.app().network.as_ref().is_some_and(|m| m.wifi_connecting());
        if connecting && self.wifi_connecting_icon.is_none() {
            upload(compositor, &mut self.wifi_connecting_icon, slot_ui::wifi_connecting_face(HUD_INK));
            upload(compositor, &mut self.hud_wifi_connecting_icon, slot_ui::wifi_connecting_face(HUD_INK));
        }
        self.session.app_mut().wifi_connecting_indicator = if connecting { self.wifi_connecting_icon } else { None };
        self.session.app_mut().hud_wifi_connecting_indicator = if connecting { self.hud_wifi_connecting_icon } else { None };
        let wifi_connected = self.session.app().network.as_ref().is_some_and(|m|m.wifi_connected());
        // switched on but not connected (nor connecting) still shows, dimmed: it drains the battery
        let wifi_idle = !wifi_connected && !connecting
            && self.session.app().network.as_ref().is_some_and(|m|m.wifi_switched_on());
        self.session.app_mut().wifi_idle = wifi_idle;
        if wifi_connected || wifi_idle {
            if self.wifi_icon.is_none() {
                upload(compositor,&mut self.wifi_icon,slot_ui::wifi_signal_face(3,HUD_INK));
                upload(compositor,&mut self.hud_wifi_icon,slot_ui::wifi_signal_face(3,HUD_INK));
            }
            self.session.app_mut().wifi_indicator=self.wifi_icon;
            self.session.app_mut().hud_wifi_indicator=self.hud_wifi_icon;
        } else {
            self.session.app_mut().wifi_indicator=None;
            self.session.app_mut().hud_wifi_indicator=None;
        }
        // a sync can only move with Wi-Fi connected: offline, pending work is no activity to show
        if self.session.app().network.as_ref().is_some_and(|m| m.achievements_busy() && m.wifi_connected()) {
            if self.ra_sync_icon.is_none() {
                let f = slot_ui::achievement_badge_face(HUD_INK);
                upload(compositor, &mut self.ra_sync_icon, UndoFace {rgba:f.rgba,w:f.w,h:f.h});
            }
            self.session.app_mut().ra_sync_indicator = self.ra_sync_icon;
        } else { self.session.app_mut().ra_sync_indicator = None; }
        if self.session.app_mut().bluetooth_radio_on() {
            if self.radio_icon.is_none() {
                let f = slot_ui::status_icon_face(Icon::Bluetooth, HUD_INK);
                upload(compositor, &mut self.radio_icon, UndoFace {rgba:f.rgba,w:f.w,h:f.h});
            }
            self.session.app_mut().radio_indicator = self.radio_icon;
        } else { self.session.app_mut().radio_indicator = None; }
        if self.session.app().controllers_connected() && self.pad_icon.is_none() {
            let f = slot_ui::status_icon_face(Icon::Gamepad, HUD_INK);
            upload(compositor, &mut self.pad_icon, UndoFace {rgba:f.rgba,w:f.w,h:f.h});
        }
        self.session.app_mut().pad_indicator = self.pad_icon;
        let bluetooth = self.session.app().bluetooth_active();
        let usb = self.session.app().usb_audio_active();
        let kind = if usb {
            2
        } else if bluetooth {
            1
        } else {
            0
        };
        if usb || bluetooth || self.session.app().wired_audio_active() {
            let light = self.session.app().light();
            if self.audio_icon_key != Some((kind, light)) {
                // the rune says Bluetooth is on (its own icon); any headphones, Bluetooth ones too,
                // show as headphones where the sound goes
                let face = |ink| {
                    let f = slot_ui::status_icon_face(slot_ui::Icon::Headphones, ink);
                    slot_ui::UndoFace {
                        rgba: f.rgba,
                        w: f.w,
                        h: f.h,
                    }
                };
                upload(
                    compositor,
                    &mut self.audio_icon,
                    face(HUD_INK),
                );
                upload(compositor, &mut self.hud_audio_icon, face(slot_ui::HUD_INK));
                self.audio_icon_key = Some((kind, light));
            }
            self.session.app_mut().audio_indicator = self.audio_icon;
            self.session.app_mut().hud_audio_indicator = self.hud_audio_icon;
        } else {
            self.session.app_mut().audio_indicator = None;
            self.session.app_mut().hud_audio_indicator = None;
        }

        let sound_busy = self
            .session
            .app()
            .bluetooth
            .as_ref()
            .is_some_and(|m| m.show_progress());
        let network_busy=self.session.app().network.as_ref().is_some_and(|m|m.show_progress());
        if let Some(frames)=self.spinner_frames.as_ref().and_then(|rx|rx.try_recv().ok()) {
            self.bluetooth_spinner=frames.into_iter().map(|face|upload(compositor,&mut None,face)).collect();
            self.spinner_frames=None;
        }
        let progress = if sound_busy || network_busy {
            self.bluetooth_spinner
                .get((self.start.elapsed().as_millis() / slot_ui::LOADING_FRAME_MS % slot_ui::LOADING_FRAMES as u128) as usize)
                .copied()
        } else {
            None
        };
        let sound_footer_ink = slot_ui::footer_ink(self.session.app().light());
        let sound_canvas = self.session.app().canvas();
        let mut chrome_updates=vec![];
        if let Some(menu) = &mut self.session.app_mut().bluetooth {
            if self.bluetooth_page != Some(menu.page_key()) {
                std::mem::swap(&mut self.bluetooth_tex, &mut self.bluetooth_old_tex);
                self.bluetooth_page=Some(menu.page_key()); menu.face=None;
            }
            menu.progress_face = if sound_busy {progress}else{None};
            let lines = menu.lines();
            if lines != self.bluetooth_lines || menu.face.is_none() {
                let face=crate::bluetooth::screen_face_without_switches(&lines,sound_footer_ink,sound_canvas);
                menu.face=Some(upload_menu_face(compositor,&mut self.bluetooth_tex,&mut self.menu_chrome_cache,face,&mut chrome_updates));
                self.bluetooth_lines = lines;
            }
        }

        compositor.set_blue_light(self.session.app().blue_light());
        compositor.set_picture(self.session.app().picture_rect());
        compositor.set_game_destination(self.session.app().game_destination());
        compositor.set_screen_effect(match self.session.app().screen_shader() {
            slot_store::Shader::Off => ScreenEffect::None,
            slot_store::Shader::Lcd3x => ScreenEffect::Lcd3x,
            slot_store::Shader::Grid => ScreenEffect::Grid,
            slot_store::Shader::Dot => ScreenEffect::Dot,
            slot_store::Shader::Simpletex => ScreenEffect::Simpletex,
        });
        compositor.set_shake(self.session.app().screen_shake());
        compositor.set_screen_power(self.session.app().screen_power());
        compositor.set_screen_footer(self.session.app().screen_footer());
        compositor.set_game_source_rect(self.session.app().source_rect());
        self.grab_link_shot(compositor);
        compositor.begin_frame();
        if self.draw_rebuild(compositor,intro.is_some_and(|(_,ms)|ms>0)) {
            return;
        }
        if let Some([r, g, b]) = self.session.app().blank_panel() {
            let px = (slot_gfx::SRC_W * slot_gfx::SRC_H) as usize;
            compositor.upload_game(&[b, g, r, 0xff].repeat(px));
        } else if let Some(frame) = self.session.frame() {
            compositor.upload_game(&frame);
            crate::latency::picture(&frame);
            crate::latency::taken();
        }
        self.cart_faces.sync(self.session.app_mut(), compositor);
        let network_light=self.session.app().light();
        if let Some(menu)=self.session.app_mut().studio.as_mut() {
            if self.studio_page!=Some(menu.page_key()) {
                std::mem::swap(&mut self.studio_tex,&mut self.studio_old_tex);self.studio_page=Some(menu.page_key());menu.face=None;
            }
            if let Some(face) = menu.take_gallery_pixels() {
                menu.gallery_tex=Some(upload_rgba(compositor,&mut self.studio_gallery_tex,face.w,face.h,&face.rgba));
            }
            if let Some(face)=menu.take_cart_pixels() {
                menu.cart_face=Some(upload_rgba(compositor,&mut self.studio_cart_tex,face.w,face.h,&face.rgba));
            }
            if menu.face.is_none() {menu.face=Some(upload_menu_face(compositor,&mut self.studio_tex,&mut self.menu_chrome_cache,menu.screen_face(sound_canvas),&mut chrome_updates));
                let face=menu.artwork_face(sound_canvas);menu.art_face=Some(upload_rgba(compositor,&mut self.studio_art_tex,face.w,face.h,&face.rgba));}
        }
        if let Some(menu) = self.session.app_mut().network.as_mut().filter(|m|m.visible) {
            if self.network_page != Some(menu.page_key()) {
                std::mem::swap(&mut self.network_tex,&mut self.network_old_tex);
                self.network_page=Some(menu.page_key()); menu.face=None;
            }
            menu.progress_face=if network_busy {progress}else{None};
            if menu.face.is_none() { menu.face=Some(upload_menu_face(compositor,&mut self.network_tex,&mut self.menu_chrome_cache,menu.screen_face_on(sound_canvas,network_light),&mut chrome_updates)); }
        }
        if let Some(menu) = &mut self.session.app_mut().display_schedule {
            if self.schedule_page != Some(menu.page_key()) {
                std::mem::swap(&mut self.schedule_tex,&mut self.schedule_old_tex);
                self.schedule_page=Some(menu.page_key()); menu.face=None;
            }
            if menu.face.is_none() { menu.face = Some(upload_menu_face(compositor,&mut self.schedule_tex,&mut self.menu_chrome_cache,menu.screen_face_animated_on(sound_canvas),&mut chrome_updates)); }
        }
        if let Some(menu) = &mut self.session.app_mut().kid_menu {
            if self.kid_page != Some(menu.page_key()) {
                std::mem::swap(&mut self.kid_tex,&mut self.kid_old_tex);
                self.kid_page=Some(menu.page_key()); menu.face=None;
            }
            let lines = menu.lines();
            if lines != self.kid_lines || menu.face.is_none() {
                menu.face = Some(upload_menu_face(compositor,&mut self.kid_tex,&mut self.menu_chrome_cache,menu.screen_face_animated_on(sound_canvas),&mut chrome_updates));
                self.kid_lines = lines;
            }
        }
        for (tex,title,hints) in chrome_updates {self.session.app_mut().set_custom_chrome(tex,title,hints);}
        self.session.app_mut().note_custom_menu_face();
        sync_wallpaper(self.session.app_mut(), compositor, &mut self.wallpaper);
        let app=self.session.app();
        let header=if !app.light() && self.wallpaper.image.is_some() && app.seated_cart().is_none() {self.wallpaper.header_light}else{[app.light();3]};
        let footer=if !app.light() && self.wallpaper.image.is_some() && app.seated_cart().is_none() {self.wallpaper.footer_light}else{[app.light();2]};
        self.session.app_mut().set_footer_contrast(footer);
        compositor.set_backdrop_light(header);
        compositor.set_hint_light(footer);
        for tex in [self.mute_icon,self.audio_icon,self.wifi_icon,self.wifi_connecting_icon,self.radio_icon,self.pad_icon,self.ra_sync_icon].into_iter().flatten(){compositor.mark_backdrop_texture(tex,1);}
        sync_clock(self.session.app_mut(), compositor, &mut self.clocks,header);
        sync_binding_faces(self.session.app_mut(), compositor);
        sync_about(self.session.app_mut(), compositor, &mut self.about);
        sync_quick_clock(self.session.app_mut(), compositor, &mut self.quick_clock);
        sync_quick_palette(self.session.app_mut(), compositor, &mut self.quick_palette);
        sync_game_bezel(self.session.app_mut(), compositor, &mut self.game_bezel);
        compositor.set_game_bezel(self.session.app().shown_game_bezel());
        compositor.set_sp_frame(self.session.app().sp_frame());
        sync_core_picker(
            self.session.app_mut(),
            compositor,
            &self.faces,
            &mut self.core_asked,
            &mut self.core_tex,
            &mut self.core_built,
        );
        if !self.link_art_done {
            if let Some(art) = self.link_art.take() {
                let mut up = |f: &slot_ui::CartFace| Sprite {
                    tex: compositor.create_texture(f.w, f.h, &f.rgba),
                    w: f.w,
                    h: f.h,
                };
                let ports = art.port_finishes.each_ref().map(&mut up);
                let port_dark = ports[0];
                if let Some(look) = &mut self.look {
                    look.port = ports.map(|p| Some(p.tex));
                    look.applied = None;
                }
                let sprites = LinkSprites {
                    port: port_dark,
                    plug_host: up(&art.plug_host),
                    plug_join: up(&art.plug_join),
                    adapter: up(&art.adapter),
                    arcs_right: [
                        up(&art.arcs_right[0]),
                        up(&art.arcs_right[1]),
                        up(&art.arcs_right[2]),
                    ],
                    arcs_left: [
                        up(&art.arcs_left[0]),
                        up(&art.arcs_left[1]),
                        up(&art.arcs_left[2]),
                    ],
                    clicks: up(&art.clicks),
                    arrow_left: up(&art.arrow_left),
                    arrow_right: up(&art.arrow_right),
                };
                self.session.app_mut().set_link_sprites(sprites);
                self.link_art_done = true;
            }
        }
        self.apply_look();
        sync_switcher(
            self.session.app_mut(),
            compositor,
            Faces {
                pool: &mut self.polaroid_texes,
                title: &mut self.title_tex,
                undo: &mut self.undo_tex,
            },
            &mut self.switcher,
        );
        let meter=self.session.app().kid_menu.as_ref().and_then(|m|m.remaining_meter()).map(|(s,b)|(s,b,light));
        if self.kid_meter_key!=meter {
            if let Some((seconds,budget,light))=meter {
                let face=slot_ui::kid_time_meter_on(seconds,budget,light);let size=(face.w,face.h);
                let tex=upload_rgba(compositor,&mut self.kid_meter_tex,face.w,face.h,&face.rgba);
                self.session.app_mut().set_kid_meter_face((tex,size.0,size.1));
            }
            self.kid_meter_key=meter;
        }
        let meter=self.session.app().network.as_ref().and_then(|m|m.floating_progress()).map(|(label,done,total,medal)|(label,done,total,medal,light));
        if self.network_meter_key!=meter {
            self.session.app_mut().network_meter_face=if let Some((label,done,total,medal,light))=&meter {
                let (text,fraction)=(format!("{label} {done}/{total}"),*done as f32/(*total).max(1)as f32);
                let face=if *medal {slot_ui::achievement_meter_face(&text,fraction,*light,400,40)}
                    else {slot_ui::filled_meter_face(&text,Some(Icon::Download),fraction,*light,400,40)};
                let tex=upload_rgba(compositor,&mut self.network_meter_tex,face.w,face.h,&face.rgba);Some((tex,face.w,face.h))
            }else{None};
            self.network_meter_key=meter;
        }
        let (kind,value,icon)=self.session.app().hud_meter_key();
        let meter_key=Some((kind,value,icon,light));
        if self.hud_meter_key!=meter_key {
            let max=if kind==slot_ui::HudKind::Brightness || kind==slot_ui::HudKind::BlueLight {9}else{100};
            let label=format!("{}%",(u32::from(value)*100+max/2)/max);
            let mut faces=vec![];
            for (i,fraction) in [0.0,1.0].into_iter().enumerate() {
                let face=slot_ui::filled_meter_face(&label,Some(icon),fraction,light,slot_ui::METER_W,slot_ui::METER_H);
                faces.push(upload_rgba(compositor,&mut self.hud_meter_tex[i],face.w,face.h,&face.rgba));
            }
            self.session.app_mut().set_hud_meter_faces([faces[0],faces[1]]);
            self.hud_meter_key=meter_key;
        }
        self.draws.clear();
        self.session.app().draw(&mut self.draws);
        let app=self.session.app();
        let (now,canvas)=(app.now(),app.canvas());
        let source=app.settings_notice();
        if source.is_some() {self.settings_notice.set_tone(app.settings_notice_tone());}
        self.settings_notice.observe(source,now);
        if let Some(message)=self.settings_notice.text() {
            let achievement = app.network.as_ref().and_then(|menu| menu.achievement_toast(message));
            let key=format!("{light}:{:?}:{message}:{:?}",self.settings_notice.tone(),
                achievement.as_ref().map(|(id, _, _, badge)| (*id, badge.is_some())));
            if key!=self.settings_notice_text {
                let face=if let Some((_, title, detail, badge)) = achievement {
                    slot_ui::achievement_notice_face(title, detail,
                        badge.map(|b| (b.rgba.as_slice(), b.width, b.height)), canvas, light)
                } else {slot_ui::settings_notice_face_toned_on(message,canvas,light,self.settings_notice.tone())};
                let (w,h)=(face.w,face.h);
                let tex=upload_rgba(compositor,&mut self.settings_notice_tex,face.w,face.h,&face.rgba);
                self.settings_notice_face=Some((tex,w,h));
                self.settings_notice_text=key;
            }
        }
        let notice_canvas=slot_ui::Canvas{h:canvas.h-44.0*app.kid_meter_presence(),..canvas};
        self.settings_notice.draw_on(notice_canvas,self.settings_notice_face,now,light,&mut self.draws);
        if let Some((motion,ms))=intro {app.compose_boot_intro(motion,ms,&mut self.draws);}
        compositor.draw_list(&self.draws);
        if let Some((w, h, rgba)) = compositor.take_capture() {
            self.session.app_mut().shot_taken(w, h, rgba);
        }
    }

    pub fn drive_emulator(&mut self) {
        self.session.set_driven(true);
    }

    pub fn frame_clock(&self) -> crate::pacing::FrameClock {
        self.session.frame_clock()
    }

    pub fn step_emulator(&self, timeout: Duration) -> bool {
        self.session.step_emulator(timeout)
    }

    pub fn rebuilding_labels(&self) -> bool {
        self.rebuild.is_some()
    }

    fn check_labels(
        root: &std::path::Path,
        carts: Vec<slot_store::Cart>,
    ) -> Option<std::sync::mpsc::Receiver<Vec<slot_store::Cart>>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let root = root.to_path_buf();
        std::thread::Builder::new()
            .name("advance-label-check".into())
            .spawn(move || {
                let _ = tx.send(label_cache::stale(&root, carts.iter()));
            })
            .ok()
            .map(|_| rx)
    }

    fn poll_label_check(&mut self) {
        let Some(rx) = &self.stale_check else {
            return;
        };
        let stale = match rx.try_recv() {
            Ok(stale) => stale,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Vec::new(),
        };
        self.stale_check = None;
        let Some(root) = self.session.app().root().map(|r| r.to_path_buf()) else {
            return;
        };
        if !stale.is_empty() {
            eprintln!("advance: label cache: {} new labels", stale.len());
            self.rebuild = Some(Rebuild::start(&root, stale));
        }
    }

    fn draw_rebuild(&mut self, compositor: &mut Compositor, boot_moving:bool) -> bool {
        self.poll_label_check();
        // Upload a ready batch on the static opening frame or after the intro.
        // Any input cancels the intro, so menus still become available at once.
        if !boot_moving {self.poll_ui_faces(compositor);}
        let Some(rebuild) = &mut self.rebuild else {
            return false;
        };
        if rebuild.stalled() && !rebuild.finished() {
            eprintln!(
                "advance: label cache: no label finished for a while, going on at {} / {}",
                rebuild.done(),
                rebuild.total()
            );
            self.rebuild = None;
            self.last = Instant::now();
            return false;
        }
        if rebuild.finished() {
            self.rebuild = None;
            self.last = Instant::now();
            return false;
        }
        let faces = &mut self.rebuild_faces;
        let title = *faces.title.get_or_insert_with(|| {
            let f = rebuild_title_face("Caching New Labels");
            (compositor.create_texture(f.w, f.h, &f.rgba), f.w, f.h)
        });
        let done = rebuild.done();
        if faces.shown != Some(done) {
            let f = rebuild_count_face(&format!("{done} / {}", rebuild.total()));
            faces.count_size = (f.w, f.h);
            upload(compositor, &mut faces.count, f);
            faces.shown = Some(done);
        }
        let screen = RebuildScreen {
            title: Some(title),
            count: faces
                .count
                .map(|tex| (tex, faces.count_size.0, faces.count_size.1)),
            fraction: done as f32 / rebuild.total().max(1) as f32,
        };
        self.draws.clear();
        screen.draw(self.session.app().canvas(), &mut self.draws);
        compositor.draw_list(&self.draws);
        true
    }

    pub fn advance(&mut self, input: &mut dyn InputSource) {
        let now = self.now();
        let events = input.poll(now);
        self.boot_intro_cancelled |= events
            .iter()
            .any(|event| matches!(event, slot_input::RawEvent::Down(_)));
        if self.rebuild.is_some() {
            return;
        }
        if self.boot_intro.is_none() || self.boot_intro_cancelled { self.session.app_mut().startup_network(); }
        self.session.feed(events, now);
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        self.session.update(dt);
    }

    /// An action from a gamepad's extra buttons.
    pub fn pad_action(&mut self, action: slot_input::Action) {
        self.session.pad_action(action);
    }

    /// The HDMI cable changed: saves the game and stops the sound, and says whether slot may
    /// now end to start again on the other output.
    pub fn leave_for_cable(&mut self) -> bool {
        if !self.session.app_mut().leave_for_cable() {
            return false;
        }
        self.session.prepare_poweroff();
        true
    }

    /// Whether a controller is connected and whether it pressed last.
    pub fn set_controllers(&mut self, connected: bool, pressed_last: bool) {
        self.session.app_mut().set_controllers(connected, pressed_last);
    }

    /// A screen size step from a controller's right stick.
    pub fn pad_picture(&mut self, larger: bool) {
        self.session.pad_picture(larger);
    }

    /// A controller's extra button seen by the button checker.
    pub fn test_extra(&mut self, name: &str, down: bool) {
        self.session.app_mut().test_extra(name, down);
    }

    /// Whether the handheld is in light sleep.
    pub fn dozing(&self) -> bool {
        self.session.is_dozing()
    }

    pub fn gallery_decodes(&self) -> usize {
        self.switcher.loader.as_ref().map_or(0, ShotLoader::decoded)
    }

    pub fn gallery_textures(&self) -> usize {
        self.switcher.thumbs.len() + self.switcher.spare.len()
    }

    #[cfg(test)]
    pub(crate) fn app_mut_for_review(&mut self)->&mut crate::app::App {self.session.app_mut()}
    pub fn app(&self) -> &crate::app::App {
        self.session.app()
    }

    pub fn set_left_stick(&mut self, present: bool) {
        self.session.app_mut().set_left_stick(present);
    }

    pub fn core_settling(&self) -> bool {
        self.session.core_settling()
    }

    pub fn advance_at(&mut self, input: &mut dyn InputSource, now: Millis, dt: f32) {
        let events = input.poll(now);
        self.boot_intro_cancelled |= events
            .iter()
            .any(|event| matches!(event, slot_input::RawEvent::Down(_)));
        if self.boot_intro.is_none() || self.boot_intro_cancelled { self.session.app_mut().startup_network(); }
        self.session.feed(events, now);
        self.session.update(dt);
    }

    fn now(&self) -> Millis {
        self.start.elapsed().as_millis() as Millis
    }

    pub fn powering_off(&self) -> bool {
        self.session.app().ready_to_power_off() && self.session.app().studio.as_ref().is_none_or(|m|!m.busy()) && self.session.app().network.as_ref().is_none_or(|m|m.flush_ready())
    }

    pub fn restarting(&self) -> bool {
        self.session.app().ready_to_restart() && self.session.app().studio.as_ref().is_none_or(|m|!m.busy()) && self.session.app().network.as_ref().is_none_or(|m|m.flush_ready())
    }

    pub fn restart(&mut self) {
        self.session.prepare_poweroff();
        self.session.app_mut().restart();
    }

    pub fn repairing(&self) -> bool {
        self.session.app().ready_to_repair()
    }

    pub fn repair(&mut self) {
        self.session.app_mut().repair();
    }

    pub fn poweroff(&mut self) {
        self.session.prepare_poweroff();
        self.session.app_mut().poweroff();
    }

    pub fn stop(&mut self) {
        self.session.app_mut().flush_resume();
        self.session.app_mut().settle_saves();
        self.session.app_mut().clear_loading_mark();
    }
}

fn link_legend_faces(ink: [u8; 3]) -> Vec<UndoFace> {
    link_button_legends(ink)
}

fn legend_faces(compositor: &mut Compositor, legend: &[(&str, &str)]) -> Vec<TexId> {
    legend
        .iter()
        .map(|(key, label)| {
            let f = hint_face(key, label);
            compositor.create_ui_texture(f.w, f.h, &f.rgba)
        })
        .collect()
}

struct UiFaces {
    link_badges: Vec<CartFace>,
    shutdown: Vec<UndoFace>,
    quick_headings: Vec<(QuickRow, UndoFace)>,
    quick_labels: Vec<[UndoFace; 2]>,
    quick_pointer: UndoFace,
    quick_values: Vec<[UndoFace; 2]>,
    quick_toggles: [[UndoFace; 2]; 2],
    quick_carets: [UndoFace; 2],
    quick_legend: [UndoFace; 8],
    quick_legend_light: [UndoFace; 8],
    descriptions: [UndoFace; 2],
    sockets: Vec<CartFace>,
    chips: Vec<CartFace>,
    blank_chip: CartFace,
    chip_shadow: CartFace,
    core_legend: Vec<UndoFace>,
    link_roles: Vec<UndoFace>,
    linked: UndoFace,
    link_legend: Vec<UndoFace>,
    link_legend_light: Vec<UndoFace>,
    link_steps: Vec<UndoFace>,
    link_fails: Vec<UndoFace>,
    toasts: Vec<CartFace>,
    repair: Vec<UndoFace>,
    reset: Vec<UndoFace>,
    delete: Vec<UndoFace>,
    delete_shot: Vec<UndoFace>,
}

impl UiFaces {
    fn build() -> Self {
        UiFaces {
            link_badges: LinkBadge::FACES
                .iter()
                .map(|b| {
                    let (badge, ink) = (
                        b.badge().expect("a face has a glyph"),
                        b.colour().expect("and a colour"),
                    );
                    badge_face(badge, HUD_ICON_PX, ink)
                })
                .collect(),
            shutdown: PowerChoice::ALL
                .iter()
                .map(|c| {
                    menu_face(match c {
                        PowerChoice::Restart => "Restarting",
                        PowerChoice::PowerOff => "Powering Down",
                        PowerChoice::Repair => "Repairing SD Card",
                    })
                })
                .collect(),
            quick_headings: QuickRow::ALL.into_iter().filter(|r| r.page()[0] == *r)
                .map(|r| (r, slot_ui::quick_heading_face(r.heading()))).collect(),
            quick_labels: QuickRow::ALL
                .iter()
                .map(|r| [false, true].map(|lit| quick_label_face(*r, lit)))
                .collect(),
            quick_pointer: quick_pointer_face(),
            quick_values: QuickValue::ALL
                .iter()
                .map(|v| [false, true].map(|lit| quick_value_face(&slot_ui::menu_sentence_case(v.settings_text()), lit)))
                .collect(),
            quick_toggles: [false, true].map(|on| [false, true].map(|lit| slot_ui::toggle_face(on, lit))),
            quick_carets: [false, true].map(quick_caret_face),
            quick_legend: quick_legend_faces(footer_ink(false)),
            quick_legend_light: quick_legend_faces(footer_ink(true)),
            descriptions: [
                quick_description_face(&["Supports single button and MENU+button."]),
                quick_description_face(&["Supports single button and two button chords."]),
            ],
            sockets: slot_store::Core::ALL
                .iter()
                .map(|c| socket_face(*c))
                .collect(),
            chips: slot_store::Core::ALL
                .iter()
                .map(|c| chip_face(Some(*c)))
                .collect(),
            blank_chip: chip_face(None),
            chip_shadow: chip_shadow_face(),
            core_legend: core_button_legends(),
            link_roles: LinkRow::ALL.iter().map(|r| menu_face(r.text())).collect(),
            linked: menu_face("Linked"),
            link_legend: link_legend_faces(footer_ink(false)),
            link_legend_light: link_legend_faces(footer_ink(true)),
            link_steps: LinkStep::ALL.iter().map(|s| menu_face(s.line())).collect(),
            link_fails: LinkFail::SHOWN
                .iter()
                .map(|f| menu_face(f.line()))
                .collect(),
            toasts: Toast::all().into_iter().map(toast_face).collect(),
            repair: {
                let [not_now, repair] = repair_legends(footer_ink(false));
                vec![
                    menu_face("Repair the SD card?"),
                    menu_detail_face("slot restarts when it is done."),
                    not_now,
                    repair,
                ]
            },
            delete: {
                let [keep, delete] = delete_legends(footer_ink(false));
                vec![
                    menu_face("Delete this save state?"),
                    menu_detail_face("It cannot be brought back."),
                    keep,
                    delete,
                ]
            },
            delete_shot: {
                let [keep, delete] = delete_legends(footer_ink(false));
                vec![
                    menu_face("Delete this screenshot?"),
                    menu_detail_face("It cannot be brought back."),
                    keep,
                    delete,
                ]
            },
            reset: {
                let [cancel, reset] = prompt_legends(footer_ink(false), "Cancel", "Reset");
                vec![
                    menu_face("Reset all controls?"),
                    menu_detail_face("Every button goes back to its default."),
                    menu_face("Reset all shortcuts?"),
                    menu_detail_face("Every shortcut goes back to its default."),
                    menu_face("Reset all shelf keys?"),
                    menu_detail_face("Every shelf key goes back to its default."),
                    cancel,
                    reset,
                ]
            },
        }
    }
}

struct Faces<'a> {
    pool: &'a mut Vec<TexId>,
    title: &'a mut Option<TexId>,
    undo: &'a mut Option<TexId>,
}

fn sync_switcher(app: &mut App, compositor: &mut Compositor, texes: Faces, state: &mut Switcher) {
    if !matches!(app.phase(), Phase::Polaroids { .. }) {
        if state.open {
            close_gallery(app, state);
        }
        state.open = false;
        return;
    }
    if !state.open {
        state.open = true;
        state.titled = None;
        let faces: Vec<_> = app.polaroid_entries().iter().map(photo_face).collect();
        let ids = faces
            .iter()
            .enumerate()
            .map(|(i, f)| match texes.pool.get(i) {
                Some(id) => {
                    compositor.update_texture(*id, f.w, f.h, &f.rgba);
                    *id
                }
                None => {
                    let id = compositor.create_texture_nearest(f.w, f.h, &f.rgba);
                    texes.pool.push(id);
                    id
                }
            })
            .collect();
        app.set_polaroid_faces(ids);

        let label = app
            .undo_label()
            .map(|l| upload(compositor, texes.undo, hint_face("X", l)));
        app.set_undo_face(label);
    }
    let title=app.polaroid_title(&format_stamp(app.wall_secs()));
    if state.titled.as_deref()!=Some(title.as_str()) {
        state.titled=Some(title.clone());let face=title_face(&title);
        let id=upload(compositor,texes.title,face);app.set_polaroid_title_face(id);
    }
    sync_gallery(app, compositor, state);
}

fn close_gallery(app: &mut App, state: &mut Switcher) {
    if let Some(loader) = &mut state.loader {
        loader.cancel();
    }
    for (path, id) in state.thumbs.drain() {
        app.set_shot_thumb(&path, None);
        state.spare.push(id);
    }
    state.window.clear();
    state.full_wanted = None;
    state.full_pending = None;
    state.full_asked = None;
    state.first_window = None;
    state.counted = None;
    state.prompted = None;
}

fn sync_gallery(app: &mut App, compositor: &mut Compositor, state: &mut Switcher) {
    if app.shot_viewer().is_none() {
        if !state.window.is_empty() || !state.thumbs.is_empty() {
            close_gallery(app, state);
        }
        return;
    }
    if app.shot_opens() != state.opened {
        close_gallery(app, state);
        state.opened = app.shot_opens();
        state.loader.get_or_insert_with(ShotLoader::spawn).cancel();
        state.first_window = Some(std::time::Instant::now());
    }
    let Some(loader) = &mut state.loader else {
        return;
    };
    let canvas = app.canvas();
    let Some(v) = app.shot_viewer() else {
        return;
    };
    let count = v.count_text();
    let has_face = v.has_face();
    let window: Vec<std::path::PathBuf> = v
        .thumb_order(canvas)
        .into_iter()
        .map(|i| v.entries[i].path.clone())
        .collect();
    if window != state.window {
        let gone: Vec<_> = state
            .thumbs
            .keys()
            .filter(|p| !window.contains(p))
            .cloned()
            .collect();
        for path in gone {
            if let Some(id) = state.thumbs.remove(&path) {
                state.spare.push(id);
            }
            app.set_shot_thumb(&path, None);
        }
        let wanted = window
            .iter()
            .filter(|p| !state.thumbs.contains_key(*p))
            .cloned()
            .collect();
        let (cw, ch) = slot_ui::grid_cell(canvas);
        loader.queue_thumbs(wanted, cw.floor() as u32, ch.floor() as u32);
        state.window = window;
    }
    if state.counted.as_deref() != Some(count.as_str()) {
        let face = slot_ui::word_face(&count);
        let w=face.w;let id=upload(compositor,&mut state.count,face);
        app.set_shot_count_face(Some((id,w)));
        state.counted = Some(count);
    }
    let prompted = app.delete_shot_lines();
    if prompted != state.prompted {
        if let Some((title, detail)) = &prompted {
            let t = menu_face(title);
            let d = menu_detail_face(detail);
            let tid = upload_rgba(compositor, &mut state.prompt_title, t.w, t.h, &t.rgba);
            let did = upload_rgba(compositor, &mut state.prompt_detail, d.w, d.h, &d.rgba);
            app.set_delete_shot_text((tid, t.w, t.h), (did, d.w, d.h));
        }
        state.prompted = prompted;
    }
    let want = app.shot_wants_full().map(std::path::Path::to_path_buf);
    if want != state.full_wanted {
        state.full_wanted = want.clone();
        state.full_pending = None;
    }
    if let Some(path) = want.filter(|p| !has_face && state.full_pending.as_ref() != Some(p)) {
        loader.full(path.clone());
        state.full_pending = Some(path);
        state.full_asked = Some(std::time::Instant::now());
    }
    for l in loader.poll() {
        match l.want {
            Want::Thumb
                if state.window.contains(&l.path) && !state.thumbs.contains_key(&l.path) =>
            {
                let id = match state.spare.pop() {
                    Some(id) => {
                        compositor.update_texture(id, l.w, l.h, &l.rgba);
                        id
                    }
                    None => compositor.create_texture_nearest(l.w, l.h, &l.rgba),
                };
                state.thumbs.insert(l.path.clone(), id);
                app.set_shot_thumb(&l.path, Some((id, l.w, l.h)));
                if state.thumbs.len() == state.window.len() {
                    if let Some(at) = state.first_window.take() {
                        eprintln!(
                            "advance: gallery: first {} thumbs in {} ms",
                            state.thumbs.len(),
                            at.elapsed().as_millis()
                        );
                    }
                }
            }
            Want::Full if state.full_wanted.as_ref() == Some(&l.path) => {
                let id = match state.shot {
                    Some(id) => {
                        compositor.update_texture(id, l.w, l.h, &l.rgba);
                        id
                    }
                    None => {
                        let id = compositor.create_texture_nearest(l.w, l.h, &l.rgba);
                        state.shot = Some(id);
                        id
                    }
                };
                app.set_shot_face(Some((id, l.w, l.h)));
                state.full_pending = None;
                if let Some(at) = state.full_asked.take() {
                    eprintln!(
                        "advance: gallery: full shot in {} ms",
                        at.elapsed().as_millis()
                    );
                }
            }
            _ => {}
        }
    }
}

fn sync_binding_faces(app: &mut App, compositor: &mut Compositor) {
    if app.quick_menu().is_none() && app.in_game_menu().is_none() {
        return;
    }
    for text in app.binding_texts() {
        if app.has_binding_face(&text) {
            continue;
        }
        let faces = [false, true].map(|lit| {
            let f = match text.strip_prefix(crate::app::CLASH_MARK) {
                Some(bare) => slot_ui::quick_binding_face(bare, lit,true),
                None => slot_ui::quick_binding_face(&text, lit,false),
            };
            (compositor.create_ui_texture(f.w, f.h, &f.rgba), f.w, f.h)
        });
        app.add_binding_face(text, faces);
    }
}

fn sync_clock(app: &mut App, compositor: &mut Compositor, clocks: &mut Clocks,header:[bool;3]) {
    let ink = app.status_ink();
    if clocks.ink != ink {
        clocks.ink = ink;
        clocks.shown.clear();
        clocks.battery.clear();
    }
    let picked = app.picker().map(|p| format!("{}:{}:{}",app.canvas().w,p.offset_only(),p.text()));
    if picked != clocks.picked {
        clocks.picked = picked;
        if let (Some(face), Some(hint)) = (app.picker().map(|p| p.face_on(app.canvas())), clocks.hint) {
            let line = upload(compositor, &mut clocks.line, face);
            app.set_clock_faces(line, hint);
        }
    }
    let shown = slot_ui::clock_text(app.wall_secs(),app.clock_12h());
    if shown != clocks.shown {
        let face = slot_ui::status_word_face(&shown, clocks.ink);
        clocks.shown = shown;
        let w = face.w;
        let id = upload(compositor, &mut clocks.shelf, face);
        compositor.mark_backdrop_texture(id,0);
        app.set_shelf_clock_face(id, w);
    }
    let platform_shown = app.slot_text().unwrap_or_default();
    if platform_shown != clocks.platform {
        clocks.platform = platform_shown.clone();
        if platform_shown.is_empty() {
            app.clear_shelf_platform();
        } else {
            let face = slot_ui::carousel_name_face(&platform_shown,platform_shown.chars().count()==1);
            let (w,h) = (face.w,face.h);
            let id = upload(compositor, &mut clocks.platform_tex, face);
            app.set_shelf_name_face(id, w,h);
        }
    }
    let title_shown = app.title_text().unwrap_or_default();
    if title_shown != clocks.title {
        clocks.title = title_shown.clone();
        if title_shown.is_empty() {
            app.clear_shelf_title();
        } else {
            let face = slot_ui::title_line_face(&title_shown);
            let w = face.w;
            let id = upload(compositor, &mut clocks.title_tex, face);
            app.set_shelf_title_face(id, w);
        }
    }
    let battery_shown = app
        .battery()
        .map(|b| format!("{}:{:?}:{}", b.percent,b.charge,header[1]))
        .unwrap_or_default();
    if battery_shown != clocks.battery {
        clocks.battery = battery_shown.clone();
        if !battery_shown.is_empty() {
            let face = slot_ui::status_battery_face_on(app.battery().unwrap(),header[1]);
            let w = face.w;
            let id = upload_rgba(compositor, &mut clocks.battery_tex, face.w,face.h,&face.rgba);
            app.set_battery_percent_face(id, w);
        }
    }
}

/// The TV bezel chosen for the game playing, read once per choice at the TV framebuffer's size,
/// and where the game's picture is, left uncovered.
fn sync_tv_bezel(app: &App, compositor: &mut Compositor, state: &mut BezelSync) {
    let wanted = app
        .tv_bezel()
        .zip(compositor.surface())
        .map(|(name, size)| (app.playing_platform(), name, size));
    if state.tv != wanted {
        let image = wanted.as_ref().and_then(|(platform, name, (w, h))| {
            let path = app
                .root()?
                .join(crate::bezel::TV_BEZELS)
                .join(platform.dir_name())
                .join(name);
            let rgba = slot_ui::bezel_face(&path, *w, *h);
            if rgba.is_none() {
                eprintln!("advance: tv bezel: could not read {}", path.display());
            }
            rgba.map(|rgba| (*w, *h, rgba))
        });
        compositor.set_tv_bezel(image.as_ref().map(|(w, h, rgba)| (*w, *h, rgba.as_slice())));
        state.tv = wanted;
    }
    compositor.set_tv_picture(app.tv_picture());
}

fn sync_game_bezel(app: &mut App, compositor: &mut Compositor, state: &mut BezelSync) {
    let platform = app.playing_platform();
    let pick = app.resolved_bezel(platform);
    let (w, h) = app.game_bezel_size();
    let shown = (platform, pick, (w, h));
    if state.image.as_ref() != Some(&shown) {
        let rgba = match &shown.1 {
            BezelPick::None | BezelPick::Ags102 => None,
            BezelPick::Default => default_game_bezel_face(platform == Console::Gbc, w, h),
            // on a TV, a file is the TV's bezel, drawn by the compositor around the canvas
            BezelPick::File(_) if app.on_tv() => None,
            BezelPick::File(name) => app
                .root()
                .map(|root| {
                    root.join(crate::bezel::GAME_BEZELS)
                        .join(platform.dir_name())
                        .join(name)
                })
                .and_then(|path| game_bezel_face(&path, w, h)),
        };
        let tex = rgba.map(|rgba| match state.tex {
            Some(id) => {
                compositor.update_texture(id, w, h, &rgba);
                id
            }
            None => {
                let id = compositor.create_texture(w, h, &rgba);
                state.tex = Some(id);
                id
            }
        });
        app.set_game_bezel(tex);
        state.image = Some(shown);
    }
    sync_tv_bezel(app, compositor, state);
    if app.quick_menu().is_none() && app.in_game_menu().is_none() {
        return;
    }
    for (at, platform) in [Console::Gba, Console::Gb, Console::Gbc]
        .into_iter()
        .enumerate()
    {
        let label = app.resolved_bezel(platform).label();
        if state.labels[at] == label {
            continue;
        }
        let (dim, lit) = (
            quick_value_face(&label, false),
            quick_value_face(&label, true),
        );
        let (dim_size, lit_size) = ((dim.w, dim.h), (lit.w, lit.h));
        let dim = upload(compositor, &mut state.faces[at].0, dim);
        let lit = upload(compositor, &mut state.faces[at].1, lit);
        app.set_quick_bezel_faces(
            platform,
            (dim, dim_size.0, dim_size.1),
            (lit, lit_size.0, lit_size.1),
        );
        state.labels[at] = label;
    }
}

fn sync_wallpaper(app: &mut App, compositor: &mut Compositor, state: &mut WallpaperSync) {
    let (w, h) = app.wallpaper_size();
    let shown = app.shown_wallpaper().map(|name| (name, (w, h)));
    if state.image != shown {
        state.image = shown.clone();
        if let Some((name, _)) = &shown {
            if let Some(rgba) = app
                .root()
                .map(|root| root.join("Wallpapers").join(name))
                .and_then(|path| wallpaper_face(&path, w, h))
            {
                state.header_light=slot_gfx::ui_palette::header_contrast(&rgba,w,h);
                let top=378.min(h);let bottom=422.min(h);
                let footer=slot_gfx::ui_palette::header_contrast(&rgba[(top*w*4)as usize..(bottom*w*4)as usize],w,bottom-top);
                state.footer_light=[footer[0],footer[1]];
                let id = match state.tex {
                    Some(id) => {
                        compositor.update_background_texture(id, w, h, &rgba);
                        id
                    }
                    None => {
                        let id = compositor.create_background_texture(w, h, &rgba);
                        state.tex = Some(id);
                        id
                    }
                };
                app.set_wallpaper(id);
            }
        }
    }
    if app.quick_menu().is_none() {
        return;
    }
    let label = app.resolved_wallpaper().label();
    if state.label == label {
        return;
    }
    let (dim, lit) = (
        quick_value_face(&label, false),
        quick_value_face(&label, true),
    );
    let (dim_size, lit_size) = ((dim.w, dim.h), (lit.w, lit.h));
    let dim = upload(compositor, &mut state.dim, dim);
    let lit = upload(compositor, &mut state.lit, lit);
    app.set_quick_wallpaper_faces((dim, dim_size.0, dim_size.1), (lit, lit_size.0, lit_size.1));
    state.label = label;
}

fn sync_quick_clock(app: &mut App, compositor: &mut Compositor, state: &mut QuickClock) {
    if app.quick_menu().is_none() {
        return;
    }
    let text = slot_ui::date_time_format(app.wall_secs(),app.clock_12h());
    if text == state.shown {
        return;
    }
    let (dim, lit) = (
        quick_value_face(&text, false),
        quick_value_face(&text, true),
    );
    let (dim_size, lit_size) = ((dim.w, dim.h), (lit.w, lit.h));
    let dim = upload(compositor, &mut state.dim, dim);
    let lit = upload(compositor, &mut state.lit, lit);
    app.set_quick_clock_faces((dim, dim_size.0, dim_size.1), (lit, lit_size.0, lit_size.1));
    state.shown = text;
}

fn sync_quick_palette(app: &mut App, compositor: &mut Compositor, state: &mut QuickPalette) {
    if app.in_game_menu().is_none() && app.quick_menu().is_none() {
        return;
    }
    let text = app.gb_colors_label();
    if text == state.shown {
        return;
    }
    let (dim, lit) = (quick_value_face(text, false), quick_value_face(text, true));
    let (dim_size, lit_size) = ((dim.w, dim.h), (lit.w, lit.h));
    let dim = upload(compositor, &mut state.dim, dim);
    let lit = upload(compositor, &mut state.lit, lit);
    app.set_quick_palette_faces((dim, dim_size.0, dim_size.1), (lit, lit_size.0, lit_size.1));
    state.shown = text;
}

fn sync_about(app: &mut App, compositor: &mut Compositor, state: &mut AboutFace) {
    if !matches!(app.phase(), Phase::About) && app.about_reveal() == 0.0 {
        return;
    }
    // One high-density body texture, loaded on first reveal and reused when
    // its finish changes. The visible exit always follows the current shell.
    let colour = app.shell_colour();
    if state.colour != Some(colour) {
        let body = upload_rgba(compositor, &mut state.body,
            slot_ui::ABOUT_BODY_TEXTURE_W, slot_ui::ABOUT_BODY_TEXTURE_H,
            slot_ui::shell_about_body(colour));
        app.set_about_body_face(body);
        state.colour = Some(colour);
    }
    let battery = app.battery().map(|b| b.percent);
    if state.tex.is_some() && state.battery == battery {
        return;
    }
    state.battery = battery;
    let build = Build::current();
    let face = sticker_face(&StickerFields {
        battery,
        serial: &build.serial(),
        version: build.version,
        model: &crate::baseos::var("BASEOS_MODEL").unwrap_or_default(),
    });
    let id = upload_rgba(compositor, &mut state.tex, face.w,face.h,&face.rgba);
    app.set_sticker_face(id);
    if app.about_heading_needed() {
        let heading=slot_ui::quick_heading_face("About");
        let tex=compositor.create_ui_texture(heading.w,heading.h,&heading.rgba);
        compositor.mark_backdrop_texture(tex,2);
        app.set_about_heading((tex,heading.w,heading.h));
    }
}

/// The textures the core picker reuses from one cart to the next.
#[derive(Default)]
struct CoreTextures {
    interior: Option<TexId>,
    board: Option<TexId>,
    lid: Option<TexId>,
}

fn sync_core_picker(
    app: &mut App,
    compositor: &mut Compositor,
    builder: &FaceBuilder,
    asked: &mut Option<(String,u64)>,
    tex: &mut CoreTextures,
    built: &mut Option<(String,u64)>,
) {
    let highlighted = app.selected_stem().map(|s|(s.to_string(),app.cart_appearance_revision()));
    if highlighted.is_some() && *asked != highlighted {
        if let Some(cart) = app.carts().find(|c| highlighted.as_ref().is_some_and(|(stem,_)|stem.as_str()==c.stem.as_str())) {
            builder.request_revision(cart.clone(),app.cart_appearance_revision());
        }
        *asked = highlighted.clone();
    }
    let Some(faces) = builder.take() else {return;};
    // A late result for the same filename must not restore the previous sticker.
    if !highlighted.as_ref().is_some_and(|(stem,revision)|faces.matches(stem,*revision)) || *built==highlighted {return;}
    let interior_id = upload_rgba(
        compositor,
        &mut tex.interior,
        faces.interior.w,
        faces.interior.h,
        &faces.interior.rgba,
    );
    app.set_core_interior_face(interior_id);
    let board_id = upload_rgba(
        compositor,
        &mut tex.board,
        faces.board.w,
        faces.board.h,
        &faces.board.rgba,
    );
    let lid_id = upload_rgba(
        compositor,
        &mut tex.lid,
        faces.lid.w,
        faces.lid.h,
        &faces.lid.rgba,
    );
    app.set_core_board_faces(board_id, lid_id);
    *built = highlighted;
}

fn upload(compositor: &mut Compositor, slot: &mut Option<TexId>, face: slot_ui::UndoFace) -> TexId {
    match *slot {Some(id)=>{compositor.update_ui_texture(id,face.w,face.h,&face.rgba);id},None=>{let id=compositor.create_ui_texture(face.w,face.h,&face.rgba);*slot=Some(id);id}}
}

fn upload_rgba(
    compositor: &mut Compositor,
    slot: &mut Option<TexId>,
    w: u32,
    h: u32,
    rgba: &[u8],
) -> TexId {
    match *slot {
        Some(id) => {
            compositor.update_texture(id, w, h, rgba);
            id
        }
        None => {
            let id = compositor.create_texture(w, h, rgba);
            *slot = Some(id);
            id
        }
    }
}

fn upload_menu_face(gpu:&mut Compositor,body:&mut Option<TexId>,cache:&mut Vec<(UndoFace,TexId,usize)>,face:UndoFace,updates:&mut Vec<(TexId,Vec<Draw>,Vec<Draw>)>)->TexId {
    let mut parts=vec![];
    for (left,right,y,h) in [(0,face.w,0,slot_ui::expressive::TITLE_H as u32),(0,face.w/2,378,44),(face.w/2,face.w,378,44)] {
        let ink=|x:u32|(y..y+h).any(|yy|face.rgba[((yy*face.w+x)*4+3)as usize]!=0);
        let Some(mut x0)=(left..right).find(|&x|ink(x)) else {parts.push(vec![]);continue;};
        let mut x1=(left..right).rev().find(|&x|ink(x)).unwrap()+1;
        if y==0 {x0=x0.saturating_sub(1);x1=(x1+1).min(face.w);}
        let w=x1-x0;let mut rgba=vec![];
        for yy in y..y+h {let a=((yy*face.w+x0)*4)as usize;rgba.extend_from_slice(&face.rgba[a..a+(w*4)as usize]);}
        let zone=if y==0 {2}else if left==0 {0}else{1};
        let tex=if let Some((_,t,_))=cache.iter().find(|(f,_,z)|*z==zone&&f.w==w&&f.h==h&&f.rgba==rgba){*t}
            else{let t=gpu.create_ui_texture(w,h,&rgba);cache.push((UndoFace{rgba,w,h},t,zone));t};
        if y==0 {gpu.mark_backdrop_texture(tex,2);}else{gpu.mark_hint_texture(tex,zone);}
        parts.push(vec![Draw::Tex{x:x0 as f32,y:y as f32,w:w as f32,h:h as f32,tex,alpha:1.0}]);
    }
    let tex=upload(gpu,body,face);let title=parts.remove(0);let hints=parts.into_iter().flatten().collect();updates.push((tex,title,hints));tex
}
