//! `oz_client` - everything a player sees, hears and touches.
//!
//! The client never changes gameplay state directly. It reads the simulation
//! (`oz_sim`), draws it, and turns keyboard / mouse / gamepad input into
//! `PlayerInput` and `PlayerCommand`s. Because host and client simulate the
//! same components, this crate does not care which side of the network it is on.
//!
//! * [`settings`] - persistent options.
//! * [`input`] - one `Controls` resource fed by keyboard, mouse and gamepad.
//! * [`art`] - bakes block models into batched, vertex-coloured meshes.
//! * [`scene`] - terrain, water, props, sky and the day/night lighting.
//! * [`actors`] - visuals for enemies, structures, ore, projectiles, players.
//! * [`view`] - first-person camera, low-resolution render target, viewmodel.
//! * [`fx`] - tracers, particles and explosions.
//! * [`punch`] - heavy combat feedback: hit-stop, kill confirms, damage numbers, big blasts.
//! * [`ui`] - a small widget kit with mouse, keyboard and gamepad focus.
//! * [`avatar`] - the TV-headed robot operators and their animation rig.
//! * [`showroom`] - an off-screen stage behind menus, lobby and gunsmith.
//! * [`objectives`] - domination flags, search and destroy's bomb, rounds and markers.
//! * [`menu`], [`lobby`], [`naming`], [`loadout`], [`gunsmith`], [`stations`], [`hud`] - the screens.
//! * [`war`] - the battlefield: vehicles, field works, building and deploying.
//! * [`retro`] - the ordered-dither post-process.
//! * [`audio`] - procedural sound playback.
//! * [`reel`] - a film camera for trailers: shots from a list, frame by frame, with their sound.
// `Interaction` and `Button`: Bevy means to replace them with `Hovered`/`Pressed` in a later
// version. They work as ever in this one; every menu leans on them, so that is its own job.
#![allow(deprecated)]

pub mod actors;
pub mod ambient;
#[cfg(feature = "audio")]
pub mod announcer;
pub mod art;
#[cfg(feature = "audio")]
pub mod audio;
pub mod avatar;
pub mod bindings;
pub mod bushes;
pub mod career;
pub mod chat;
pub mod clipboard;
mod comms;
pub mod cover;
pub mod debuglog;
pub mod devshots;
pub mod dizzy;
pub mod extraction_hud;
pub mod frametime;
pub mod fx;
pub mod gunsmith;
pub mod help;
pub mod hud;
pub mod primer;
pub mod input;
pub mod underfoot;
pub mod use_action;
pub mod juice;
pub mod killcam;
pub mod layers;
pub mod launch;
pub mod lighting;
pub mod loadout;
pub mod lock;
pub mod lod;
pub mod lobby;
pub mod menu;
pub mod naming;
pub mod objectives;
pub mod pace;
pub mod particles;
pub mod predict;
pub mod qol;
pub mod props;
pub mod punch;
#[cfg(feature = "audio")]
pub mod reel;
pub mod reconnect;
pub mod retro;
pub mod scene;
pub mod sky;
pub mod settings;
pub mod share_ui;
pub mod shop_ui;
pub mod showroom;
pub mod spectate;
pub mod dread;
pub mod statics;
pub mod stations;
pub mod surfaces;
pub mod theater;
pub mod tactical;
pub mod tags;
pub mod ui;
pub mod custom_hud;
pub mod custom_ui;
pub mod forge;
pub mod view;
pub mod war;
mod weapon_upgrades;
pub mod woods;
pub mod wreck;
pub mod zombies_hud;

use bevy::prelude::*;

/// Client-side frame ordering, all of it after the simulation has run.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum ClientSet {
    /// Read devices, drive menus, write `PlayerInput`.
    Input,
    /// Spawn and animate visuals from simulation state.
    Present,
}

pub struct ClientPlugin {
    pub title: String,
}

