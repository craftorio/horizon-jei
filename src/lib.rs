//! Just Enough Items (mezz, MIT), as Joeypc6 ported it to Sunrise (sunrise-org/jei 0.5.8, MIT), on the mod API of
//! Craftorio's Horizon fork: Hooks only (no mixins, no game internals).
//!
//! What the fork gives and this uses:
//! - the item list and its search box are the game's own panel beside container screens (`panel_items`), and every
//!   click, search and key over an item comes back as `panel_event`, screen slots included (R, U, A);
//! - "+" is the fork's recipe-viewer transfer (`transfer_recipe`), with its server-side dry run
//!   (`transfer_recipe_check`) marking what is missing;
//! - recipes come from `recipes_of_type`, items' names and tooltips from `item_resource_tooltip`, tags from `tags()`;
//! - R, U and A are key mappings on Options > Controls (`register_key_mapping`), read with `mod_key`;
//! - other mods add categories with files under `assets/<ns>/jei/` (a client reload listener reads them), so they
//!   need no code of ours.
//!
//! What it draws itself, because the fork's own recipe page (`native_panel_recipes`) is not in the mod API: the recipe
//! window, over the open screen (`screen_render_post` and the `screen_*_pre` input hooks), and the bookmark bar.

pub mod api;
pub mod extra_areas;
pub mod ghost;

/// `/jei areas` is on: screens outline their extra areas.
static SHOW_AREAS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Bumped by the game's change signals the index depends on besides recipes (a creative catalog built, tags reloaded):
/// `ensure_index` looks again only when this, a version or `recipes_received` moved.
static CHANGES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

mod bookmarks;
mod brewing;
mod catalog;
mod commands;
mod displays;
mod files;
mod frame;
mod hidden;
mod input;
mod item_tags;
mod keys;
mod list;
mod options;
mod perf;
mod provider;
mod search;
mod sources;
mod state;
mod subtypes;
mod vanilla;
mod view;
mod window;

use catalog::*;
use keys::*;
use mod_api::*;
use state::{Action, with};
use view::Focus;

pub(crate) const ID: &str = "jei";
/// Whether `datapack_sync` asks the server for its recipe types (see that hook).
const SYNC_RECIPE_TYPES: bool = true;

/// A screen's background dim (`Screen.renderTransparentBackground`: 16, 16, 16 at 160 of 255).
const DIM: u32 = 0xA010_1010;

/// A translation, or the fallback when no language has the key.
pub(crate) fn tr(host: &dyn ClientHost, key: &str, fallback: &str) -> String {
    host.translate(key).unwrap_or_else(|| fallback.to_owned())
}

#[derive(Default)]
struct Mod;

#[mod_api::horizon_mod]
impl Hooks for Mod {
    fn register(&self, r: &mut dyn Registrar, _cx: &RegistrationContext) {
        for (id, key, label) in [
            ("show_recipe", "key.keyboard.r", "key.jei.showRecipe"),
            ("show_uses", "key.keyboard.u", "key.jei.showUses"),
            ("bookmark", "key.keyboard.a", "key.jei.bookmark"),
        ] {
            r.register_key_mapping(
                KeyRegistration::new(id, key)
                    .label(label)
                    .context(KeyConflictContext::Gui),
            );
        }
        // jei:displays both ways: a client's "?" asks for the table, the server answers in parts.
        r.payload_handlers().registrar("1").play_bidirectional(
            PayloadId(displays::CHANNEL.into()),
            std::sync::Arc::new(displays::FromClient),
            Some(std::sync::Arc::new(displays::FromServer)),
        );
        // jei:sources both ways: a client's "?" asks for the sources' index, the server answers in parts.
        r.payload_handlers().registrar("1").play_bidirectional(
            PayloadId(sources::server::CHANNEL.into()),
            std::sync::Arc::new(sources::server::FromClient),
            Some(std::sync::Arc::new(sources::client::FromServer)),
        );
    }

