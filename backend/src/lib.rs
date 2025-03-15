//! # TODO
//!
//! - [x] Calendar (two dropdowns, year and month)
//! - [x] edit view toggle
//! - [x] Search for category (fuzzy)
//! - [x] ignore with 0 value
//! - implement server communication
//! - savings UI
//! - savings in sankey
//! - rename values
//! - offline mode
//! - strategies for shared economy
//! - share economy with someone (accept in profile page, only one shared economy at a time)
//!     - create a new ID for the shared budget
//! - allow copying results from shared budget to one's own next month disposable income (replaces
//!     previous with same name)
//! - hide other's personal expenses from the other (flag on that item, to only allow someone with
//!     that email to view)?
//!
//! # Shared economy
//!
//! - different "account id"
//! - create with template (even out pay, proportional out pay)
//! - incomes can be linked with result in UI

use kvarn::prelude::*;

use std::str::FromStr;

const DATA_BASE_PATH: &str = "data";

#[derive(serde::Deserialize)]
pub struct BackendOptions {
    path: CompactString,
    storage_path: PathBuf,
}

#[derive(Copy, Clone)]
struct Date {
    year: u32,
    month: u8,
}
impl FromStr for Date {
    type Err = ();
    fn from_str(s: &str) -> Result<Self, ()> {
        let (year, month) = s.split_once('-').ok_or(())?;
        Ok(Self {
            year: year.parse().map_err(|_| ())?,
            month: month.parse().map_err(|_| ())?,
        })
    }
}
impl Display for Date {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "{}-{}", self.year, self.month)
    }
}

pub fn backend(
    extensions: &mut Extensions,
    options: BackendOptions,
    _path: PathBuf,
) -> extensions::RetSyncFut<'_, Result<(), String>> {
    Box::pin(async move {
        // `TODO`: fix auth
        let user = "icelk";

        extensions.add_prepare_single(
            format!("{}items", options.path),
            prepare!(req, host, _path, _, {
                match *req.method() {
                    Method::GET => {
                        let Ok(date) = req.uri().query().unwrap_or("").parse::<Date>() else {
                            return default_error_response(
                                StatusCode::BAD_REQUEST,
                                host,
                                Some("date invalid in query parameter"),
                            )
                            .await;
                        };

                        let data = match ItemsFile::read(user, date, host).await {
                            Err(err) => {
                                return default_error_response(
                                    StatusCode::INTERNAL_SERVER_ERROR,
                                    host,
                                    Some(&err),
                                )
                                .await
                            }
                            Ok(v) => v.unwrap_or(ItemsFile::DEFAULT_BYTES),
                        };
                        FatResponse::no_cache(Response::new(data))
                    }
                    Method::PATCH => {
                        let Ok(date) = req.uri().query().unwrap_or("").parse::<Date>() else {
                            return default_error_response(
                                StatusCode::BAD_REQUEST,
                                host,
                                Some("date invalid in query parameter"),
                            )
                            .await;
                        };

                        let Ok(body) = req.body_mut().read_to_bytes(512).await else {
                            return default_error_response(StatusCode::BAD_REQUEST, host, None)
                                .await;
                        };
                        let (id, value) = 

                        let data = match ItemsFile::read(user, date, host).await {
                            Err(err) => {
                                return default_error_response(
                                    StatusCode::INTERNAL_SERVER_ERROR,
                                    host,
                                    Some(&err),
                                )
                                .await
                            }
                            Ok(Some(v)) => v,
                            Ok(None) => {
                                let walkdir =
                                    walkdir::WalkDir::new(format!("{DATA_BASE_PATH}/{user}"));
                                let files: Vec<_> = walkdir
                                    .sort_by_file_name()
                                    .min_depth(1)
                                    .into_iter()
                                    .filter_map(|entry| Some(entry.ok()?.into_path()))
                                    .collect();
                                let needle = PathBuf::from(format!("{date}.txt"));
                                let precedent = if let Some(idx) =
                                    files.binary_search(&needle).err()
                                {
                                    // idx is where it should be inserted (a.k.a. where the next
                                    // after is right now), so we're interested in idx - 1
                                    // read old file & copy recurring & decrement
                                    if idx == 0 {
                                        // no precedent
                                        ItemsFile::DEFAULT_BYTES
                                    } else {
                                        let date =
                                            files[idx - 1].file_stem().unwrap().to_str().unwrap();
                                        let Ok(date) = date.parse() else {
                                            return default_error_response(
                                                StatusCode::INTERNAL_SERVER_ERROR,
                                                host,
                                                Some("invalid file names in data directory"),
                                            )
                                            .await;
                                        };
                                        match ItemsFile::read(user, date, host).await {
                                            Ok(Some(v)) => v,
                                            _ => ItemsFile::DEFAULT_BYTES,
                                        }
                                        // transform it for a new month:
                                        // repeating stays
                                        // _empty_for_<n> incrementing & set for all non-repeating
                                        // remove duplicates for `_empty_for_`. If duplicate add
                                        // `0 _empty_for_0,... <id>`
                                        // e.g. HashMap<id, (empty_for, flags_in_common)>, when duplicate set value to
                                        // 0. Include all flags that are common to all entries.
                                    }
                                } else {
                                    // no precedent
                                    ItemsFile::DEFAULT_BYTES
                                };
                                precedent
                            }
                            // just add line
                        };
                        FatResponse::no_cache(Response::new(data))
                    }
                    Method::DELETE => {
                        todo!()
                    }
                    _ => {
                        return default_error_response(StatusCode::METHOD_NOT_ALLOWED, host, None)
                            .await
                    }
                }
            }),
        );
        Ok(())
    })
}

