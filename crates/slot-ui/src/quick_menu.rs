use crate::bitmaps::ButtonLegend;
use crate::draw::{Canvas, Draw, OUT_H, OUT_W, TexId};
use crate::icon::{Icon, WARNING_INK};
use crate::plate::{
    CAP_GAP, HINT_EDGE, LEGEND_GAP, UndoFace, blit, centred_hints, word_face, word_ink,
};
use crate::power_menu::{MENU_H, MENU_INK, MENU_PAD, MENU_PX};
use crate::slot_chrome::MOUTH_H;
use crate::text;
use slot_store::{CarouselAction, GameButton, Shortcut};

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum QuickRow {
    FastForward,
    FastForwardSound,
    Screen,
    Rumble,
    DateTime,
    About,
    GbaShader,
    GbShader,
    GbaColourCorrection,
    GbColourCorrection,
    Game,
    EjectSave,
    Turbo,
    Rewind,
    GbPalette,
    Theme,
    Wallpaper,
    Recents,
    ShowTitles,
    BootAnimation,
    CarouselSounds,
    WallpaperTint,
    GbcShader,
    GbcColourCorrection,
    Resume,
    States,
    Screenshots,
    Settings,
    ExitGame,
    PlayScreen,
    PlayGameplay,
    Shader,
    ColourCorrection,
    Palette,
    ScreenGba,
    GbBezel,
    GbcBezel,
    Bezel,
    GbaBezel,
    ScreenGbc,
    ScreenGb,
    Bluetooth,
    PlaySound,
    Power,
    Kids,
    LidClose,
    SleepTimeout,
    SleepNow,
    ShutDown,
    ShellColour,
    General,
    ShelfPrev,
    ShelfNext,
    ShelfFavorite,
    PlayControls,
    Shortcuts,
    GameUp,
    GameDown,
    GameLeft,
    GameRight,
    GameA,
    GameB,
    GameSelect,
    GameStart,
    GameL,
    GameR,
    GameTurboA,
    GameTurboB,
    ScSave,
    ScLoad,
    ScScreenshot,
    ScBrightUp,
    ScBrightDown,
    ScBlueDown,
    ScBlueUp,
    ScColour,
    ScPaletteBack,
    ScPaletteNext,
    ScShaderNext,
    ScShaderBack,
    ScFastForward,
    ScFastForwardToggle,
    ScRewind,
    ScNight,
    Controls,
    ControlsShelf,
    ControlsInGame,
    LeftStick,
    ScreenGeneral,
    Brightness,
    BlueLight,
    PlayBrightness,
    PlayBlueLight,
    AutoLoad,
    UndoSave,
    UndoLoad,
    Reference,
    PlayReference,
    FavoriteSort,
    GameDetails,
    PlayDetails,
    DisplaySchedule,
    ClockFormat,
    CarouselMotion,
    Scaling,
    FrameBlending,
    Wifi,
    Achievements,
    SecurityPin,
    Updates,
    AutomaticTime,
    TimeZone,
    CartStudio,
    PlayAchievements,
    /// The Bluetooth tile: the radio, every paired device and pairing.
    Radio,
    /// General → Test buttons: the button checker.
    ButtonTest,
    /// Gameplay → Controller layout: a controller's face buttons on the Nintendo or Xbox layout.
    PadLayout,
    /// Gameplay → Tilt sensor: a motion sensor on the USB-C port, and setting up its mounting.
    Tilt,
}

impl QuickRow {
    pub fn toggle(self) -> bool {
        matches!(self, Self::FastForwardSound | Self::Rumble | Self::AutoLoad | Self::EjectSave
            | Self::Turbo | Self::Rewind | Self::BootAnimation | Self::CarouselSounds
            | Self::LeftStick | Self::GbaColourCorrection | Self::GbColourCorrection
            | Self::GbcColourCorrection | Self::ColourCorrection | Self::Recents | Self::AutomaticTime)
    }
    pub const ALL: [QuickRow; 118] = [
        QuickRow::FastForward,
        QuickRow::FastForwardSound,
        QuickRow::Screen,
        QuickRow::Rumble,
        QuickRow::DateTime,
        QuickRow::About,
        QuickRow::GbaShader,
        QuickRow::GbShader,
        QuickRow::GbaColourCorrection,
        QuickRow::GbColourCorrection,
        QuickRow::Game,
        QuickRow::EjectSave,
        QuickRow::Turbo,
        QuickRow::Rewind,
        QuickRow::GbPalette,
        QuickRow::Theme,
        QuickRow::Wallpaper,
        QuickRow::Recents,
        QuickRow::ShowTitles,
        QuickRow::BootAnimation,
        QuickRow::CarouselSounds,
        QuickRow::WallpaperTint,
        QuickRow::GbcShader,
        QuickRow::GbcColourCorrection,
        QuickRow::Resume,
        QuickRow::States,
        QuickRow::Screenshots,
        QuickRow::Settings,
        QuickRow::ExitGame,
        QuickRow::PlayScreen,
        QuickRow::PlayGameplay,
        QuickRow::Shader,
        QuickRow::ColourCorrection,
        QuickRow::Palette,
        QuickRow::ScreenGba,
        QuickRow::GbBezel,
        QuickRow::GbcBezel,
        QuickRow::Bezel,
        QuickRow::GbaBezel,
        QuickRow::ScreenGbc,
        QuickRow::ScreenGb,
        QuickRow::Bluetooth,
        QuickRow::PlaySound,
        QuickRow::Power,
        QuickRow::Kids,
        QuickRow::LidClose,
        QuickRow::SleepTimeout,
        QuickRow::SleepNow,
        QuickRow::ShutDown,
        QuickRow::ShellColour,
        QuickRow::General,
        QuickRow::ShelfPrev,
        QuickRow::ShelfNext,
        QuickRow::ShelfFavorite,
        QuickRow::PlayControls,
        QuickRow::Shortcuts,
        QuickRow::GameUp,
        QuickRow::GameDown,
        QuickRow::GameLeft,
        QuickRow::GameRight,
        QuickRow::GameA,
        QuickRow::GameB,
        QuickRow::GameSelect,
        QuickRow::GameStart,
        QuickRow::GameL,
        QuickRow::GameR,
        QuickRow::GameTurboA,
        QuickRow::GameTurboB,
        QuickRow::ScSave,
        QuickRow::ScLoad,
        QuickRow::ScScreenshot,
        QuickRow::ScBrightUp,
        QuickRow::ScBrightDown,
        QuickRow::ScBlueDown,
        QuickRow::ScBlueUp,
        QuickRow::ScColour,
        QuickRow::ScPaletteBack,
        QuickRow::ScPaletteNext,
        QuickRow::ScShaderNext,
        QuickRow::ScShaderBack,
        QuickRow::ScFastForward,
        QuickRow::ScFastForwardToggle,
        QuickRow::ScRewind,
        QuickRow::ScNight,
        QuickRow::Controls,
        QuickRow::ControlsShelf,
        QuickRow::ControlsInGame,
        QuickRow::LeftStick,
        QuickRow::ScreenGeneral,
        QuickRow::Brightness,
        QuickRow::BlueLight,
        QuickRow::PlayBrightness,
        QuickRow::PlayBlueLight,
        QuickRow::AutoLoad,
        QuickRow::UndoSave,
        QuickRow::UndoLoad,
        QuickRow::Reference,
        QuickRow::PlayReference,
        QuickRow::FavoriteSort,
        QuickRow::GameDetails,
        QuickRow::PlayDetails,
        QuickRow::DisplaySchedule,
        QuickRow::ClockFormat,
        QuickRow::CarouselMotion,
        QuickRow::Scaling,
        QuickRow::FrameBlending,
        QuickRow::Wifi,
        QuickRow::Achievements,
        QuickRow::SecurityPin,
        QuickRow::Updates,
        QuickRow::AutomaticTime,
        QuickRow::TimeZone,
        QuickRow::CartStudio,
        QuickRow::PlayAchievements,
        QuickRow::Radio,
        QuickRow::ButtonTest,
        QuickRow::PadLayout,
        QuickRow::Tilt,
    ];


    pub const MAIN: [QuickRow; 8] = [
        QuickRow::General,
        QuickRow::Screen,
        QuickRow::Bluetooth,
        QuickRow::Game,
        QuickRow::Power,
        QuickRow::Controls,
        QuickRow::Radio,
        QuickRow::Wifi,
    ];

    pub const POWER: [QuickRow; 5] = [
        QuickRow::LidClose,
        QuickRow::SleepTimeout,
        QuickRow::BootAnimation,
        QuickRow::SleepNow,
        QuickRow::ShutDown,
    ];

    // updates, then the clock's settings together, then what is opened rarely
    pub const GENERAL: [QuickRow; 8] = [
        QuickRow::Updates,
        QuickRow::DateTime,
        QuickRow::AutomaticTime,
        QuickRow::TimeZone,
        QuickRow::ClockFormat,
        QuickRow::SecurityPin,
        QuickRow::Kids,
        QuickRow::About,
    ];

    pub const SOUND_OPTIONS: [QuickRow; 1] = [QuickRow::CarouselSounds];

    pub const CONTROL_PAGES: [QuickRow; 5] = [
        QuickRow::ControlsShelf,
        QuickRow::Shortcuts,
        QuickRow::Reference,
        QuickRow::ControlsInGame,
        QuickRow::ButtonTest,
    ];

    pub const SHELF_KEYS: [QuickRow; 3] = [
        QuickRow::ShelfPrev,
        QuickRow::ShelfNext,
        QuickRow::ShelfFavorite,
    ];

    // a controller's layout first, then the game's buttons
    pub const CONTROLS: [QuickRow; 13] = [
        QuickRow::PadLayout,
        QuickRow::GameUp,
        QuickRow::GameDown,
        QuickRow::GameLeft,
        QuickRow::GameRight,
        QuickRow::GameA,
        QuickRow::GameB,
        QuickRow::GameSelect,
        QuickRow::GameStart,
        QuickRow::GameL,
        QuickRow::GameR,
        QuickRow::GameTurboA,
        QuickRow::GameTurboB,
    ];

    pub const SHORTCUTS: [QuickRow; 16] = [
        QuickRow::ScSave,
        QuickRow::ScLoad,
        QuickRow::ScScreenshot,
        QuickRow::ScBrightUp,
        QuickRow::ScBrightDown,
        QuickRow::ScBlueDown,
        QuickRow::ScBlueUp,
        QuickRow::ScColour,
        QuickRow::ScPaletteBack,
        QuickRow::ScPaletteNext,
        QuickRow::ScShaderNext,
        QuickRow::ScShaderBack,
        QuickRow::ScFastForward,
        QuickRow::ScFastForwardToggle,
        QuickRow::ScRewind,
        QuickRow::ScNight,
    ];

    pub const SCREEN: [QuickRow; 14] = [
        QuickRow::Brightness,
        QuickRow::BlueLight,
        QuickRow::DisplaySchedule,
        QuickRow::Theme,
        QuickRow::Wallpaper,
        QuickRow::WallpaperTint,
        QuickRow::ShellColour,
        QuickRow::ShowTitles,
        QuickRow::CarouselMotion,
        QuickRow::Recents,
        QuickRow::FavoriteSort,
        QuickRow::ScreenGba,
        QuickRow::ScreenGbc,
        QuickRow::ScreenGb,
    ];

    pub const SCREEN_GENERAL: [QuickRow; 3] = [QuickRow::Brightness, QuickRow::BlueLight, QuickRow::DisplaySchedule];

    pub const SCREEN_GBA: [QuickRow; 3] = [
        QuickRow::GbaShader,
        QuickRow::GbaColourCorrection,
        QuickRow::GbaBezel,
    ];

    pub const SCREEN_GBC: [QuickRow; 3] = [
        QuickRow::GbcShader,
        QuickRow::GbcColourCorrection,
        QuickRow::GbcBezel,
    ];

    pub const SCREEN_GB: [QuickRow; 4] = [
        QuickRow::GbShader,
        QuickRow::GbColourCorrection,
        QuickRow::GbPalette,
        QuickRow::GbBezel,
    ];

    pub const GAME: [QuickRow; 10] = [
        QuickRow::Achievements,
        QuickRow::FastForward,
        QuickRow::FastForwardSound,
        QuickRow::Rewind,
        QuickRow::Turbo,
        QuickRow::Rumble,
        QuickRow::LeftStick,
        QuickRow::AutoLoad,
        QuickRow::EjectSave,
        QuickRow::Tilt,
    ];

    pub const PLAY: [QuickRow; 8] = [QuickRow::Resume,QuickRow::Settings,QuickRow::PlayAchievements,QuickRow::ExitGame,QuickRow::UndoSave,QuickRow::UndoLoad,QuickRow::States,QuickRow::Screenshots];

    pub const SETTINGS: [QuickRow; 5] = [
        QuickRow::PlayScreen,
        QuickRow::PlaySound,
        QuickRow::PlayGameplay,
        QuickRow::PlayControls,
        QuickRow::PlayReference,
    ];

