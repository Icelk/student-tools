//! # TODO
//!
//! - [x] Calendar (two dropdowns, year and month)
//! - [x] edit view toggle
//! - [x] Search for category (fuzzy)
//! - [x] ignore with 0 value
//! - savings UI
//! - savings in sankey
//! - rename values
//! - strategies for shared economy
//! - share economy with someone (accept in profile page, only one shared economy at a time)
//!     - create a new ID for the shared budget
//! - allow copying results from shared budget to one's own next month disposable income (replaces
//!     previous with same name)
//! - hide other's personal expenses from the other (flag on that item, to only allow someone with
//!     that email to view)?

use kvarn::prelude::*;


#[derive(serde::Deserialize)]
pub struct BackendOptions {
    users: String,
}

pub fn backend(
    extensions: &mut Extensions,
    options: BackendOptions,
    _path: PathBuf,
) -> extensions::RetSyncFut<'_, Result<(), String>> {
    Box::pin(async move { Ok(()) })
}

// GET /items?date : all items, as stored in the <data>/<userid>/items/<year>-<month>.txt
// PATCH /items/value?date : add new item. read file, add / edit line, write. BODY: `<id>\n<value>`
//      IF file is empty, then search for the previous one (tokio::fs::read_dir, manually track
//      biggest under a threshold), open and copy items with `repeat` set. copy others and set to
//      0. Add flag e<n> for how many times it's been empty. If for more than 3 months, don't
//      include. When value set, remove flag.
// PATCH /items/flags?date : set item flags. item must exist. read file, add / edit line, write. BODY: `<id>\n<flags>`
//      (flags ∈ <any>, repeat, mutual, max length of 20) just set flags
// DELETE /items?date : remove line BODY: `<id | "ALL">`, if "ALL", remove whole month.
//
// POST /create-account BODY: `<email nr. bytes in UTF8>\n<email>\n<password>`, will hang until
//      verification mail is confirmed.
// GET /verify-account?token
//
// Hashmap for tokens and channels. Remove after 15 minutes (tokio::time::timeout for recv:ing on
// the channel)
// Hashmap for emails, max 1 per minute. Set tokio task for 55 seconds to remove from timeout map.
//
// File structure:
// ```
// <version integer>
// <shared emails...>
// <value> <comma separated flags> <id>
// ```
//
// FRONTENT & backend: trim IDs, and disallow \n, and only allow ascii alphanumeric for flags
//
// when move: PATCH, then if successful, delete old
