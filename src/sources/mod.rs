//! Where items come from besides recipes: the Horizon JEI kit's source pages (World Gen, drops, loot, trades),
//! made on the server from its data packs and sent to the client (`server`), shown as JEI cards (`client`).

mod card_parts;
pub(crate) mod client;
pub(crate) mod index;
mod known;
mod loot_pages;
mod math;
mod nbt;
mod pages;
pub(crate) mod server;