// GET /items?date : all items, as stored in the <data>/<userid>/items/<year>-<month>.txt
// PATCH /items/value?date : add new item. read file, add / edit line, write. BODY: `<id>\n<value>`
//      IF file is empty, then search for the previous one (tokio::fs::read_dir, manually track
//      biggest under a threshold), open and copy items with `repeat` set. copy others and set to
//      0. Add flag _empty_for_<n> for how many times it's been empty. If for more than 3 months, don't
//      include. When value set, remove flag. If duplicate, remove oldest
// PATCH /items/flags?date : set item flags. item must exist. read file, edit line, write. BODY: `<id>\n<flags>`
//      (flags ∈ <any>, repeat, mutual, max length of 20) just set flags (but ignore system flags)
// DELETE /items?date : remove line BODY: `<id | "ALL">`, if "ALL", remove whole month.
//
// POST /create-account BODY: `<email>\n<password>`, will hang until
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
//
// <value> <comma separated flags> <id>
// ```
//
// FRONTENT & backend: trim IDs, and disallow \n, and only allow ascii alphanumeric for flags
//
// when move: PATCH, then if successful, delete old

enum ItemsFile {
    V1(ItemsFileV1),
}
impl Default for ItemsFile {
    fn default() -> Self {
        Self::V1(ItemsFileV1::default())
    }
}
impl ItemsFile {
    const DEFAULT_BYTES: Bytes = Bytes::from_static(b"1\n\n");

    fn into_latest(self) -> Self {
        Self::V1(self.into_latest_inner())
    }
    fn into_latest_inner(self) -> ItemsFileV1 {
        match self {
            Self::V1(v) => v,
        }
    }
    /// The returned bytes is guaranteed to be UTF-8
    async fn read(user: &str, date: Date, host: &Host) -> Result<Option<Bytes>, CompactString> {
        let path = format!("{DATA_BASE_PATH}/{user}/{date}.txt");
        let Some(bytes) = read_file(path, host.file_cache.as_ref()).await else {
            return Ok(None);
        };
        let _s = core::str::from_utf8(&bytes)
            .map_err(|_| CompactString::from("invalid file: not UTF-8"))?;
        Ok(Some(bytes))
    }
    async fn read_parse(
        user: &str,
        date: Date,
        host: &Host,
    ) -> Result<Option<Self>, CompactString> {
        let Some(read) = Self::read(user, date, host).await? else {
            return Ok(None);
        };
        let s = core::str::from_utf8(&read).unwrap();
        Ok(Some(s.parse()?))
    }
}
impl FromStr for ItemsFile {
    type Err = CompactString;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let (version, other) = s
            .split_once('\n')
            .ok_or_else(|| CompactString::from("no version field"))?;
        let v = match version {
            "1" => Self::V1(ItemsFileV1::from_str(other)?).into_latest(),
            _ => return Err(CompactString::from("unknown version")),
        };
        Ok(v)
    }
}
struct ItemV1 {
    /// Must be finite and positive
    value: f64,
    /// Only ascii alphanumerics are allowed
    flags: Vec<CompactString>,
    /// Must not contain `\n` and the components not contain `\0`
    id: CompactString,
}
impl FromStr for ItemV1 {
    type Err = CompactString;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut components = s.splitn(3, " ");
        let value = components
            .next()
            .ok_or_else(|| CompactString::from("expected number value"))?;
        let flags = components
            .next()
            .ok_or_else(|| CompactString::from("expected flags"))?;
        let id = components
            .next()
            .ok_or_else(|| CompactString::from("expected id"))?;
        let value = f64::from_str(value).map_err(|_| CompactString::from("value not number"))?;
        if !value.is_finite() || value.is_sign_negative() {
            return Err(CompactString::from("value negative or nonfinite"));
        }
        let flags = flags.split(',').map(CompactString::from).collect();
        Ok(Self {
            value,
            flags,
            id: id.into(),
        })
    }
}
#[derive(Default)]
struct ItemsFileV1 {
    items: Vec<ItemV1>,
    shared_emails: Vec<CompactString>,
}
impl FromStr for ItemsFileV1 {
    type Err = CompactString;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lines = s.split('\n');
        let mut items = Vec::new();
        let mut shared_emails = Vec::new();
        let mut emails_done = false;
        for line in lines {
            if line.is_empty() {
                emails_done = true;
            }
            if emails_done {
                let item = ItemV1::from_str(line)?;
                items.push(item);
            } else {
                shared_emails.push(line.to_compact_string())
            }
        }
        return Ok(Self {
            items,
            shared_emails,
        });
    }
}
