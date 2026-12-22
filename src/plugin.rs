//! The plug-in's calls, in WebAssembly alone: the host functions are
//! there only.

use crate::browser::{self, Node};
use extism_pdk::*;
use popamp_plugin_api::{Browse, Contents, HttpRequest, HttpResponse, Play, Track, TrackMeta, Version, VERSION};
use std::collections::BTreeMap;

#[host_fn]
extern "ExtismHost" {
    fn popamp_http(req: Json<HttpRequest>) -> Json<HttpResponse>;
}

/// radio-browser asks programs to say who they are.
const AGENT: &str = "Popamp radio plug-in (https://github.com/popamp/plugin-radio)";

/// The setting with the number of stations in a folder.
const STATIONS: &str = "stations";
const STATIONS_DEFAULT: u32 = 500;

#[plugin_fn]
pub fn api_version(_: String) -> FnResult<Json<Version>> {
    Ok(Json(VERSION))
}

#[plugin_fn]
pub fn browse(Json(ask): Json<Browse>) -> FnResult<Json<Contents>> {
    let node = Node::parse(&ask.node).map_err(Error::msg)?;
    let answer = match node.url(stations()?) {
        Some(url) => get(&url)?,
        None => String::new(),
    };
    Ok(Json(node.contents(&answer).map_err(Error::msg)?))
}

#[plugin_fn]
pub fn open(Json(location): Json<String>) -> FnResult<Json<Play>> {
    let url = browser::stream_url(&location).map_err(Error::msg)?;
    Ok(Json(Play::http(browser::stream(&get(&url)?).map_err(Error::msg)?)))
}

/// A station is no list of tracks.
#[plugin_fn]
pub fn expand(Json(_): Json<String>) -> FnResult<Json<Option<Vec<Track>>>> {
    Ok(Json(None))
}

/// A station's tags come with it in `browse`.
#[plugin_fn]
pub fn describe(Json(_): Json<String>) -> FnResult<Json<Option<TrackMeta>>> {
    Ok(Json(None))
}

fn stations() -> Result<u32, Error> {
    Ok(config::get(STATIONS)?.and_then(|s| s.trim().parse().ok()).unwrap_or(STATIONS_DEFAULT))
}

/// The body of the server's answer to `url`.
fn get(url: &str) -> Result<String, Error> {
    let headers = BTreeMap::from([("User-Agent".to_string(), AGENT.to_string())]);
    let req = HttpRequest { method: "GET".into(), url: url.into(), headers, body: None };
    // SAFETY: a host function of the player, declared above as it is.
    let got = unsafe { popamp_http(Json(req))? }.0;
    match (got.error, got.status) {
        (Some(why), _) => Err(Error::msg(why)),
        (None, 200) => Ok(got.body),
        (None, status) => Err(Error::msg(format!("radio-browser.info answered {status}"))),
    }
}