    pub const PLAY_SCREEN: [QuickRow; 8] = [
        QuickRow::PlayBrightness,
        QuickRow::PlayBlueLight,
        QuickRow::Shader,
        QuickRow::Bezel,
        QuickRow::Palette,
        QuickRow::ColourCorrection,
        QuickRow::Scaling,
        QuickRow::FrameBlending,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn page(self) -> &'static [QuickRow] {
        match self {
            QuickRow::SecurityPin | QuickRow::Updates | QuickRow::AutomaticTime | QuickRow::TimeZone => &QuickRow::GENERAL,
            QuickRow::CarouselSounds => &QuickRow::SOUND_OPTIONS,
            QuickRow::Achievements | QuickRow::CartStudio => &QuickRow::GAME,
            QuickRow::LidClose
            | QuickRow::SleepTimeout
            | QuickRow::SleepNow
            | QuickRow::ShutDown | QuickRow::BootAnimation => &QuickRow::POWER,
            QuickRow::ScreenGeneral
            | QuickRow::ScreenGba
            | QuickRow::ScreenGbc
            | QuickRow::ScreenGb => &QuickRow::SCREEN,
            QuickRow::Brightness | QuickRow::BlueLight | QuickRow::DisplaySchedule => &QuickRow::SCREEN,
            QuickRow::Scaling | QuickRow::FrameBlending | QuickRow::PlayBrightness | QuickRow::PlayBlueLight => &QuickRow::PLAY_SCREEN,

            QuickRow::GbaShader | QuickRow::GbaColourCorrection | QuickRow::GbaBezel => {
                &QuickRow::SCREEN_GBA
            }
            QuickRow::GbcShader | QuickRow::GbcColourCorrection | QuickRow::GbcBezel => {
                &QuickRow::SCREEN_GBC
            }
            QuickRow::GbShader
            | QuickRow::GbColourCorrection
            | QuickRow::GbPalette
            | QuickRow::GbBezel => &QuickRow::SCREEN_GB,
            QuickRow::FastForward
            | QuickRow::FastForwardSound
            | QuickRow::Rewind
            | QuickRow::Turbo
            | QuickRow::Rumble
            | QuickRow::LeftStick
            | QuickRow::AutoLoad
            | QuickRow::EjectSave
            | QuickRow::Tilt => &QuickRow::GAME,
            QuickRow::Wallpaper | QuickRow::WallpaperTint | QuickRow::ShellColour
            | QuickRow::Theme | QuickRow::ShowTitles
            | QuickRow::CarouselMotion | QuickRow::Recents | QuickRow::FavoriteSort => &QuickRow::SCREEN,
            QuickRow::About | QuickRow::ClockFormat | QuickRow::DateTime | QuickRow::Kids => &QuickRow::GENERAL,
            QuickRow::PadLayout => &QuickRow::CONTROLS,
            QuickRow::Reference | QuickRow::ControlsShelf | QuickRow::Shortcuts | QuickRow::ControlsInGame | QuickRow::ButtonTest => {
                &QuickRow::CONTROL_PAGES
            }
            QuickRow::Resume
            | QuickRow::UndoSave
            | QuickRow::UndoLoad
            | QuickRow::States
            | QuickRow::Screenshots
            | QuickRow::Settings
            | QuickRow::PlayAchievements
            | QuickRow::ExitGame => &QuickRow::PLAY,
            QuickRow::PlayScreen
            | QuickRow::PlaySound
            | QuickRow::PlayGameplay
            | QuickRow::PlayReference
            | QuickRow::PlayDetails
            | QuickRow::PlayControls => &QuickRow::SETTINGS,

            r if r.game_button().is_some() => &QuickRow::CONTROLS,
            r if r.shortcut().is_some() => &QuickRow::SHORTCUTS,
            r if r.carousel_action().is_some() => &QuickRow::SHELF_KEYS,
            QuickRow::Shader | QuickRow::ColourCorrection | QuickRow::Palette | QuickRow::Bezel => {
                &QuickRow::PLAY_SCREEN
            }
            _ => &QuickRow::MAIN,
        }
    }

    pub fn parent(self) -> Option<QuickRow> {
        match self.page()[0] {
            QuickRow::LidClose => Some(QuickRow::Power),
            QuickRow::ScreenGeneral => Some(QuickRow::Screen),
            QuickRow::Brightness => Some(QuickRow::Screen),
            QuickRow::ScreenGba => Some(QuickRow::Screen),

            QuickRow::GbaShader => Some(QuickRow::ScreenGba),
            QuickRow::GbcShader => Some(QuickRow::ScreenGbc),
            QuickRow::GbShader => Some(QuickRow::ScreenGb),
            QuickRow::Achievements => Some(QuickRow::Game),
            QuickRow::PlayScreen => Some(QuickRow::Settings),
            QuickRow::PlayBrightness => Some(QuickRow::PlayScreen),
            QuickRow::PadLayout => Some(QuickRow::ControlsInGame),
            QuickRow::ScSave => Some(QuickRow::Shortcuts),
            QuickRow::Updates => Some(QuickRow::General),
            QuickRow::CarouselSounds => Some(QuickRow::Bluetooth),
            QuickRow::ControlsShelf => Some(QuickRow::Controls),
            QuickRow::ShelfPrev => Some(QuickRow::ControlsShelf),
            _ => None,
        }
    }

    pub fn parent_in_game(self) -> Option<QuickRow> {
        if self.page()==QuickRow::MAIN {Some(QuickRow::Settings)}else if self.page()==QuickRow::PLAY_SCREEN {Some(QuickRow::Screen)}else{self.parent()}
    }

