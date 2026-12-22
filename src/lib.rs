//! Internet radio for Popamp: a catalog plug-in (plug-in API 2.0).
//!
//! The player calls `browse` for a folder of the catalog and `open` for
//! a station the user plays; `browser` says what to ask
//! radio-browser.info for each and what its answers hold, and `plugin`
//! only sends the requests. The catalog has more stations than anyone
//! would keep, so it gives one level even when the player asks for the
//! whole tree: the player opens a folder when the user does.

pub mod browser;
#[cfg(target_arch = "wasm32")]
mod plugin;