    fn add_client_reload_listeners(&self, _host: &dyn ClientHost, event: &mut AddClientReloadListenersEvent<'_>) {
        let (Ok(id), Ok(conv)) = (Identifier::parse("jei:providers"), FileToIdConverter::json("jei")) else {
            return;
        };
        if let Err(e) = event.listeners.add_listener(id, conv, provider::listener()) {
            eprintln!("[jei] provider files not read: {e:?}");
        }
    }

    fn add_server_reload_listeners(&self, _host: &dyn Host, event: &mut AddServerReloadListenersEvent<'_>) {
        let (Ok(id), Ok(conv)) = (Identifier::parse("jei:recipe_types"), FileToIdConverter::json("recipe")) else {
            return;
        };
        if let Err(e) = event.listeners.add_listener(id, conv, displays::listener()) {
            eprintln!("[jei] recipe types not read: {e:?}");
        }
        sources::server::listen(event);
    }

    /// jeiA: the server sends each player its recipes of every type in force. A client's own table has only
    /// vanilla's and the content mods' recipes: without this, no card showed a native mod's recipe (AE2's controller,
    /// processors and inscriber, `/jei show ae2:controller` found nothing). Other mods' answers add to this one.
    ///
    /// Was off in 0.5.3-0.5.6: on the Nightly of 2026-11-20 any type asked for here made rejoining a saved world drop
    /// with "End of stream" (sunrise-org/sunrise#4060, fixed by #3479 in Dev 7cfdf81 and later).
    fn datapack_sync(&self, _host: &mut dyn ServerHost, event: &mut DatapackSyncEvent<'_>) {
        if !SYNC_RECIPE_TYPES {
            return;
        }
        for t in displays::sync_types() {
            if !event.recipe_types.contains(&t) {
                event.recipe_types.push(t);
            }
        }
    }

    fn player_logged_in(&self, host: &mut dyn ServerHost, event: &mut PlayerLoggedInEvent<'_>) {
        displays::send(host, event.player);
        sources::server::warm();
    }

    fn client_player_logging_in(&self, _host: &mut dyn ClientHost, _event: &mut ClientPlayerLoggingInEvent) {
        with(|j| {
            j.in_world = true;
            j.built = None;
            j.wants_index = false;
        });
        sources::client::forget();
    }