    /// The title is cached once per page, never built during an animation.
    pub fn heading(self) -> &'static str {
        match self.page()[0] {
            QuickRow::General => "Settings",
            QuickRow::Resume => "Paused",
            QuickRow::PlayScreen => "Settings",
            QuickRow::PlayBrightness => "Screen",
            _ => self.parent().map_or("Settings", QuickRow::label),
        }
    }

    pub fn centred(self) -> bool {
        [
            &QuickRow::MAIN[..],
            &QuickRow::PLAY,
            &QuickRow::SETTINGS,
            &QuickRow::SCREEN,
            &QuickRow::CONTROL_PAGES,
        ]
        .contains(&self.page())
    }

    pub fn child(self) -> Option<QuickRow> {
        match self {
            QuickRow::Power => Some(QuickRow::POWER[0]),
            QuickRow::Screen => Some(QuickRow::SCREEN[0]),
            QuickRow::Game => Some(QuickRow::GAME[0]),
            QuickRow::Settings => Some(QuickRow::MAIN[0]),
            QuickRow::PlayScreen => Some(QuickRow::PLAY_SCREEN[0]),
            QuickRow::PlayGameplay => Some(QuickRow::GAME[0]),
            QuickRow::PlayControls => Some(QuickRow::CONTROLS[0]),
            QuickRow::Shortcuts => Some(QuickRow::SHORTCUTS[0]),
            QuickRow::General => Some(QuickRow::GENERAL[0]),
            QuickRow::Controls => Some(QuickRow::CONTROL_PAGES[0]),
            QuickRow::ControlsShelf => Some(QuickRow::SHELF_KEYS[0]),
            QuickRow::ControlsInGame => Some(QuickRow::CONTROLS[0]),
            QuickRow::ScreenGeneral => Some(QuickRow::SCREEN_GENERAL[0]),
            QuickRow::ScreenGba => Some(QuickRow::SCREEN_GBA[0]),
            QuickRow::ScreenGbc => Some(QuickRow::SCREEN_GBC[0]),
            QuickRow::ScreenGb => Some(QuickRow::SCREEN_GB[0]),
            _ => None,
        }
    }

    pub fn shown(self, hidden: &[QuickRow]) -> Vec<QuickRow> {
        self.page()
            .iter()
            .copied()
            .filter(|r| !hidden.contains(r))
            .collect()
    }

    pub fn position(self, hidden: &[QuickRow]) -> usize {
        self.shown(hidden)
            .iter()
            .position(|r| *r == self)
            .unwrap_or(0)
    }

    pub fn label(self) -> &'static str {
        match self {
            QuickRow::Power => "Power & lid",
            QuickRow::Kids => "Parental controls",
            QuickRow::Radio => "Bluetooth",
            QuickRow::ButtonTest => "Test buttons",
            QuickRow::PadLayout => "Controller layout",
            QuickRow::LidClose => "Lid Close",
            QuickRow::SleepTimeout => "Shut Down After",
            QuickRow::SleepNow => "Sleep Now",
            QuickRow::ShutDown => "Power Off",
            QuickRow::FastForward => "Fast Forward",
            QuickRow::FastForwardSound => "Fast Forward Sound",
            QuickRow::Screen => "Display & appearance",
            QuickRow::Rumble => "Rumble",
            QuickRow::Tilt => "Tilt Sensor",
            QuickRow::LeftStick => "Left Stick as D-Pad",
            QuickRow::ScreenGeneral => "General",
            QuickRow::Brightness | QuickRow::PlayBrightness => "Brightness",
            QuickRow::BlueLight | QuickRow::PlayBlueLight => "Color temp.",
            QuickRow::DateTime => "Date & Time",
            QuickRow::ClockFormat => "Clock format",
            QuickRow::CarouselMotion => "Carousel motion",
            QuickRow::About => "About",
            QuickRow::Wifi => "Network",
            QuickRow::CartStudio => "Cart Studio",
            QuickRow::Achievements => "RetroAchievements",
            QuickRow::PlayAchievements => "Achievements",
            QuickRow::SecurityPin => "Device code",
            QuickRow::Updates => "Updates",
            QuickRow::AutomaticTime => "Automatic time",
            QuickRow::TimeZone => "Time zone",
            QuickRow::DisplaySchedule => "Night mode",
            QuickRow::FavoriteSort => "Sort Favorites",
            QuickRow::GameDetails | QuickRow::PlayDetails => "Game Details",
            QuickRow::Reference | QuickRow::PlayReference => "Buttons & Shortcuts",
            QuickRow::Scaling => "Scaling",
            QuickRow::FrameBlending => "Frame Blending",
            QuickRow::Bluetooth | QuickRow::PlaySound => "Sound",
            QuickRow::GbaShader => "Shader",
            QuickRow::GbShader => "Shader",
            QuickRow::GbcShader => "Shader",
            QuickRow::GbaColourCorrection => "Color Correction",
            QuickRow::GbColourCorrection => "Color Correction",
            QuickRow::GbcColourCorrection => "Color Correction",
            QuickRow::Game => "Gameplay",
            QuickRow::AutoLoad => "Load State on Insert",
            QuickRow::EjectSave => "Save State on Eject",
            QuickRow::Turbo => "Turbo Buttons",
            QuickRow::Rewind => "Rewind",
            QuickRow::GbPalette => "Palette",
            QuickRow::Theme => "UI theme",
            QuickRow::ShellColour => "Shell Color",
            QuickRow::Wallpaper => "Wallpaper",
            QuickRow::Recents => "Recents",
            QuickRow::ShowTitles => "Game Titles",
            QuickRow::BootAnimation => "Boot Animation",
            QuickRow::CarouselSounds => "Carousel Sounds",
            QuickRow::WallpaperTint => "Wallpaper Tint",
            QuickRow::Resume => "Resume",
            QuickRow::UndoSave => "Undo Save",
            QuickRow::UndoLoad => "Undo Load",
            QuickRow::States => "States",
            QuickRow::Screenshots => "Screenshots",
            QuickRow::Settings => "Settings",
            QuickRow::ExitGame => "Exit Game",
            QuickRow::General => "General",
            QuickRow::Controls => "Device controls",
            QuickRow::ControlsShelf => "Shelf",
            QuickRow::ControlsInGame => "In-Game",
            QuickRow::PlayControls => "Device controls",
            QuickRow::Shortcuts => "Shortcuts",
            QuickRow::GameUp
            | QuickRow::GameDown
            | QuickRow::GameLeft
            | QuickRow::GameRight
            | QuickRow::GameA
            | QuickRow::GameB
            | QuickRow::GameSelect
            | QuickRow::GameStart
            | QuickRow::GameL
            | QuickRow::GameR
            | QuickRow::GameTurboA
            | QuickRow::GameTurboB => self.game_button().map_or("", GameButton::label),
            QuickRow::ScSave
            | QuickRow::ScLoad
            | QuickRow::ScScreenshot
            | QuickRow::ScBrightUp
            | QuickRow::ScBrightDown
            | QuickRow::ScBlueDown
            | QuickRow::ScBlueUp
            | QuickRow::ScColour
            | QuickRow::ScPaletteBack
            | QuickRow::ScPaletteNext
            | QuickRow::ScShaderNext
            | QuickRow::ScShaderBack
            | QuickRow::ScFastForward
            | QuickRow::ScFastForwardToggle
            | QuickRow::ScRewind
            | QuickRow::ScNight => self.shortcut().map_or("", Shortcut::label),
            QuickRow::ShelfPrev | QuickRow::ShelfNext | QuickRow::ShelfFavorite => {
                self.carousel_action().map_or("", CarouselAction::label)
            }
            QuickRow::PlayScreen => "Screen",
            QuickRow::PlayGameplay => "Gameplay",
            QuickRow::Shader => "Shader",
            QuickRow::ColourCorrection => "Color Correction",
            QuickRow::Palette => "Palette",
            QuickRow::ScreenGba => "Game Boy Advance",
            QuickRow::ScreenGbc => "Game Boy Color",
            QuickRow::ScreenGb => "Game Boy",
            QuickRow::GbBezel => "Bezel",
            QuickRow::GbcBezel => "Bezel",
            QuickRow::GbaBezel => "Bezel",
            QuickRow::Bezel => "Bezel",
        }
    }

    pub fn disclosure(self)->bool {self.opens() && !matches!(self,Self::Resume|Self::ExitGame|Self::UndoSave|Self::UndoLoad|Self::SleepNow|Self::ShutDown)}
    pub fn opens(self) -> bool {
        matches!(
            self,
            QuickRow::Power
                | QuickRow::Kids
                | QuickRow::Radio
                | QuickRow::ButtonTest
                | QuickRow::SleepNow
                | QuickRow::ShutDown
                | QuickRow::DateTime
                | QuickRow::Bluetooth
                | QuickRow::PlaySound
                | QuickRow::About
                | QuickRow::Wifi
                | QuickRow::Achievements | QuickRow::PlayAchievements | QuickRow::CartStudio
                | QuickRow::SecurityPin | QuickRow::Updates | QuickRow::TimeZone
                | QuickRow::Reference
                | QuickRow::PlayReference
                | QuickRow::DisplaySchedule
                | QuickRow::GameDetails
                | QuickRow::PlayDetails
                | QuickRow::Screen
                | QuickRow::Game
                | QuickRow::Resume
                | QuickRow::UndoSave
                | QuickRow::UndoLoad
                | QuickRow::States
                | QuickRow::Screenshots
                | QuickRow::Settings
                | QuickRow::ExitGame
                | QuickRow::PlayScreen
                | QuickRow::PlayGameplay
                | QuickRow::General
                | QuickRow::Controls
                | QuickRow::ControlsShelf
                | QuickRow::ControlsInGame
                | QuickRow::PlayControls
                | QuickRow::Shortcuts
                | QuickRow::ScreenGba
                | QuickRow::ScreenGbc
                | QuickRow::ScreenGb
                | QuickRow::ScreenGeneral
        )
    }

    pub fn game_button(self) -> Option<GameButton> {
        Some(match self {
            QuickRow::GameUp => GameButton::Up,
            QuickRow::GameDown => GameButton::Down,
            QuickRow::GameLeft => GameButton::Left,
            QuickRow::GameRight => GameButton::Right,
            QuickRow::GameA => GameButton::A,
            QuickRow::GameB => GameButton::B,
            QuickRow::GameSelect => GameButton::Select,
            QuickRow::GameStart => GameButton::Start,
            QuickRow::GameL => GameButton::L,
            QuickRow::GameR => GameButton::R,
            QuickRow::GameTurboA => GameButton::TurboA,
            QuickRow::GameTurboB => GameButton::TurboB,
            _ => return None,
        })
    }

    pub fn shortcut(self) -> Option<Shortcut> {
        Some(match self {
            QuickRow::ScSave => Shortcut::SaveState,
            QuickRow::ScLoad => Shortcut::LoadState,
            QuickRow::ScScreenshot => Shortcut::Screenshot,
            QuickRow::ScBrightUp => Shortcut::BrightnessUp,
            QuickRow::ScBrightDown => Shortcut::BrightnessDown,
            QuickRow::ScBlueDown => Shortcut::BlueLightDown,
            QuickRow::ScBlueUp => Shortcut::BlueLightUp,
            QuickRow::ScColour => Shortcut::ColorCorrection,
            QuickRow::ScPaletteBack => Shortcut::PaletteBack,
            QuickRow::ScPaletteNext => Shortcut::PaletteNext,
            QuickRow::ScShaderNext => Shortcut::ShaderNext,
            QuickRow::ScShaderBack => Shortcut::ShaderBack,
            QuickRow::ScFastForward => Shortcut::FastForward,
            QuickRow::ScFastForwardToggle => Shortcut::FastForwardToggle,
            QuickRow::ScRewind => Shortcut::Rewind,
            QuickRow::ScNight => Shortcut::NightToggle,
            _ => return None,
        })
    }

    pub fn carousel_action(self) -> Option<CarouselAction> {
        Some(match self {
            QuickRow::ShelfPrev => CarouselAction::PreviousShelf,
            QuickRow::ShelfNext => CarouselAction::NextShelf,
            QuickRow::ShelfFavorite => CarouselAction::Favorite,
            _ => return None,
        })
    }

    pub fn binds(self) -> bool {
        self.game_button().is_some()
            || self.shortcut().is_some()
            || self.carousel_action().is_some()
    }

    pub fn up(self, hidden: &[QuickRow]) -> QuickRow {
        let rows = self.shown(hidden);
        rows[(self.position(hidden) + rows.len() - 1) % rows.len()]
    }

    pub fn down(self, hidden: &[QuickRow]) -> QuickRow {
        let rows = self.shown(hidden);
        rows[(self.position(hidden) + 1) % rows.len()]
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum QuickValue {
    Speed1_5,
    Speed2,
    Speed3,
    Speed4,
    Speed6,
    On,
    Off,
    Lcd3x,
    Grid,
    Dot,
    Simpletex,
    Dark,
    Light,
    Show,
    Hide,
    Low,
    Medium,
    High,
    LightSleep,
    DeepSleep,
    PowerOff,
    Minutes3,
    Minutes15,
    Minutes30,
    Never,
    MatchTheme,
    Graphite,
    Platinum,
    PearlBlue,
    PearlPink,
    Minutes1,

    Minutes5,
    Minutes10,
    Level0,
    Level1,
    Level2,
    Level3,
    Level4,
    Level5,
    Level6,
    Level7,
    Level8,
    Level9,
    Clean,
    Filename,
    Alphabetical,
    MostUsed,
    RecentlyUsed,
    Warm0,
    Warm1,
    Warm2,
    Warm3,
    Warm4,
    Warm5,
    Warm6,
    Warm7,
    Warm8,
    Warm9,
    Hour12,
    Hour24,
    Classic,
    Wheel,
    Actual,
    Stretch,
    Fit,
    Integer,
    Mix,
    Nintendo,
    Xbox,
    /// Tilt sensor: none plugged in.
    TiltMissing,
    /// Tilt sensor: plugged in, its mounting not measured yet.
    TiltSetUp,
    TiltReady,
    TiltHoldLevel,
    TiltRight,
    TiltFailed,
}

impl QuickValue {
    pub const ALL: [QuickValue; 75] = [
        QuickValue::Speed1_5,
        QuickValue::Speed2,
        QuickValue::Speed3,
        QuickValue::Speed4,
        QuickValue::Speed6,
        QuickValue::On,
        QuickValue::Off,
        QuickValue::Lcd3x,
        QuickValue::Grid,
        QuickValue::Dot,
        QuickValue::Simpletex,
        QuickValue::Dark,
        QuickValue::Light,
        QuickValue::Show,
        QuickValue::Hide,
        QuickValue::Low,
        QuickValue::Medium,
        QuickValue::High,
        QuickValue::LightSleep,
        QuickValue::DeepSleep,
        QuickValue::PowerOff,
        QuickValue::Minutes3,
        QuickValue::Minutes15,
        QuickValue::Minutes30,
        QuickValue::Never,
        QuickValue::MatchTheme,
        QuickValue::Graphite,
        QuickValue::Platinum,
        QuickValue::PearlBlue,
        QuickValue::PearlPink,
        QuickValue::Minutes1,
        QuickValue::Minutes5,
        QuickValue::Minutes10,
        QuickValue::Level0,
        QuickValue::Level1,
        QuickValue::Level2,
        QuickValue::Level3,
        QuickValue::Level4,
        QuickValue::Level5,
        QuickValue::Level6,
        QuickValue::Level7,
        QuickValue::Level8,
        QuickValue::Level9,
        QuickValue::Clean,
        QuickValue::Filename,
        QuickValue::Alphabetical,
        QuickValue::MostUsed,
        QuickValue::RecentlyUsed,
        QuickValue::Warm0,
        QuickValue::Warm1,
        QuickValue::Warm2,
        QuickValue::Warm3,
        QuickValue::Warm4,
        QuickValue::Warm5,
        QuickValue::Warm6,
        QuickValue::Warm7,
        QuickValue::Warm8,
        QuickValue::Warm9,
        QuickValue::Hour12,
        QuickValue::Hour24,
        QuickValue::Classic,
        QuickValue::Wheel,
        QuickValue::Actual,
        QuickValue::Stretch,
        QuickValue::Fit,
        QuickValue::Integer,
        QuickValue::Mix,
        QuickValue::Nintendo,
        QuickValue::Xbox,
        QuickValue::TiltMissing,
        QuickValue::TiltSetUp,
        QuickValue::TiltReady,
        QuickValue::TiltHoldLevel,
        QuickValue::TiltRight,
        QuickValue::TiltFailed,
    ];

    pub const LEVELS: [QuickValue; 10] = [
        QuickValue::Level0,
        QuickValue::Level1,
        QuickValue::Level2,
        QuickValue::Level3,
        QuickValue::Level4,
        QuickValue::Level5,
        QuickValue::Level6,
        QuickValue::Level7,
        QuickValue::Level8,
        QuickValue::Level9,
    ];

    pub const LID_OFF: [QuickValue; 6] = [
        QuickValue::Minutes1,
        QuickValue::Minutes3,
        QuickValue::Minutes5,
        QuickValue::Minutes10,
        QuickValue::Minutes15,
        QuickValue::Minutes30,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn text(self) -> &'static str {
        match self {
            QuickValue::Hour12 => "12-hour",
            QuickValue::Hour24 => "24-hour",
            QuickValue::Classic => "Classic",
            QuickValue::Wheel => "Wheel",
            QuickValue::Warm0 => "Neutral",
            QuickValue::Warm1 => "Warm 11%",
            QuickValue::Warm2 => "Warm 22%",
            QuickValue::Warm3 => "Warm 33%",
            QuickValue::Warm4 => "Warm 44%",
            QuickValue::Warm5 => "Warm 55%",
            QuickValue::Warm6 => "Warm 66%",
            QuickValue::Warm7 => "Warm 77%",
            QuickValue::Warm8 => "Warm 88%",
            QuickValue::Warm9 => "Warm 100%",
            QuickValue::Speed1_5 => "1.5×",
            QuickValue::Speed2 => "2×",
            QuickValue::Speed3 => "3×",
            QuickValue::Speed4 => "4×",
            QuickValue::Speed6 => "6×",
            QuickValue::On => "On",
            QuickValue::Off => "Off",
            QuickValue::Lcd3x => "LCD3x",
            QuickValue::Grid => "Grid",
            QuickValue::Dot => "Dot",
            QuickValue::Simpletex => "Simpletex",
            QuickValue::Dark => "Dark",
            QuickValue::Light => "Light",
            QuickValue::Show => "Show",
            QuickValue::Hide => "Hide",
            QuickValue::Low => "25%",
            QuickValue::Medium => "45%",
            QuickValue::High => "65%",
            QuickValue::LightSleep => "Light Sleep",
            QuickValue::DeepSleep => "Deep Sleep",
            QuickValue::PowerOff => "Power Off",
            QuickValue::Minutes3 => "3 min",
            QuickValue::Minutes15 => "15 min",
            QuickValue::Minutes30 => "30 min",
            QuickValue::Never => "Never",
            QuickValue::MatchTheme => "Match Theme",
            QuickValue::Graphite => "Graphite",
            QuickValue::Platinum => "Platinum",
            QuickValue::PearlBlue => "Pearl Blue",
            QuickValue::PearlPink => "Pearl Pink",
            QuickValue::Minutes1 => "1 min",

            QuickValue::Minutes5 => "5 min",
            QuickValue::Minutes10 => "10 min",
            QuickValue::Level0 => "0",
            QuickValue::Level1 => "1",
            QuickValue::Level2 => "2",
            QuickValue::Level3 => "3",
            QuickValue::Level4 => "4",
            QuickValue::Level5 => "5",
            QuickValue::Level6 => "6",
            QuickValue::Level7 => "7",
            QuickValue::Level8 => "8",
            QuickValue::Level9 => "9",
            QuickValue::Clean => "Clean",
            QuickValue::Filename => "Filename",
            QuickValue::Alphabetical => "Alphabetically",
            QuickValue::MostUsed => "Most used",
            QuickValue::RecentlyUsed => "Recently used",
            QuickValue::Actual => "Actual",
            QuickValue::Stretch => "Stretch",
            QuickValue::Fit => "Fit",
            QuickValue::Integer => "Integer",
            QuickValue::Mix => "Mix",
            QuickValue::Nintendo => "Nintendo",
            QuickValue::Xbox => "Xbox",
            QuickValue::TiltMissing => "Not found",
            QuickValue::TiltSetUp => "Set up",
            QuickValue::TiltReady => "Ready",
            QuickValue::TiltHoldLevel => "Hold level",
            QuickValue::TiltRight => "Tilt right",
            QuickValue::TiltFailed => "Try again",

        }
    }

    pub fn settings_text(self)-> &'static str {
        if let Some(n)=(0..10).find(|&n|Self::level(n)==self || Self::temperature(n)==self) {
            ["0%","11%","22%","33%","44%","56%","67%","78%","89%","100%"][n as usize]
        } else {self.text()}
    }

    pub fn temperature(n: u8) -> QuickValue {
        [Self::Warm0,Self::Warm1,Self::Warm2,Self::Warm3,Self::Warm4,Self::Warm5,Self::Warm6,Self::Warm7,Self::Warm8,Self::Warm9][n.min(9) as usize]
    }

    pub fn level(n: u8) -> QuickValue {
        QuickValue::LEVELS[usize::from(n).min(QuickValue::LEVELS.len() - 1)]
    }

    pub fn speed(quarters: u8) -> Option<QuickValue> {
        match quarters {
            0 => Some(QuickValue::Off),
            6 => Some(QuickValue::Speed1_5),
            8 => Some(QuickValue::Speed2),
            12 => Some(QuickValue::Speed3),
            16 => Some(QuickValue::Speed4),
            24 => Some(QuickValue::Speed6),
            _ => None,
        }
    }

    pub fn flag(on: bool) -> QuickValue {
        if on { QuickValue::On } else { QuickValue::Off }
    }
}