impl Plugin for ClientPlugin {
    fn build(&self, app: &mut App) {
        let settings = settings::Settings::load();
        // Worlds are built while the menus keep running.
        app.insert_resource(oz_sim::loader::WorldLoader::background());
        app.add_plugins(
            oz_shell::frame::plugins(oz_shell::window(&self.title), bevy::log::LogPlugin { custom_layer: debuglog::log_layer, ..default() }).set(ImagePlugin::default_nearest()),
        )
        .add_plugins((oz_shell::ShellPlugin, oz_shell::typeface::TypefacePlugin));
        // Hundreds of tiny systems: handing each to another thread costs more than running it.
        if std::env::var("OPNIX_THREADS").is_err() {
            use bevy::ecs::schedule::SingleThreadedExecutor;
            app.edit_schedule(First, |s| { s.set_executor(SingleThreadedExecutor::new()); });
            app.edit_schedule(PreUpdate, |s| { s.set_executor(SingleThreadedExecutor::new()); });
            app.edit_schedule(Update, |s| { s.set_executor(SingleThreadedExecutor::new()); });
            app.edit_schedule(PostUpdate, |s| { s.set_executor(SingleThreadedExecutor::new()); });
            app.edit_schedule(Last, |s| { s.set_executor(SingleThreadedExecutor::new()); });
        }
        app.insert_resource(settings)
        .insert_resource(GameTitle(self.title.clone()))
        .configure_sets(Update, ClientSet::Input.before(oz_sim::SimSet::Receive))
        .configure_sets(Update, ClientSet::Present.after(oz_sim::SimSet::Send))
        .add_plugins((
            retro::RetroPlugin,
            input::InputPlugin,
            bindings::BindingsPlugin,
            reconnect::ReconnectPlugin,
            cover::CoverPlugin,
            (art::ArtPlugin, surfaces::SurfacesPlugin, dread::DreadPlugin, particles::ParticlesPlugin),
            (view::ViewPlugin, pace::PacePlugin, oz_engine::swift::SwiftPlugin, oz_engine::frugal::FrugalPlugin),
            (scene::ScenePlugin, sky::SkyPlugin, statics::StaticsPlugin, lod::LodPlugin, lighting::LightingPlugin),
            actors::ActorsPlugin,
            fx::FxPlugin,
            ui::UiKitPlugin,
            menu::MenuPlugin,
            stations::StationsPlugin,
            (hud::HudPlugin, primer::PrimerPlugin, lock::LockPlugin),
            loadout::LoadoutPlugin,
        ))
        .add_plugins((
            avatar::AvatarPlugin,
            showroom::ShowroomPlugin,
            gunsmith::GunsmithPlugin,
            lobby::LobbyPlugin,
            spectate::SpectatePlugin,
            predict::PredictPlugin,
            chat::ChatPlugin,
            comms::CommsPlugin,
            tags::TagsPlugin,
            juice::JuicePlugin,
            wreck::WreckPlugin,
            ambient::AmbientPlugin,
            props::PropsPlugin,
            tactical::TacticalPlugin,
        ));
        app.add_plugins((devshots::DevShotsPlugin, debuglog::DebugLogPlugin, frametime::FrameTimePlugin));
        app.add_plugins((killcam::KillCamPlugin, bushes::BushesPlugin, woods::WoodsPlugin, career::CareerPlugin, qol::QolPlugin, naming::NamingPlugin, objectives::ObjectivesPlugin, punch::PunchPlugin));
        app.add_plugins((dizzy::DizzyPlugin, help::HelpPlugin, war::WarPlugin, forge::ForgePlugin, custom_ui::CustomUiPlugin, share_ui::ShareUiPlugin, custom_hud::CustomHudPlugin));
        #[cfg(feature = "audio")]
        app.add_plugins((audio::AudioFxPlugin, announcer::AnnouncerPlugin, reel::ReelPlugin));
    }
}

#[derive(Resource, Clone)]
pub struct GameTitle(pub String);