    fn client_player_logging_out(&self, _host: &mut dyn ClientHost, _event: &mut ClientPlayerLoggingOutEvent) {
        with(|j| {
            j.in_world = false;
            j.close();
            j.checks.clear();
            j.unchecked.clear();
            j.actions.clear();
        });
        *displays::DISPLAYS.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    /// A creative catalog was built (the creative screen, or a read that builds it): the tabs JEI lists from may have
    /// changed. Only counted here; the next frame's `ensure_index` reads the finished catalog.
    fn build_creative_mode_tab_contents(
        &self,
        _host: &mut dyn ClientHost,
        _event: &mut BuildCreativeModeTabContentsEvent<'_>,
    ) {
        CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    fn tags_updated(&self, _host: HostSide<'_>, _event: &mut TagsUpdatedEvent) {
        item_tags::VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        CHANGES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    fn recipes_received(&self, _host: &mut dyn ClientHost, _event: &mut RecipesReceivedEvent<'_>) {
        with(|j| j.received += 1);
    }

    fn render_frame_pre(&self, host: &mut dyn ClientHost, _event: &mut RenderFramePreEvent) {
        frame::frame_pre(host, _event);
    }

    fn panel_event(&self, host: &mut dyn ClientHost, event: &mut PanelEventEvent<'_>) {
        frame::panel_event(host, event);
    }

    /// A container screen's dark background, drawn by JEI edge to edge in one even layer (vanilla's
    /// `renderTransparentBackground` colour): the game's own leaves the item panel's strip lit and doesn't reach
    /// the world beside JEI's window, so it is turned off here and `screen_render_pre` draws one over the window.
    fn screen_transparent_background(
        &self,
        _host: &dyn ClientHost,
        event: &mut ScreenTransparentBackgroundEvent<'_>,
    ) -> Flow {
        let container = event.screen == "inventory" || event.screen == "creative";
        if !container {
            return Flow::Continue;
        }
        Flow::Cancel
    }

    /// A tooltip the screen behind hangs from a point under JEI's open window (an inventory slot's) is not drawn:
    /// it would draw under the window. JEI's own tooltips pass.
    fn render_tooltip_pre(&self, _host: &dyn ClientHost, event: &mut RenderTooltipPreEvent<'_>) -> Flow {
        if window::OWN_TOOLTIP.load(std::sync::atomic::Ordering::Relaxed) {
            return Flow::Continue;
        }
        let at = [event.place.x as f32, event.place.y as f32];
        let under = window::OPEN_RECT
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .is_some_and(|r| state::inside(r, at));
        if under { Flow::Cancel } else { Flow::Continue }
    }

    /// The even dark background in its place, then JEI's item list, both before the screen: the screen's own
    /// tooltips (drawn with the screen) go over the list, as in Java JEI. JEI's window and its tooltips draw after
    /// the screen (`screen_render_post`).
    fn screen_render_pre(&self, host: &dyn ClientHost, event: &mut ScreenRenderPreEvent<'_>) -> Flow {
        frame::render_pre(host, event)
    }

    /// Last of every mod's (`priority = -100`): a mod that draws its own screen here (AE2's item screens) draws it
    /// under JEI's window, not over it.
    #[listener(priority = -100)]
    fn screen_render_post(&self, host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
        frame::render_post(host, event);
    }

    fn screen_exclusion_areas(&self, _host: &dyn ClientHost, event: &mut ScreenExclusionAreasEvent<'_>) {
        with(|j| event.areas.extend(j.bar_rect));
    }

    fn screen_mouse_button_pressed_pre(
        &self,
        host: &dyn ClientHost,
        event: &mut ScreenMouseButtonPressedPreEvent<'_>,
    ) -> Flow {
        input::pressed(host, event)
    }

    fn screen_mouse_button_released_pre(
        &self,
        _host: &dyn ClientHost,
        event: &mut ScreenMouseButtonReleasedPreEvent<'_>,
    ) -> Flow {
        input::released(_host, event)
    }

    fn screen_mouse_dragged_pre(&self, _host: &dyn ClientHost, event: &mut ScreenMouseDraggedPreEvent<'_>) -> Flow {
        input::dragged(_host, event)
    }

    fn screen_mouse_scrolled_pre(&self, _host: &dyn ClientHost, event: &mut ScreenMouseScrolledPreEvent<'_>) -> Flow {
        input::scrolled(_host, event)
    }

    fn screen_key_pressed_pre(&self, host: &dyn ClientHost, event: &mut ScreenKeyPressedPreEvent<'_>) -> Flow {
        keys::key_pressed(host, event)
    }

    fn screen_char_typed_pre(&self, _host: &dyn ClientHost, event: &mut ScreenCharTypedPreEvent<'_>) -> Flow {
        input::typed(_host, event)
    }

    fn register_client_commands(&self, _host: &mut dyn ClientHost, event: &mut RegisterClientCommandsEvent<'_>) {
        commands::register(_host, event);
    }

    /// The `/jei ...` commands, as typed: Horizon's client commands run here, not in a closure of the `Command`.
    fn command(&self, host: &mut dyn ClientHost, event: &mut CommandEvent<'_>) -> Flow {
        commands::run(host, event)
    }

    fn screen_closing(&self, _host: &dyn ClientHost, _event: &mut ScreenClosingEvent<'_>) {
        with(|j| {
            j.close();
            j.dragging = None;
            j.list_press = None;
            j.options_open = false;
            j.bar_rect = None;
            j.checks.clear();
            j.unchecked.clear();
        });
    }
}

/// The prompts and dialogs Dev f8aa80e's screen input Pre hooks newly reach (debt-59-mounted-screen-widgets): the hooks
/// leave them alone, as on 7cfdf81, where these hooks never saw them.
fn overlay_screen(id: &str) -> bool {
    matches!(
        id,
        "command_prompt"
            | "link_prompt"
            | "code_of_conduct"
            | "server_pack_prompt"
            | "dialog"
            | "book_view"
            | "book_edit"
            | "book_sign"
            | "lectern"
            | "sign_editor"
    )
}