pub const QUICK_PITCH: f32 = 54.0;
pub const MENU_HINT_H: u32 = 32;
pub const QUICK_VISIBLE_ROWS: usize = 5;
pub const QUICK_EDGE: f32 = 96.0;
pub const QUICK_LABEL_X: f32 = 96.0;
const POINTER_SCALE: usize = 4;
const POINTER: [&str; 11] = [
    "X.......", "XX......", "XoX.....", "XooX....", "XoooX...", "XooooX..", "XoooX...", "XooX....",
    "XoX.....", "XX......", "X.......",
];
const POINTER_BLEED: u32 = 4;

const TYPE_DROP: f32 = 1.0;
const CARET_GAP: f32 = 14.0;
pub(crate) const LEGEND_Y: f32 = OUT_H as f32 - MOUTH_H - MENU_HINT_H as f32 - 12.0;
const DIM_INK: [u8; 3] = [0x9a, 0x9a, 0xa4];
const DESCRIPTION_PX: f32 = 16.0;
const DESCRIPTION_GAP: f32 = 8.0;
const WARNING_PX: f32 = 22.0;
const WARNING_GAP: u32 = 10;

pub fn quick_label_face(row: QuickRow, lit: bool) -> UndoFace {
    if crate::menu_grid::is_page(row.page()) {return crate::menu_grid::tile_face(row,lit);}
    quick_text_face(&menu_sentence_case(row.label()), if lit { MENU_INK } else { DIM_INK }, if lit { text::Role::Focus } else { text::Role::Menu })
}

fn cap_centre(label: &fontdue::Font, h: u32) -> f32 {
    match label.horizontal_line_metrics(MENU_PX) {
        Some(v) => {
            (h as f32 - v.new_line_size) / 2.0 + v.ascent
                - label.metrics('H', MENU_PX).height as f32 / 2.0
        }
        None => h as f32 / 2.0,
    }
}

pub fn quick_pointer_face() -> UndoFace {
    let s = POINTER_SCALE;
    let w = POINTER[0].len() * s;
    let h = (MENU_H + 2 * POINTER_BLEED) as usize;
    let centre = match text::font(text::Role::Focus) {
        Some(label) => cap_centre(label, MENU_H),
        None => MENU_H as f32 / 2.0,
    } + POINTER_BLEED as f32;
    let tip = POINTER.len() / 2 * s + s / 2;
    let top = (centre - tip as f32).round() as usize;
    let mut rgba = vec![0u8; w * h * 4];
    for (y, row) in POINTER.iter().enumerate() {
        for (x, _) in row.chars().enumerate().filter(|(_, ch)| *ch != '.') {
            for py in top + y * s..top + (y + 1) * s {
                for px in x * s..(x + 1) * s {
                    let at = (py * w + px) * 4;
                    rgba[at..at + 4].copy_from_slice(&[
                        MENU_INK[0],
                        MENU_INK[1],
                        MENU_INK[2],
                        0xff,
                    ]);
                }
            }
        }
    }
    UndoFace {
        rgba,
        w: w as u32,
        h: h as u32,
    }
}

pub fn quick_value_face(text: &str, lit: bool) -> UndoFace {
    quick_text_face(text, if lit { MENU_INK } else { DIM_INK }, quick_value_role(text, lit))
}
fn quick_value_role(text: &str, lit: bool) -> text::Role {
    if text.chars().next().is_some_and(|c| c.is_ascii_digit()) || text.contains(':') { text::Role::Value }
        else if lit { text::Role::Focus } else { text::Role::Menu }
}
/// The smallest blank between a settings label and its value, in pixels.
pub const VALUE_GAP: f32 = 16.0;
/// A value no wider than `max_width` of ink: as `quick_value_face`, set smaller only if it must be.
fn quick_value_face_within(text: &str, lit: bool, max_width: f32) -> UndoFace {
    quick_text_face_within(text, if lit { MENU_INK } else { DIM_INK }, quick_value_role(text, lit), max_width.max(40.0))
}

fn binding_button(key:&str)->Option<ButtonLegend> {
    Some(match key.trim().to_ascii_uppercase().as_str() {
            "A"=>ButtonLegend::A,"B"=>ButtonLegend::B,"X"=>ButtonLegend::X,"Y"=>ButtonLegend::Y,
            "UP"=>ButtonLegend::Up,"DOWN"=>ButtonLegend::Down,"LEFT"=>ButtonLegend::Left,"RIGHT"=>ButtonLegend::Right,
            "VOLDOWN"=>ButtonLegend::VolumeDown,"VOLUP"=>ButtonLegend::VolumeUp,
            "START"=>ButtonLegend::Start,"SEL"|"SELECT"=>ButtonLegend::Select,"MENU"=>ButtonLegend::Menu,
            "L"=>ButtonLegend::L,"R"=>ButtonLegend::R,"L1"=>ButtonLegend::L1,"R1"=>ButtonLegend::R1,"L2"=>ButtonLegend::L2,"R2"=>ButtonLegend::R2,
            _=>return None,
        })
}

/// Native keycaps for physical mappings; prose remains readable while recording.
pub fn quick_binding_face(value:&str,lit:bool,warning:bool)->UndoFace {
    let mut parts=Vec::new();
    if warning {
        let icon=crate::icon_face(Icon::Alert,22.0,[255,190,105]);
        parts.push(UndoFace{rgba:icon.rgba,w:icon.w,h:icon.h});
    }
    for (i,key) in value.split('+').enumerate() {
        let Some(which)=binding_button(key) else {
            return if warning{quick_warning_value_face(value,lit)}else{quick_value_face(value,lit)};
        };
        if i>0 {parts.push(inline_text("+",lit,24.0));}
        parts.push(controller_button_face(which,32));
    }
    let w=parts.iter().map(|p|p.w+6).sum::<u32>()+2*MENU_PAD;
    let h=MENU_H;
    let mut face=UndoFace{rgba:vec![0;(w*h*4)as usize],w,h};
    let mut x=MENU_PAD;
    for p in parts {parent_blit(&mut face,&p,x as f32,(h.saturating_sub(p.h)/2)as f32);x+=p.w+6;}
    face
}

// Text stays text; only physical device tokens become native keycaps.
fn inline_text(value:&str,lit:bool,px:f32)->UndoFace {
    let face=bounded_menu_face(value,text::Role::Menu,if lit{MENU_INK}else{DIM_INK},600.0,px);
    let w=face.w.saturating_sub(2*MENU_PAD);
    let mut rgba=vec![0;(w*face.h*4)as usize];
    for y in 0..face.h {let a=((y*face.w+MENU_PAD)*4)as usize;let b=(y*w*4)as usize;rgba[b..b+(w*4)as usize].copy_from_slice(&face.rgba[a..a+(w*4)as usize]);}
    UndoFace{rgba,w,h:face.h}
}

pub fn reference_binding_face(value:&str,max_w:f32)->UndoFace {
    if value=="Volume buttons" {return reference_binding_face("VOLDOWN / VOLUP",max_w);}
    let mut tokens=Vec::<String>::new();
    let mut word=String::new();
    for c in value.chars().chain(std::iter::once(' ')) {
        if c.is_alphanumeric() || c=='-' {word.push(c);} else {
            if !word.is_empty(){tokens.push(std::mem::take(&mut word));}
            if !c.is_whitespace(){tokens.push(c.to_string());}
        }
    }
    if !tokens.iter().any(|t|binding_button(t).is_some()) {return bounded_menu_face(value,text::Role::Value,MENU_INK,max_w,26.0);}
    for size in (20..=32).rev() {
        let parts:Vec<_>=tokens.iter().map(|token|match binding_button(token) {
            Some(button)=>controller_button_face(button,size),
            None=>inline_text(token,true,size as f32*0.75),
        }).collect();
        let width=parts.iter().map(|p|p.w).sum::<u32>()+4*parts.len().saturating_sub(1)as u32;
        if width as f32>max_w {
            if size>20 {continue;}
            return bounded_menu_face(value,text::Role::Value,MENU_INK,max_w,26.0);
        }
        let w=width+2*MENU_PAD;
        let mut face=UndoFace{rgba:vec![0;(w*MENU_H*4)as usize],w,h:MENU_H};
        let mut x=MENU_PAD;
        for part in parts {parent_blit(&mut face,&part,x as f32,(MENU_H.saturating_sub(part.h)/2)as f32);x+=part.w+4;}
        return face;
    }
    unreachable!()
}

pub fn carousel_name_face(label:&str,jump:bool)->UndoFace {
    let h=if jump {48}else{36};
    let px=if jump {36.0}else{26.0};
    let Some(font)=text::font(text::Role::Focus)else{return quick_value_face(label,true)};
    let layout=text::fit_preserving_case(font,label,480.0,1,px,px);
    let w=layout.lines.iter().map(|s|text::line_width(font,s,layout.px,layout.tracking)).fold(0.0,f32::max).ceil()as u32+2*MENU_PAD;
    let mut rgba=vec![0;(w*h*4)as usize];
    text::draw_centred(&mut rgba,w,h,&layout,[255,255,255]);
    UndoFace{rgba,w,h}
}

pub fn quick_heading_face(label: &str) -> UndoFace {
    let label=menu_sentence_case(label);let h=crate::expressive::TITLE_H as u32;
    let Some(font)=text::font(text::Role::Display) else {return UndoFace{rgba:vec![],w:0,h};};
    let width=if label=="Display & appearance" {380.0}else{260.0};
    let layout=text::fit_preserving_case(font,&label,width,1,32.0,24.0);
    let w=layout.lines.iter().map(|line|text::line_width(font,line,layout.px,layout.tracking)).fold(0.0,f32::max).ceil() as u32+2*MENU_PAD;
    let mut rgba=vec![0;(w*h*4)as usize];text::draw_centred(&mut rgba,w,h,&layout,MENU_INK);UndoFace{rgba,w,h}
}

pub fn quick_warning_value_face(text: &str, lit: bool) -> UndoFace {
    let words = quick_value_face(text, lit);
    let (Some((cov, iw, ih)), Some(label)) = (
        crate::icon::icon_coverage(Icon::Alert, WARNING_PX),
        text::label_font(),
    ) else {
        return words;
    };
    let (w, h) = (iw + WARNING_GAP + words.w, words.h);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let top = (cap_centre(label, h) - ih as f32 / 2.0).round().max(0.0) as u32;
    blit(
        &mut rgba,
        w,
        &words.rgba,
        words.w,
        words.h,
        iw + WARNING_GAP,
        0,
    );
    for gy in 0..ih.min(h.saturating_sub(top)) {
        for gx in 0..iw {
            let a = cov[(gy * iw + gx) as usize];
            if a == 0 {
                continue;
            }
            let at = (((top + gy) * w + MENU_PAD + gx) * 4) as usize;
            rgba[at..at + 4].copy_from_slice(&[WARNING_INK[0], WARNING_INK[1], WARNING_INK[2], a]);
        }
    }
    UndoFace { rgba, w, h }
}

fn quick_text_face(label: &str, colour: [u8; 3], role: text::Role) -> UndoFace {
    quick_text_face_within(label, colour, role, f32::INFINITY)
}

fn quick_text_face_within(label: &str, colour: [u8; 3], role: text::Role, max_width: f32) -> UndoFace {
    let Some(font) = text::font(role) else {
        return UndoFace {
            rgba: Vec::new(),
            w: 0,
            h: 0,
        };
    };
    let mut layout = text::Layout { lines: vec![label.to_string()],
        px: if role == text::Role::Display { MENU_PX } else { 26.0 }, tracking: 0.0, role };
    let set = text::line_width(font, label, layout.px, 0.0);
    if set > max_width { layout.px *= max_width / set; }
    let w = set.min(max_width).ceil() as u32 + 2 * MENU_PAD;
    let mut rgba = vec![0u8; (w * MENU_H * 4) as usize];
    text::draw_centred(&mut rgba, w, MENU_H, &layout, colour);
    UndoFace { rgba, w, h: MENU_H }
}

