//! Antenne: French live TV channels for Nightglass, as a WebAssembly component.
//!
//! Everything but [`wasm`] is plain Rust that builds and is tested natively; `wasm` adapts the host imports and
//! exports of the Nightglass contract (the `nightglass-plugin` crate) to it.

pub mod arte;
pub mod bfm;
pub mod canalplus;
pub mod catalog;
pub mod catchup;
pub mod dailymotion;
pub mod dmsites;
pub mod drmtoday;
pub mod francetv;
mod hls;
pub mod host;
mod html;
pub mod m6plus;
pub mod m6replay;
pub mod model;
pub mod mpd;
pub mod novo19;
pub mod provider;
pub mod replays;
pub mod rmc;
pub mod rmcreplay;
pub mod sites;
pub mod tf1plus;
pub mod tf1replay;
pub mod tv5monde;

#[cfg(test)]
mod testing;

#[cfg(target_family = "wasm")]
mod wasm;