pub fn quick_caret_face(right: bool) -> UndoFace {
    // Small vector chevrons avoid adding glyphs to the symbols-font subset.
    let (w, h) = (14, MENU_H);
    let mut rgba = vec![0; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let px = if right { x as f32 + 0.5 } else { w as f32 - x as f32 - 0.5 };
            let py = y as f32 + 0.5;
            let distance = |ay: f32, by: f32| {
                let (dx, dy) = (6.0, by - ay);
                let t = (((px - 4.0) * dx + (py - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
                ((px - 4.0 - t * dx).powi(2) + (py - ay - t * dy).powi(2)).sqrt()
            };
            let a = ((1.9 - distance(14.0, 20.0).min(distance(26.0, 20.0))).clamp(0.0, 1.0) * 255.0).round() as u8;
            let at = ((y * w + x) * 4) as usize;
            rgba[at..at+4].copy_from_slice(&[MENU_INK[0], MENU_INK[1], MENU_INK[2], a]);
        }
    }
    UndoFace { rgba, w, h }
}

pub fn quick_legend_faces(ink: [u8; 3]) -> [UndoFace; 8] {
    let hint = Some(ink);
    [
        with_hint(button_face(ButtonLegend::B), "Back", hint, true),
        with_hint(
            button_pair(ButtonLegend::Left, ButtonLegend::Right),
            "Change",
            hint,
            false,
        ),
        with_hint(button_face(ButtonLegend::A), "Select", hint, false),
        with_hint(button_face(ButtonLegend::B), "Resume", hint, true),
        with_hint(button_face(ButtonLegend::X), "Restart", hint, false),
        with_hint(button_face(ButtonLegend::A), "Set", hint, false),
        with_hint(button_face(ButtonLegend::X), "Clear", hint, false),
        with_hint(button_face(ButtonLegend::Y), "Reset All", hint, true),
    ]
}

/// Sound uses the same bitmap buttons and typography as the other menus.
/// Back goes on the left; Forget and Connect/Select/Change on the right.
/// Screenshot controls use the same final-size keycaps as settings.
pub fn gallery_button_legends() -> Vec<UndoFace> {
    crate::SHOT_HINTS.iter().map(|&(key,label)| {
        let button=match key {
            "A"=>button_face(ButtonLegend::A), "B"=>button_face(ButtonLegend::B),
            "Y"=>button_face(ButtonLegend::Y), "SELECT"=>button_face(ButtonLegend::Select),
            _=>direction_pad_face(),
        };
        with_hint(button,label,Some([246,244,239]),true)
    }).collect()
}

fn direction_pad_face() -> UndoFace {
    let h=MENU_HINT_H;let mut rgba=vec![0;(h*h*4)as usize];
    let tri=|x:f32,y:f32,points:[(f32,f32);3]| {
        let side=|a:(f32,f32),b:(f32,f32)|(x-b.0)*(a.1-b.1)-(a.0-b.0)*(y-b.1);
        let d=[side(points[0],points[1]),side(points[1],points[2]),side(points[2],points[0])];
        !(d.iter().any(|&v|v<0.0)&&d.iter().any(|&v|v>0.0))
    };
    for y in 0..h {for x in 0..h {
        let (mut cover,mut ink)=(0u32,0u32);
        for sy in 0..4 {for sx in 0..4 {
            let px=x as f32+(sx as f32+0.5)/4.0;let py=y as f32+(sy as f32+0.5)/4.0;
            let inside=((11.0..=21.0).contains(&px)&&(2.0..=30.0).contains(&py)) || ((2.0..=30.0).contains(&px)&&(11.0..=21.0).contains(&py));
            if inside {cover+=1;if [ [(16.0,4.0),(12.5,9.0),(19.5,9.0)],[(16.0,28.0),(12.5,23.0),(19.5,23.0)],[(4.0,16.0),(9.0,12.5),(9.0,19.5)],[(28.0,16.0),(23.0,12.5),(23.0,19.5)] ].iter().any(|&t|tri(px,py,t)){ink+=1;}}
        }}
        if cover>0 {let at=((y*h+x)*4)as usize;for c in 0..3{rgba[at+c]=(([224,227,232][c]*(cover-ink)+[34,37,42][c]*ink)/cover)as u8;}rgba[at+3]=(cover*255/16)as u8;}
    }}
    UndoFace{rgba,w:h,h}
}

pub fn sound_button_legends(ink: [u8; 3]) -> [UndoFace; 5] {
    let ink = Some(ink);
    [
        with_hint(button_face(ButtonLegend::B), "Back", ink, true),
        with_hint(button_face(ButtonLegend::A), "Connect", ink, false),
        with_hint(button_face(ButtonLegend::Y), "Forget", ink, false),
        with_hint(button_face(ButtonLegend::A), "Select", ink, false),
        with_hint(
            button_pair(ButtonLegend::Left, ButtonLegend::Right),
            "Change",
            ink,
            false,
        ),
    ]
}

pub const SHOW_PASSWORD_FOOTER: u8 = 13;
pub const HIDE_PASSWORD_FOOTER: u8 = 14;
pub const SELECTOR_FOOTER: u8 = 15;

/// Settings share the production bitmap legends and footer typography.
pub fn parent_button_legends(page: u8, ink: [u8; 3]) -> Vec<UndoFace> {
    let hint = Some(ink);
    match page {
        SELECTOR_FOOTER => {
            // Keep the D-pad visible beside the centred download progress pill.
            let pair=button_pair(ButtonLegend::Left,ButtonLegend::Right);
            let w=pair.w+HINT_EDGE;let h=MENU_HINT_H;
            let mut rgba=vec![0;(w*h*4)as usize];
            blit(&mut rgba,w,&pair.rgba,pair.w,pair.h,0,h.saturating_sub(pair.h)/2);
            vec![with_hint(button_face(ButtonLegend::B),"Back",hint,true),UndoFace{rgba,w,h}]
        },
        SHOW_PASSWORD_FOOTER | HIDE_PASSWORD_FOOTER => vec![
            with_hint(button_face(ButtonLegend::B), "Back", hint, true),
            with_hint(button_face(ButtonLegend::A),
                if page == SHOW_PASSWORD_FOOTER { "Show" } else { "Hide" }, hint, false),
        ],
        10 => vec![with_hint(button_face(ButtonLegend::Select), "Delete", hint, true)],
        11 => vec![
            with_hint(button_face(ButtonLegend::B), "Back", hint, true),
            with_hint(button_pair(ButtonLegend::Left,ButtonLegend::Right), "Method", hint, false),
            with_hint(button_face(ButtonLegend::A), "Set", hint, false),
        ],
        9 => vec![
            with_hint(button_face(ButtonLegend::Select), "Delete", hint, true),
            with_hint(button_face(ButtonLegend::Start), "Done", hint, false),
        ],
        8 | 12 => vec![
            with_hint(button_face(ButtonLegend::Menu), "Cancel", hint, true),
            with_hint(button_face(ButtonLegend::Select), "Delete", hint, false),
            with_hint(button_face(ButtonLegend::Start), "Done", hint, false),
        ],
        7 => vec![with_hint(button_face(ButtonLegend::B), "Back", hint, true)],
        6 => vec![
            with_hint(button_face(ButtonLegend::B), "Back", hint, true),
            with_hint(button_pair(ButtonLegend::Left, ButtonLegend::Right), "Page", hint, false),
        ],
        1 => vec![
            with_hint(button_face(ButtonLegend::Menu), "Cancel", hint, true),
            with_hint(button_face(ButtonLegend::Select), "Delete", hint, false),
        ],
        2 => vec![
            with_hint(button_face(ButtonLegend::B), "Games", hint, true),
            with_hint(button_face(ButtonLegend::A), "Parents", hint, false),
        ],
        5 => vec![
            with_hint(button_face(ButtonLegend::B), "Exit game", hint, true),
            with_hint(button_face(ButtonLegend::A), "Continue", hint, false),
        ],
        4 => vec![
            with_hint(button_face(ButtonLegend::B), "Cancel", hint, true),
            with_hint(button_face(ButtonLegend::A), "Again to remove", hint, false),
        ],
        3 => vec![
            with_hint(button_face(ButtonLegend::B), "Back", hint, true),
            with_hint(button_face(ButtonLegend::A), "Change", hint, false),
        ],
        _ => vec![
            with_hint(button_face(ButtonLegend::B), "Back", hint, true),
            with_hint(button_pair(ButtonLegend::Left, ButtonLegend::Right), "Change", hint, false),
            with_hint(button_face(ButtonLegend::A), "Select", hint, false),
        ],
    }
}

/// Transparent parent menu raster, using the standard menu type, pointer,
/// spacing, carets and bitmap footer. The app draws its normal menu ground.
pub fn parent_settings_face(rows: &[(String, String, bool)], selected: usize,
    footer: u8, status: &str) -> UndoFace {
    parent_settings_face_with_space(rows, selected, footer, status, 0.0)
}

pub fn parent_settings_face_with_space(rows: &[(String, String, bool)], selected: usize,
    footer: u8, status: &str, reserve: f32) -> UndoFace {
    parent_settings_face_on(Canvas::FRAMED, rows, selected, footer, status, reserve)
}
pub fn parent_settings_face_on(canvas: Canvas, rows: &[(String,String,bool)], selected: usize, footer: u8, status: &str, reserve: f32) -> UndoFace {
    parent_settings_face_render(canvas,rows,selected,footer,status,reserve,true)
}
pub fn parent_settings_face_animated_on(canvas: Canvas, rows: &[(String,String,bool)], selected: usize, footer: u8, status: &str, reserve: f32) -> UndoFace {
    parent_settings_face_render(canvas,rows,selected,footer,status,reserve,false)
}
/// Network rows reserve a signal icon and preserve the SSID's exact case.
pub fn wifi_settings_face_on(canvas: Canvas, rows: &[(String,String,bool)], selected: usize, first_network: usize, signals: &[u8]) -> UndoFace {
    let mut labels = rows.to_vec();
    for row in labels.iter_mut().skip(first_network).take(signals.len()) { row.0.clear(); }
    let mut face = parent_settings_face_animated_on(canvas, &labels, selected, 0, "", 0.0);
    let visible = rows.len().min(QUICK_VISIBLE);
    let start = selected.saturating_sub(visible/2).min(rows.len().saturating_sub(visible));
    for (i, (name, value, _)) in rows.iter().enumerate().skip(start).take(visible).filter(|(i,_)| *i>=first_network && *i<first_network+signals.len()) {
        let lit=i==selected; let ink=if lit {MENU_INK}else{DIM_INK};
        let y=crate::expressive::ROW_TOP+(i-start) as f32*QUICK_PITCH+TYPE_DROP;
        let icon=wifi_signal_face(signals.get(i-first_network).copied().unwrap_or(1),ink);
        parent_blit(&mut face,&icon,QUICK_LABEL_X,y+6.0);
        if let Some(font)=text::font(if lit {text::Role::Focus}else{text::Role::Menu}) {
            let reserved=quick_value_face(value,lit).w as f32;
            let width=(canvas.w-2.0*QUICK_EDGE-34.0-reserved-16.0).max(80.0);
            let layout=text::fit_preserving_case(font,name,width,1,26.0,26.0);
            let w=layout.lines.first().map_or(0.0,|line|text::line_width(font,line,layout.px,layout.tracking)).ceil() as u32+2*MENU_PAD;
            let mut label=UndoFace{rgba:vec![0;(w*MENU_H*4)as usize],w,h:MENU_H};
            text::draw_centred(&mut label.rgba,w,MENU_H,&layout,ink);
            parent_blit(&mut face,&label,QUICK_LABEL_X+34.0-MENU_PAD as f32,y);
        }
    }
    // The last fixed row opens the file-sharing page.
    let disclosure = first_network.saturating_sub(1);
    if disclosure >= start && disclosure < start + visible {
        let caret = quick_caret_face(true);
        parent_blit(&mut face, &caret, canvas.w - QUICK_EDGE - caret.w as f32,
            crate::expressive::ROW_TOP + (disclosure-start) as f32 * QUICK_PITCH + TYPE_DROP);
    }
    face
}
pub fn wifi_signal_face(bars:u8,ink:[u8;3])->UndoFace {
    let mut paths=String::from(r#"<circle cx="14" cy="21" r="1.6"/>"#);
    for (level,path) in [(1,"M9.8 16.8Q14 13.6 18.2 16.8"),(2,"M6 12.8Q14 6.8 22 12.8"),(3,"M2.3 8.8Q14 .2 25.7 8.8")] {
        if bars>=level {paths.push_str(&format!(r#"<path d="{path}" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"/>"#));}
    }
    let svg=format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28"><g fill="#{:02x}{:02x}{:02x}" color="#{:02x}{:02x}{:02x}">{paths}</g></svg>"##,ink[0],ink[1],ink[2],ink[0],ink[1],ink[2]);
    UndoFace{rgba:crate::art::render_svg(&svg,28,28).expect("Wi-Fi signal"),w:28,h:28}
}
/// Four isolated layers (dot, inner, middle, outer wave) for GPU-only animation.
pub fn wifi_connecting_face(ink: [u8; 3]) -> UndoFace {
    let paths = [r#"<circle cx="14" cy="21" r="1.6"/>"#,
        r#"<path d="M9.8 16.8Q14 13.6 18.2 16.8"/>"#,
        r#"<path d="M6 12.8Q14 6.8 22 12.8"/>"#,
        r#"<path d="M2.3 8.8Q14 .2 25.7 8.8"/>"#];
    let mut rgba = Vec::with_capacity(28 * 112 * 4);
    for (i, path) in paths.iter().enumerate() {
        let style = if i == 0 {r#"fill="currentColor""#} else {r#"fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round""#};
        let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28"><g color="#{:02x}{:02x}{:02x}" {style}>{path}</g></svg>"##, ink[0],ink[1],ink[2]);
        rgba.extend(crate::art::render_svg(&svg, 28, 28).expect("Wi-Fi layer"));
    }
    UndoFace { rgba, w: 28, h: 112 }
}

fn parent_settings_face_render(canvas: Canvas, rows: &[(String,String,bool)], selected: usize, footer: u8, status: &str, reserve: f32, switches: bool) -> UndoFace {
    let width=canvas.w as u32;
    let mut face = parent_footer_face_on(canvas,footer,rows.get(selected).is_some_and(|r|r.2));
    let visible = rows.len().min(if reserve>0.0 {3}else{QUICK_VISIBLE});
    let start = selected.saturating_sub(visible / 2).min(rows.len().saturating_sub(visible));
    let top = crate::expressive::ROW_TOP;
    crate::expressive::raster_menu_rows(&mut face, top, QUICK_PITCH, visible, switches.then_some(selected - start));
    let pad = MENU_PAD as f32;
    let right = width as f32 - QUICK_EDGE;
    for (i, (label, value, adjustable)) in rows.iter().enumerate().skip(start).take(visible) {
        let lit = i == selected;
        let y = top + (i - start) as f32 * QUICK_PITCH + TYPE_DROP;
        let label_face = parent_label_face(label, lit, !value.is_empty(), width);
        parent_blit(&mut face, &label_face, QUICK_LABEL_X - pad, y);
        if (label=="Change Device code" && value.is_empty()) || value=="›" {
            let caret=quick_caret_face(true);
            parent_blit(&mut face,&caret,right-caret.w as f32,y);continue;
        }
        if value.is_empty() { continue; }
        if let Some(fraction)=crate::setting_slider(label,value) {
            if switches {let slider=crate::slider_face(fraction);parent_blit(&mut face,&slider,right-crate::MENU_SLIDER_SPAN-pad,y);}
            let percentage=format!("{}%",(fraction*100.0).round()as u32);
            let value=quick_value_face(&percentage,lit);parent_blit(&mut face,&value,right+pad-value.w as f32,y);continue;
        }
        let toggle = matches!(value.as_str(), "On" | "Off");
        if toggle && !switches {continue;}
        let value = if toggle { crate::toggle_face(value == "On", lit) }
            else if label == "Password" {
                let available = (right - QUICK_LABEL_X - label_face.w as f32 - 16.0).max(1.0);
                let (ink, role) = if lit { (MENU_INK, text::Role::Focus) } else { (DIM_INK, text::Role::Menu) };
                quick_text_face_within(value, ink, role, available)
            } else if lit && *adjustable && label == "Download for" {
                // Reserve a real gap after the label and room for both chevrons.
                let available=(right-QUICK_LABEL_X-label_face.w as f32+2.0*pad
                    -2.0*quick_caret_face(true).w as f32-2.0*CARET_GAP-16.0).max(80.0);
                quick_text_face_within(value,MENU_INK,text::Role::Focus,available)
            } else if lit && *adjustable { quick_value_face(value, lit) }
            else {
                // The lit label is set larger; a long value shrinks to keep a gap after it.
                quick_value_face_within(value, lit, right - QUICK_LABEL_X - label_face.w as f32 + 2.0 * pad - VALUE_GAP)
            };
        if toggle {
            parent_blit(&mut face, &value, right + pad - value.w as f32, y);
            continue;
        }
        if lit && *adjustable {
            let left = quick_caret_face(false);
            let next = quick_caret_face(true);
            let rx = right - next.w as f32;
            let vx = rx - CARET_GAP + pad - value.w as f32;
            parent_blit(&mut face, &next, rx, y);
            parent_blit(&mut face, &value, vx, y);
            parent_blit(&mut face, &left, vx + pad - CARET_GAP - left.w as f32, y);
        } else {
            parent_blit(&mut face, &value, right + pad - value.w as f32, y);
        }
    }
    if switches && rows.len()>visible {
        let mut bar=vec![];crate::expressive::draw_scrollbar(canvas,top,visible,rows.len(),start as f32,&mut bar);
        for draw in bar {if let Draw::RoundRect{x,y,w,h,radius,colour}=draw {crate::expressive::raster_round(&mut face,x,y,w,h,radius,colour);}}
    }
    if !status.is_empty() {
        let description = quick_description_face(&[status]);
        parent_blit(&mut face, &description, (width - description.w) as f32 / 2.0,
            LEGEND_Y - description.h as f32 - DESCRIPTION_GAP);
    }
    face
}

pub fn parent_footer_face(page: u8, adjustable: bool) -> UndoFace {
    parent_footer_face_on(Canvas::FRAMED,page,adjustable)
}
pub fn parent_footer_face_on(canvas: Canvas, page: u8, adjustable: bool) -> UndoFace {
    let width=canvas.w as u32;
    let mut face = UndoFace { rgba: vec![0; (width * OUT_H * 4) as usize], w: width, h: OUT_H };
    let mut hints = parent_button_legends(page, MENU_INK);
    if page==12 {if let Some(done)=hints.last_mut() {for pixel in done.rgba.chunks_exact_mut(4) {pixel[3]=(u16::from(pixel[3])*80/255)as u8;}}}
    parent_blit(&mut face, &hints[0], 16.0, LEGEND_Y);
    let right: Vec<_> = if page == 0 {
        vec![&hints[if adjustable { 1 } else { 2 }]]
    } else { hints[1..].iter().collect() };
    let total = right.iter().map(|h| h.w - HINT_EDGE).sum::<u32>()
        + 16 * right.len().saturating_sub(1) as u32;
    let mut x = width.saturating_sub(16 + total);
    for hint in right {
        parent_blit(&mut face, hint, x as f32, LEGEND_Y);
        x += hint.w - HINT_EDGE + 16;
    }
    face
}
pub fn kid_time_text(seconds: u64) -> String {
    if seconds == 0 { return "Time is up".into(); }
    if seconds < 60 { return "Less than a minute left".into(); }
    let minutes = seconds.div_ceil(60);
    if minutes >= 60 {
        let (hours, mins) = (minutes / 60, minutes % 60);
        if mins != 0 { return format!("{hours} h {mins} min left"); }
        return format!("{hours} hour{} left", if hours == 1 { "" } else { "s" });
    }
    format!("{minutes} minute{} left", if minutes == 1 { "" } else { "s" })
}

/// One quiet line of remaining time and a bar, above the native menu footer.
pub fn kid_time_meter(seconds: u64, budget: u64) -> UndoFace {kid_time_meter_on(seconds,budget,false)}
pub fn kid_time_meter_on(seconds: u64, budget: u64, light: bool) -> UndoFace {
    let label=kid_time_text(seconds);
    let font=text::font(text::Role::Value).expect("time meter font");
    let width=(text::line_width(font,&label,20.0,0.0).ceil()as u32+80).clamp(240,520);
    crate::filled_meter_face(&label,None,seconds.min(budget)as f32/budget.max(1)as f32,light,width,44)
}

fn parent_label_face(label: &str, lit: bool, has_value: bool, width: u32) -> UndoFace {
    let Some(font) = text::font(if lit { text::Role::Focus } else { text::Role::Menu }) else { return quick_value_face(label, lit); };
    let max = if has_value { width as f32 - 290.0 } else { width as f32 - 160.0 };
    let layout = text::fit_preserving_case(font, &menu_sentence_case(label), max, 1, 26.0, 26.0);
    let width = layout.lines.first().map_or(0.0, |line|
        text::line_width(font, line, layout.px, layout.tracking)).ceil() as u32 + 2 * MENU_PAD;
    let mut rgba = vec![0; (width * MENU_H * 4) as usize];
    text::draw_centred(&mut rgba, width, MENU_H, &layout, if lit { MENU_INK } else { DIM_INK });
    UndoFace { rgba, w: width, h: MENU_H }
}
fn parent_blit(dst: &mut UndoFace, src: &UndoFace, x: f32, y: f32) {
    let (left, top) = (x.round().max(0.0) as u32, y.round().max(0.0) as u32);
    for yy in 0..src.h.min(dst.h.saturating_sub(top)) {
        for xx in 0..src.w.min(dst.w.saturating_sub(left)) {
            let s = ((yy * src.w + xx) * 4) as usize;
            let d = (((top + yy) * dst.w + left + xx) * 4) as usize;
            let a = u32::from(src.rgba[s + 3]);
            let behind = u32::from(dst.rgba[d + 3]) * (255 - a) / 255;
            let alpha = a + behind;
            if alpha == 0 { continue; }
            for c in 0..3 {
                dst.rgba[d + c] = ((u32::from(src.rgba[s + c]) * a
                    + u32::from(dst.rgba[d + c]) * behind) / alpha) as u8;
            }
            dst.rgba[d + 3] = alpha as u8;
        }
    }
}

pub fn sound_forget_confirmation() -> UndoFace {
    with_hint(
        button_face(ButtonLegend::Y),
        "Press again to forget",
        Some(MENU_INK),
        true,
    )
}

pub fn quick_text_centre() -> f32 {
    text::font(text::Role::Focus)
        .map(|f| cap_centre(f, MENU_H))
        .unwrap_or(MENU_H as f32 / 2.)
}

pub fn quick_description_face(lines: &[&str]) -> UndoFace {
    let Some(font) = text::font(text::Role::Detail) else {
        return UndoFace {
            rgba: Vec::new(),
            w: 0,
            h: 0,
        };
    };
    let line_h = (DESCRIPTION_PX * 1.4).ceil() as u32;
    let faces: Vec<(Vec<u8>, u32)> = lines
        .iter()
        .map(|line| {
            let layout = text::fit_preserving_case(font, line, OUT_W as f32, 1, DESCRIPTION_PX, DESCRIPTION_PX);
            let w = text::line_width(font, &layout.lines[0], layout.px, layout.tracking).ceil()
                as u32
                + 2;
            let mut rgba = vec![0u8; (w * line_h * 4) as usize];
            text::draw_centred(&mut rgba, w, line_h, &layout, DIM_INK);
            (rgba, w)
        })
        .collect();
    let w = faces.iter().map(|(_, w)| *w).max().unwrap_or(0);
    let h = line_h * faces.len() as u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for (i, (face, fw)) in faces.iter().enumerate() {
        crate::plate::blit(
            &mut rgba,
            w,
            face,
            *fw,
            line_h,
            (w - fw) / 2,
            i as u32 * line_h,
        );
    }
    UndoFace { rgba, w, h }
}

/// Cancel, Swap, Choose and Cart Studio.
pub fn core_button_legends() -> Vec<UndoFace> {
    vec![
        with_hint(button_face(ButtonLegend::B), "Cancel", None, true),
        with_hint(
            button_pair(ButtonLegend::Left, ButtonLegend::Right),
            "Swap",
            None,
            true,
        ),
        with_hint(button_face(ButtonLegend::A), "Choose", None, false),
        with_hint(button_face(ButtonLegend::Select), "Cart Studio", None, true),
    ]
}

/// Cancel, Mode, Swap, Link, OK, Back, End Link.
pub fn link_button_legends(ink: [u8; 3]) -> Vec<UndoFace> {
    let hint = Some(ink);
    vec![
        with_hint(button_face(ButtonLegend::B), "Cancel", hint, true),
        with_hint(button_face(ButtonLegend::Select), "Mode", hint, true),
        with_hint(
            button_pair(ButtonLegend::Left, ButtonLegend::Right),
            "Swap",
            hint,
            false,
        ),
        with_hint(button_face(ButtonLegend::A), "Link", hint, false),
        with_hint(button_face(ButtonLegend::A), "OK", hint, false),
        with_hint(button_face(ButtonLegend::B), "Back", hint, true),
        with_hint(button_face(ButtonLegend::A), "End Link", hint, false),
    ]
}

pub fn repair_legends(ink: [u8; 3]) -> [UndoFace; 2] {
    prompt_legends(ink, "Not now", "Repair")
}

pub fn delete_legends(ink: [u8; 3]) -> [UndoFace; 2] {
    let hint = Some(ink);
    [
        with_hint(button_face(ButtonLegend::B), "Keep", hint, true),
        with_hint(button_face(ButtonLegend::X), "Delete", hint, false),
    ]
}

pub fn prompt_legends(ink: [u8; 3], no: &str, yes: &str) -> [UndoFace; 2] {
    let hint = Some(ink);
    [
        with_hint(button_face(ButtonLegend::B), no, hint, true),
        with_hint(button_face(ButtonLegend::A), yes, hint, false),
    ]
}

/// `hint_on_right` puts the word after the button, for a legend parked on the left of the footer.
pub(crate) fn with_hint(button: UndoFace, label: &str, ink: Option<[u8; 3]>, hint_on_right: bool) -> UndoFace {
    let word = match ink {
        Some(ink) => word_ink(label, ink),
        None => word_face(label),
    };
    let w = button.w + CAP_GAP + word.w + HINT_EDGE;
    let h = MENU_HINT_H;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let text_y = h.saturating_sub(word.h) / 2;
    let (button_x, text_x) = match hint_on_right {
        true => (0, button.w + CAP_GAP),
        false => (word.w + CAP_GAP, 0),
    };
    blit(&mut rgba, w, &button.rgba, button.w, button.h, button_x, h.saturating_sub(button.h)/2);
    blit(&mut rgba, w, &word.rgba, word.w, word.h, text_x, text_y);
    UndoFace { rgba, w, h }
}

pub(crate) fn clock_legend() -> UndoFace {
    let a = with_hint(button_face(ButtonLegend::A), "Edit", Some([246,244,239]), true);
    let start = with_hint(button_face(ButtonLegend::Start), "Done", Some([246,244,239]), true);
    let w = a.w + start.w + 16;
    let mut rgba = vec![0; (w * MENU_HINT_H * 4) as usize];
    blit(&mut rgba, w, &a.rgba, a.w, a.h, 0, 0);
    blit(&mut rgba, w, &start.rgba, start.w, start.h, a.w + 16, 0);
    UndoFace { rgba, w, h: MENU_HINT_H }
}

pub(crate) fn button_face(which: ButtonLegend) -> UndoFace {
    controller_button_face(which, MENU_HINT_H)
}

/// Rasterise native vector keycaps at their final size; never enlarge a tiny PNG.
pub(crate) fn controller_button_face(which: ButtonLegend, h: u32) -> UndoFace {
    let (label, aspect) = match which {
        ButtonLegend::A => ("A",1.0), ButtonLegend::B => ("B",1.0),
        ButtonLegend::X => ("X",1.0), ButtonLegend::Y => ("Y",1.0),
        ButtonLegend::Up => ("",1.0), ButtonLegend::Down => ("",1.0),
        ButtonLegend::Left => ("",1.0), ButtonLegend::Right => ("",1.0),
        ButtonLegend::Start => ("START",2.0), ButtonLegend::Select => ("SELECT",2.2),
        ButtonLegend::Menu => ("MENU",1.9),
        ButtonLegend::VolumeDown => ("−",1.0), ButtonLegend::VolumeUp => ("+",1.0),
        ButtonLegend::L => ("L",1.0), ButtonLegend::R => ("R",1.0),
        ButtonLegend::L1 => ("L1",1.2), ButtonLegend::R1 => ("R1",1.2),
        ButtonLegend::L2 => ("L2",1.2), ButtonLegend::R2 => ("R2",1.2),
    };
    let w = (h as f32 * aspect).round() as u32;
    let mut rgba = vec![0; (w*h*4) as usize];
    let radius = (h as f32-4.0)/2.0;
    for y in 0..h { for x in 0..w {
        let mut coverage = 0u32;
        for sy in 0..4 { for sx in 0..4 {
            let px=x as f32+(sx as f32+0.5)/4.0;
            let py=y as f32+(sy as f32+0.5)/4.0;
            let cx=px.clamp(2.0+radius,w as f32-2.0-radius);
            let cy=h as f32/2.0;
            if (px-cx).powi(2)+(py-cy).powi(2)<=radius*radius {coverage+=1;}
        }}
        let at=((y*w+x)*4) as usize;
        rgba[at..at+4].copy_from_slice(&[224,227,232,(coverage*255/16) as u8]);
    }}
    if matches!(which,ButtonLegend::Up|ButtonLegend::Down|ButtonLegend::Left|ButtonLegend::Right) {
        for y in 0..h {for x in 0..w {
            let mut coverage=0u32;
            for sy in 0..4 {for sx in 0..4 {
                let dx=(x as f32+(sx as f32+0.5)/4.0-w as f32/2.0)/h as f32;
                let dy=(y as f32+(sy as f32+0.5)/4.0-h as f32/2.0)/h as f32;
                let (u,v)=match which {ButtonLegend::Down=>(-dx,-dy),ButtonLegend::Left=>(-dy,dx),ButtonLegend::Right=>(dy,-dx),_=>(dx,dy)};
                if ((-0.23..=0.02).contains(&v)&&u.abs()<=(v+0.23)*0.85) || ((0.0..=0.23).contains(&v)&&u.abs()<=0.055) {coverage+=1;}
            }}
            let at=((y*w+x)*4) as usize;
            for (i,ink) in [34u32,37,42].iter().enumerate() {rgba[at+i]=((u32::from(rgba[at+i])*(16-coverage)+ink*coverage)/16) as u8;}
        }}
    } else if let Some(font)=text::font(text::Role::Value) {
        let px=if label.len()>2 {h as f32*0.45}else if aspect>1.0 {h as f32*0.50}else{h as f32*0.62};
        let safe_width=w as f32-h as f32*0.28;
        let px=px.min(px*safe_width/text::line_width(font,label,px,text::tracking_for(px)).max(1.0));
        let layout=text::fit_preserving_case(font,label,safe_width,1,px,px);
        text::draw_centred(&mut rgba,w,h,&layout,[34,37,42]);
    }
    UndoFace{rgba,w,h}
}

pub(crate) fn button_pair(left: ButtonLegend, right: ButtonLegend) -> UndoFace {
    let a = button_face(left);
    let b = button_face(right);
    let (aw, ah, bw, bh) = (a.w, a.h, b.w, b.h);
    let (w, h) = (aw + bw, ah.max(bh));
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    blit(&mut rgba, w, &a.rgba, aw, ah, 0, 0);
    blit(&mut rgba, w, &b.rgba, bw, bh, aw, 0);
    UndoFace { rgba, w, h }
}

pub type FacePair = [(TexId, u32, u32); 2];

pub struct QuickMenuFaces {
    pub headings: Vec<(QuickRow, (TexId, u32, u32))>,
    pub labels: Vec<[(TexId, u32, u32); 2]>,
    pub pointer: (TexId, u32, u32),
    pub values: Vec<[(TexId, u32, u32); 2]>,
    pub toggles: [[(TexId, u32, u32); 2]; 2],
    pub carets: [(TexId, u32, u32); 2],
    pub legend: [(TexId, u32); 8],
    pub legend_light: [(TexId, u32); 8],
    pub descriptions: [(TexId, u32, u32); 2],
}

pub struct QuickMenu<'a> {
    pub row: QuickRow,
    pub hidden: &'a [QuickRow],
    pub disabled: &'a [QuickRow],
    pub values: [Option<QuickValue>; QuickRow::ALL.len()],
    pub clock: Option<[(TexId, u32, u32); 2]>,
    pub wallpaper: Option<[(TexId, u32, u32); 2]>,
    pub faces: Option<&'a QuickMenuFaces>,
    pub ground: Option<(TexId, u32)>,
    pub palette: Option<[(TexId, u32, u32); 2]>,
    pub gba_bezel: Option<[(TexId, u32, u32); 2]>,
    pub gb_bezel: Option<[(TexId, u32, u32); 2]>,
    pub gbc_bezel: Option<[(TexId, u32, u32); 2]>,
    pub bezel: Option<[(TexId, u32, u32); 2]>,
    pub bound: Option<&'a [Option<FacePair>]>,
    pub description: Option<(TexId, u32, u32)>,
    pub over_game: bool,
    /// The carousel footer carries the legends, so the centred pair is not drawn.
    pub footer_legends: bool,
    /// Where the sliding footer starts. The scrim stops there so it does not darken the strip.
    pub footer_top: f32,
    pub canvas: Canvas,
}

impl QuickMenu<'_> {
    fn clip_row(&self,out:&mut Vec<Draw>,row:QuickRow,begin:usize,rect:[f32;4]) {
        if self.disabled.contains(&row) {for d in &mut out[begin..] {match d {Draw::Tex{alpha,..}|Draw::Part{alpha,..}=>*alpha*=0.45,Draw::Rect{colour,..}|Draw::RoundRect{colour,..}=>colour[3]*=0.45,_=>{}}}}
        clip_quads(out,begin,rect);
    }

    pub fn draw(&self, out: &mut Vec<Draw>) {
        self.draw_animated(crate::MenuFrame::settled(self.row, self.hidden), out);
    }

    pub fn draw_animated(&self, frame: crate::MenuFrame, out: &mut Vec<Draw>) {
        let begin = out.len();
        self.draw_content(frame, out);
        // The scene is a few existing sprites. Transform them in place: no
        // framebuffer copies, live blur, text rasterisation or texture uploads.
        let dy = (1.0 - frame.entry) * (self.canvas.h+32.0);
        let dx = frame.page_shift * (self.canvas.w - 2.0 * crate::expressive::MENU_INSET);
        for draw in &mut out[begin..] {
            if crate::expressive::is_chrome(draw) {continue;}
            match draw {
                Draw::RoundRect { x, y, colour, .. } => { *x += dx; *y += dy; colour[3] *= frame.opacity; }
                Draw::Tex { x, y, alpha, .. } => { *x += dx; *y += dy; *alpha *= frame.opacity*frame.content_opacity; }
                // Keep full-screen grounds anchored.
                Draw::Rect { y, colour, .. } => { *y += dy; colour[3] *= frame.opacity; },
                Draw::Part { x, y, alpha, .. } if *y >= 40.0 => { *x += dx; *y += dy; *alpha *= frame.opacity*frame.content_opacity; }
                Draw::Part { y, alpha, .. } => { *y += dy; *alpha *= frame.opacity; },
                _ => {}
            }
        }
        if frame.tile_origin.is_some() {
            // Clip in card space first, so off-card scroll rails cannot enter
            // the viewport as the shared container shrinks.
            clip_quads(out,begin,[crate::expressive::MENU_INSET,0.0,self.canvas.w-crate::expressive::MENU_INSET,LEGEND_Y+MENU_HINT_H as f32]);
        }

        clip_quads(out, begin, [crate::expressive::MENU_INSET, 0.0, self.canvas.w - crate::expressive::MENU_INSET, LEGEND_Y + MENU_HINT_H as f32]);
    }

    fn draw_content(&self, frame: crate::MenuFrame, out: &mut Vec<Draw>) {
        use crate::expressive::{rounded, SELECTED, MENU_INSET, ROW_H, ROW_RADIUS};
        if frame.background {
            if self.over_game {
                crate::expressive::draw_pause_surface(self.canvas, frame, self.hidden, out);
            } else {
                draw_menu_ground(self.canvas, self.ground, out);
            }
        }
        let Some(faces) = self.faces else {
            return;
        };
        if crate::menu_grid::is_page(self.row.page()) {crate::menu_grid::draw(self,frame,out);return;}
        if frame.background && !self.over_game {crate::expressive::draw_card(self.canvas,out);}
        let pause=self.row.page()==QuickRow::PLAY;
        let (right,pad)=(if pause {self.canvas.w/2.0+160.0-24.0}else{self.canvas.w-QUICK_EDGE},MENU_PAD as f32);
        let shown = self.row.shown(self.hidden);
        let (start, len) = quick_window(self.row, self.hidden);
        if len == 0 { return; }
        let top = quick_row_top_at(shown[start], self.row, self.hidden);
        let panel_y = 0.0;
        if let Some((_, (tex, w, h))) = faces.headings.iter().find(|(key, _)| !frame.outgoing && *key == self.row.page()[0]) {
            push(out,*tex,self.canvas.centred(*w as f32),panel_y,*w,*h);
        }
        // The selection travels as one shape. Keep it within the current
        // window during wraparound and scrolling so it never covers a heading.
        let focus_y = frame.focus_y.clamp(top - 2.0, top + (len - 1) as f32 * QUICK_PITCH + 2.0);
        if !frame.suppress_focus {
            let expanded=self.canvas.w-168.0;
            let w=expanded+(320.0-expanded)*frame.focus_compact;
            rounded(out,self.canvas.centred(w),focus_y,w,ROW_H,ROW_RADIUS,SELECTED);
        }
        for (index, row) in shown.iter().copied().enumerate() {
            let y = top + (index as f32 - frame.window_start) * QUICK_PITCH + TYPE_DROP;
            if y + MENU_H as f32 <= top || y >= top + len as f32 * QUICK_PITCH { continue; }
            let row_begin = out.len();
            let lit = row == self.row && !self.disabled.contains(&row);
            if let Some(&(tex, w, h)) = faces.labels.get(row.index()).map(|l| &l[lit as usize]) {
                let x=if pause {self.canvas.centred(w as f32)}else{QUICK_LABEL_X-pad};
                push(out, tex, x, y, w, h);
            }
            if row.disclosure() && !row.binds() {
                let (tex, w, h) = faces.carets[1];
                push(out, tex, right - w as f32, y, w, h);
            }
            if row.toggle() {
                if let Some(value) = self.values[row.index()] {
                    let on = matches!(value, QuickValue::On | QuickValue::Show);
                    let t = if lit { frame.switch.unwrap_or(if on { 1.0 } else { 0.0 }) }
                        else if on { 1.0 } else { 0.0 };
                    crate::draw_switch(out,right-crate::SWITCH_W,y+5.0,t,1.0);
                }
                self.clip_row(out,row,row_begin, [MENU_INSET, top, self.canvas.w - MENU_INSET, top + len as f32 * QUICK_PITCH - 8.0]);
                continue;
            }
            let value = match row {
                _ if row.toggle() => self.values[row.index()].and_then(|value| match value {
                    QuickValue::On | QuickValue::Show => Some(faces.toggles[1][lit as usize]),
                    QuickValue::Off | QuickValue::Hide => Some(faces.toggles[0][lit as usize]),
                    _ => None,
                }),
                QuickRow::DateTime => self.clock.map(|c| c[lit as usize]),
                QuickRow::Wallpaper => self.wallpaper.map(|c| c[lit as usize]),
                QuickRow::Palette | QuickRow::GbPalette => self.palette.map(|c| c[lit as usize]),
                QuickRow::GbaBezel => self.gba_bezel.map(|c| c[lit as usize]),
                QuickRow::GbBezel => self.gb_bezel.map(|c| c[lit as usize]),
                QuickRow::GbcBezel => self.gbc_bezel.map(|c| c[lit as usize]),
                QuickRow::Bezel => self.bezel.map(|c| c[lit as usize]),
                _ if row.binds() => self
                    .bound
                    .and_then(|b| b.get(row.index()).copied().flatten())
                    .map(|c| c[lit as usize]),
                _ => self.values[row.index()]
                    .and_then(|v| faces.values.get(v.index()))
                    .map(|v| v[lit as usize]),
            };
            let Some((tex, w, h)) = value else {
                self.clip_row(out,row,row_begin, [MENU_INSET, top, self.canvas.w - MENU_INSET, top + len as f32 * QUICK_PITCH - 8.0]);
                continue;
            };
            if matches!(row,QuickRow::Brightness|QuickRow::PlayBrightness|QuickRow::BlueLight|QuickRow::PlayBlueLight) {
                let index=usize::from(matches!(row,QuickRow::BlueLight|QuickRow::PlayBlueLight));
                let value=self.values[row.index()];
                let t=value.and_then(|v|(0..10).find(|&n|if index==1 {QuickValue::temperature(n)==v}else{QuickValue::level(n)==v})).unwrap_or(0) as f32/9.0;
                crate::draw_slider(out,right-crate::MENU_SLIDER_SPAN,y+5.0,crate::MENU_SLIDER_W,frame.sliders[index].unwrap_or(t),1.0);
                push(out,tex,right+pad-w as f32,y,w,h);
                self.clip_row(out,row,row_begin,[MENU_INSET,top,self.canvas.w-MENU_INSET,top+len as f32*QUICK_PITCH-8.0]);continue;
            }
            if row.disclosure() {
                let (_,cw,_)=faces.carets[1];
                push(out,tex,right-cw as f32-CARET_GAP+pad-w as f32,y,w,h);
                self.clip_row(out,row,row_begin,[MENU_INSET,top,self.canvas.w-MENU_INSET,top+len as f32*QUICK_PITCH-8.0]);continue;
            }
            if !lit || row.binds() || row.toggle() {
                push(out, tex, right + pad - w as f32, y, w, h);
                self.clip_row(out,row,row_begin, [MENU_INSET, top, self.canvas.w - MENU_INSET, top + len as f32 * QUICK_PITCH - 8.0]);
                continue;
            }
            let [(left_tex, lw, lh), (right_tex, rw, rh)] = faces.carets;
            let rx = right - rw as f32;
            push(out, right_tex, rx, y, rw, rh);
            let vx = rx - CARET_GAP + pad - w as f32;
            push(out, tex, vx, y, w, h);
            push(out, left_tex, vx + pad - CARET_GAP - lw as f32, y, lw, lh);
            self.clip_row(out,row,row_begin, [MENU_INSET, top, self.canvas.w - MENU_INSET, top + len as f32 * QUICK_PITCH - 8.0]);
        }
        crate::expressive::draw_scrollbar(self.canvas,top,len,shown.len(),frame.window_start,out);
        if let Some((tex, w, h)) = self.description {
            let y = crate::expressive::CARD_BOTTOM - h as f32 - 16.0;
            push(out, tex, self.canvas.centred(w as f32), y, w, h);
        }
        if self.over_game || self.footer_legends {
            return;
        }
        let [back, change, open, resume, ..] = faces.legend;
        let back = match self.row.page() == QuickRow::PLAY {
            true => resume,
            false => back,
        };
        let other = if self.row.opens() { open } else { change };
        for (tex, w, x) in centred_hints(self.canvas, &[back, other], LEGEND_GAP) {
            push(out, tex, x, LEGEND_Y, w, MENU_HINT_H);
        }
    }
}

/// The scene owns the wallpaper. Cards are the only opaque menu surface.
pub fn draw_menu_ground(_canvas: Canvas, _ground: Option<(TexId, u32)>, _out: &mut Vec<Draw>) {}

pub const QUICK_VISIBLE: usize = 5;




#[derive(Copy, Clone, PartialEq, Debug)]
pub struct QuickScroll {
    pub y: f32,
    pub h: f32,
    pub thumb_y: f32,
    pub thumb_h: f32,
}

// a page of bindings (the In-Game one opens on Controller layout) leaves room for their hint
fn visible(page: &[QuickRow]) -> usize { if page.iter().any(|r|r.binds()){QUICK_VISIBLE-1}else{QUICK_VISIBLE} }

pub fn quick_window(selected: QuickRow, hidden: &[QuickRow]) -> (usize, usize) {
    let count = selected.shown(hidden).len();
    let fits = visible(selected.page());
    if count <= fits {
        return (0, count);
    }
    let at = selected.position(hidden);
    let start = at.saturating_sub(fits / 2).min(count - fits);
    (start, fits)
}

pub fn quick_scroll(selected: QuickRow, hidden: &[QuickRow]) -> Option<QuickScroll> {
    let shown = selected.shown(hidden);
    let (start, len) = quick_window(selected, hidden);
    if len >= shown.len() {
        return None;
    }
    let y = quick_row_top_at(shown[start], selected, hidden);
    let h = QUICK_PITCH * len as f32 - 6.0;
    let thumb_h = (h * len as f32 / shown.len() as f32).max(24.0);
    let along = start as f32 / (shown.len() - len) as f32;
    Some(QuickScroll {
        y,
        h,
        thumb_y: y + (h - thumb_h) * along,
        thumb_h,
    })
}

pub fn quick_row_top_at(row: QuickRow, selected: QuickRow, hidden: &[QuickRow]) -> f32 {
    let (start, len) = quick_window(selected, hidden);
    let top=if row.page()==QuickRow::PLAY {
        (OUT_H as f32-((len.saturating_sub(1))as f32*QUICK_PITCH+crate::expressive::ROW_H))/2.0
    } else {crate::expressive::ROW_TOP};
    top + QUICK_PITCH * (row.position(hidden) as f32 - start as f32)
}

pub fn quick_row_top(row: QuickRow, hidden: &[QuickRow]) -> f32 {
    quick_row_top_at(row, row, hidden)
}

pub fn quick_window_start(selected: QuickRow, hidden: &[QuickRow]) -> usize {
    quick_window(selected, hidden).0
}

fn push(out: &mut Vec<Draw>, tex: TexId, x: f32, y: f32, w: u32, h: u32) {
    out.push(Draw::Tex {
        x: x.round(),
        y: y.round(),
        w: w as f32,
        h: h as f32,
        tex,
        alpha: 1.0,
    });
}

/// Sentence case for authored interface copy, retaining acronyms and brand names.
pub fn menu_sentence_case(label: &str) -> String {
    label.split(' ').enumerate().map(|(i, word)| {
        // Names keep their case: all capitals, a capital inside the word (BaseOS, gpSP), or listed.
        if i == 0 || word.chars().filter(|c| c.is_alphabetic()).all(|c| c.is_uppercase()) ||
            word.chars().skip(1).any(|c| c.is_uppercase()) ||
            ["Bluetooth", "Wi-Fi", "D-Pad", "mGBA", "gpSP"].contains(&word) { word.to_string() }
        else { word.to_lowercase() }
    }).collect::<Vec<_>>().join(" ")
}

pub(crate) fn clip_quads(out: &mut Vec<Draw>, begin: usize, bounds: [f32; 4]) {
    let mut at = begin;
    while at < out.len() {
        let old = out[at];
        let (x,y,w,h) = match old {
            Draw::Rect{x,y,w,h,..} | Draw::Tex{x,y,w,h,..} | Draw::Part{x,y,w,h,..} | Draw::RoundRect{x,y,w,h,..} => (x,y,w,h),
            _ => { at += 1; continue; }
        };
        let (left,top,right,bottom) = (x.max(bounds[0]),y.max(bounds[1]),(x+w).min(bounds[2]),(y+h).min(bounds[3]));
        if right <= left || bottom <= top { out.remove(at); continue; }
        if left != x || top != y || right != x+w || bottom != y+h {
            out[at] = match old {
                Draw::Rect{colour,..}=>Draw::Rect{x:left,y:top,w:right-left,h:bottom-top,colour},
                Draw::Tex{tex,alpha,..} => Draw::Part{x:left,y:top,w:right-left,h:bottom-top,tex,alpha,uv:[(left-x)/w,(top-y)/h,(right-left)/w,(bottom-top)/h]},
                Draw::Part{tex,alpha,uv,..} => Draw::Part{x:left,y:top,w:right-left,h:bottom-top,tex,alpha,uv:[uv[0]+(left-x)/w*uv[2],uv[1]+(top-y)/h*uv[3],(right-left)/w*uv[2],(bottom-top)/h*uv[3]]},
                Draw::RoundRect{radius,colour,..} => Draw::RoundRect{x:left,y:top,w:right-left,h:bottom-top,radius,colour},
                _ => unreachable!(),
            };
        }
        at += 1;
    }
}

/// Read-only details/reference table, fitted to the same safe area as menus.
pub fn reference_face(canvas: Canvas, title: &str, rows: &[(String,String,bool)], page: usize, pages: usize) -> UndoFace {
    let mut face=parent_footer_face_on(canvas,if pages>1 {6}else{7},false);
    let content=canvas.w-2.0*QUICK_LABEL_X;
    let label_w=(content-24.0)*0.44;
    let value_w=content-24.0-label_w;
    let heading=quick_heading_face(title);
    parent_blit(&mut face,&heading,(canvas.w-heading.w as f32)/2.0,0.0);
    for (i,(label,value,_)) in rows.iter().take(6).enumerate() {
        let label=bounded_menu_face(&menu_sentence_case(label),text::Role::Menu,DIM_INK,label_w,26.0);
        let value=reference_binding_face(value,value_w);
        let y=80.0+i as f32*40.0;
        parent_blit(&mut face,&label,QUICK_LABEL_X-MENU_PAD as f32,y);
        parent_blit(&mut face,&value,canvas.w-QUICK_EDGE+MENU_PAD as f32-value.w as f32,y);
    }
    if pages>1 {
        let count=quick_description_face(&[&format!("{} / {}",page+1,pages)]);
        parent_blit(&mut face,&count,(canvas.w-count.w as f32)/2.0,328.0);
        let w=120.0;let left=canvas.centred(w);let h=3.0;
        crate::expressive::raster_round(&mut face,left,357.0,w,h,1.5,[0.55,0.64,0.65,0.22]);
        crate::expressive::raster_round(&mut face,left+w*page as f32/pages as f32,357.0,w/pages as f32,h,1.5,[0.76,0.84,0.83,1.0]);
    }
    face
}
fn bounded_menu_face(label: &str, role: text::Role, ink:[u8;3], max_w:f32, px:f32)->UndoFace {
    let Some(font)=text::font(role) else {return UndoFace{rgba:vec![],w:0,h:MENU_H};};
    let mut layout=text::fit_preserving_case(font,label,max_w,1,px,18.0);
    if text::line_width(font,label,layout.px,layout.tracking)>max_w {
        let mut short=label.to_owned();
        while !short.is_empty() && text::line_width(font,&format!("{short}…"),layout.px,layout.tracking)>max_w {short.pop();}
        layout.lines=vec![format!("{}…",short.trim_end())];
    }
    let w=layout.lines.iter().map(|s|text::line_width(font,s,layout.px,layout.tracking)).fold(0.0,f32::max).ceil() as u32+2*MENU_PAD;
    let mut rgba=vec![0;(w*MENU_H*4) as usize];
    text::draw_centred(&mut rgba,w,MENU_H,&layout,ink);
    UndoFace{rgba,w,h:MENU_H}
}

#[cfg(test)]
mod keycap_tests {
    use super::*;
    #[test]
    fn word_keycaps_have_large_legible_text_inside_the_pill() {
        for height in [28,40] {for button in [ButtonLegend::L1,ButtonLegend::R1,ButtonLegend::L2,ButtonLegend::R2,ButtonLegend::Start,ButtonLegend::Select,ButtonLegend::Menu] {
            let face=controller_button_face(button,height);let mut ys=vec![];
            for y in 0..face.h {for x in 0..face.w {let p=&face.rgba[((y*face.w+x)*4)as usize..][..4];if p[3]>240&&p[0]<100 {assert!(y>=4&&y<face.h-4&&x>=4&&x<face.w-4,"word escaped keycap");ys.push(y);}}}
            assert!(!ys.is_empty());assert!(ys.iter().max().unwrap()-ys.iter().min().unwrap()>=if height==28 {8}else{11});
        }}
    }
}

/// The cartridge editor uses the same bitmap button capsules as all other menus.
pub fn cart_studio_legends(root:bool,mode:u8,adjustable:bool)->Vec<UndoFace> {
    let hint=Some(MENU_INK);let one=|button,caption,left|with_hint(button_face(button),caption,hint,left);
    let pair=|a,b,caption|with_hint(button_pair(a,b),caption,hint,false);
    let mut out=vec![one(ButtonLegend::B,if root {"Close"}else{"Back"},true)];
    match mode {
        0 if adjustable=>out.push(one(ButtonLegend::A,"Next",false)),
        0|2=>out.push(one(ButtonLegend::A,"Open",false)),
        5=>out.push(one(ButtonLegend::A,"Choose",false)),
        6=>out.push(one(ButtonLegend::A,"Save",false)),
        7=>out.push(one(ButtonLegend::A,"Choose",false)),
        1=>out.push(one(ButtonLegend::A,"Apply",false)),
        3=>out.extend([pair(ButtonLegend::Left,ButtonLegend::Right,"Change"),one(ButtonLegend::X,"Reset",false),one(ButtonLegend::Y,"Hex",false)]),
        4=>out.extend([pair(ButtonLegend::Left,ButtonLegend::Right,"Move"),pair(ButtonLegend::Up,ButtonLegend::Down,"Change"),one(ButtonLegend::X,"Reset",false)]),
        _=>{},
    }
    out
}
