//! # TODO
//!
//! - [x] Calendar (two dropdowns, year and month)
//! - [x] edit view toggle
//! - [x] Search for category (fuzzy)
//! - [x] ignore with 0 value
//! - [x] make backend work
//! - [ ] make query parameter date= and not just ?
//! - [ ] impl auth on backend
//! - [ ] Add template button for empty month to populate with categories
//! - [ ] LAUUUUNCH start using it!!
//! - [ ] impl account page
//! - [x] implement server communication
//! - savings UI
//! - savings in sankey
//! - [x] rename values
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
//! - different "account id" (add that as a query parameter)
//! - create with template (even out pay, proportional out pay)
//! - incomes can be linked with result in UI

use kvarn::prelude::*;

use core::str;
use std::fmt::Write;
use std::iter::once;
use std::str::FromStr;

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
    config_path: PathBuf,
) -> extensions::RetSyncFut<'_, Result<(), String>> {
    Box::pin(async move {
        // `TODO`: fix auth
        let user = "icelk";

        let storage_path = (config_path.join(options.storage_path))
            .to_string_lossy()
            .to_compact_string();

        extensions.add_prepare_single(
            format!("{}items", options.path),
            prepare!(req, host, _path, _, move |storage_path: CompactString| {
                let Ok(date) = req.uri().query().unwrap_or("").parse::<Date>() else {
                    return default_error_response(
                        StatusCode::BAD_REQUEST,
                        host,
                        Some("date invalid in query parameter"),
                    )
                    .await;
                };

                match *req.method() {
                    Method::GET => {
                        let data = match ItemsFile::read(storage_path, user, date, host).await {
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
                    Method::POST => {
                        let Ok(body) = req.body_mut().read_to_bytes(512).await else {
                            return default_error_response(
                                StatusCode::BAD_REQUEST,
                                host,
                                Some("failed to read body"),
                            )
                            .await;
                        };
                        let Some([category, amount, comment]) = str::from_utf8(&body)
                            .ok()
                            .and_then(|s| splitn::<3>(s, '\n'))
                        else {
                            return default_error_response(
                                StatusCode::BAD_REQUEST,
                                host,
                                Some("expected 3 lines"),
                            )
                            .await;
                        };

                        if amount.parse::<f64>().is_err()
                            || category.contains(['\n', ' '])
                            || comment.contains('\n')
                        {
                            return default_error_response(
                                StatusCode::BAD_REQUEST,
                                host,
                                Some("invalid format for value | category | comment"),
                            )
                            .await;
                        }
                        // see above
                        let value = amount.parse().unwrap();

                        let data = match ItemsFile::read(storage_path, user, date, host).await {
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
                                    walkdir::WalkDir::new(format!("{storage_path}/{user}"));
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
                                        match ItemsFile::read_parse(storage_path, user, date, host)
                                            .await
                                        {
                                            Ok(Some(v)) => {
                                                // change with new data version
                                                let v = v.into_latest_inner();
                                                let v = v.next_month();
                                                ItemsFile::V1(v).into_bytes()
                                            }
                                            _ => ItemsFile::DEFAULT_BYTES,
                                        }
                                    }
                                } else {
                                    // no precedent
                                    ItemsFile::DEFAULT_BYTES
                                };
                                precedent
                            }
                        };

                        let Ok(mut file) =
                            create_file(ItemsFile::save_path(storage_path, user, date)).await
                        else {
                            return default_error_response(
                                StatusCode::INTERNAL_SERVER_ERROR,
                                host,
                                Some("failed to write to fs"),
                            )
                            .await;
                        };
                        let _ = file.write_all(&data).await;
                        let item = ItemV1::new(value, category, comment);
                        let new_item = format_compact!("{item}\n");
                        let _ = file.write_all(new_item.as_bytes()).await;
                        let _ = file.flush().await;

                        FatResponse::no_cache(Response::new(Bytes::new()))
                    }
                    Method::PATCH => {
                        let Ok(body) = req.body_mut().read_to_bytes(512).await else {
                            return default_error_response(StatusCode::BAD_REQUEST, host, None)
                                .await;
                        };
                        let Some([id, value, flags, category, comment]) = str::from_utf8(&body)
                            .ok()
                            .and_then(|s| splitn::<5>(s, '\n'))
                        else {
                            return default_error_response(StatusCode::BAD_REQUEST, host, None)
                                .await;
                        };

                        let Ok(value) = value.parse() else {
                            return default_error_response(
                                StatusCode::BAD_REQUEST,
                                host,
                                Some("value not a number"),
                            )
                            .await;
                        };
                        if category.contains(' ') || flags.contains(' ') {
                            return default_error_response(
                                StatusCode::BAD_REQUEST,
                                host,
                                Some("category or flags contains a space"),
                            )
                            .await;
                        }

                        println!("Start read");
                        let file = match ItemsFile::read_parse(storage_path, user, date, host).await
                        {
                            Ok(Some(file)) => file,
                            Err(err) => {
                                let s = format_compact!("parsing failed: {err}");
                                return default_error_response(
                                    StatusCode::INTERNAL_SERVER_ERROR,
                                    host,
                                    Some(&s),
                                )
                                .await;
                            }
                            Ok(None) => {
                                return default_error_response(
                                    StatusCode::NOT_FOUND,
                                    host,
                                    Some("month not found"),
                                )
                                .await
                            }
                        };

                        let mut file = file.into_latest_inner();
                        let Some(item) = file.items.get_mut(&id.to_compact_string()) else {
                            return default_error_response(
                                StatusCode::NOT_FOUND,
                                host,
                                Some("item not found"),
                            )
                            .await;
                        };
                        let new_flags = item
                            .flags
                            .iter()
                            .filter(|flag| flag.starts_with('_'))
                            .map(|s| s.as_str())
                            .chain(flags.split(',').filter(|flag| !flag.starts_with('_')))
                            .map(|s| CompactString::new(s))
                            .collect();
                        item.flags = new_flags;
                        item.value = value;
                        item.category = category.into();
                        item.comment = comment.into();

                        let data = ItemsFile::V1(file).into_bytes();
                        if write_file(ItemsFile::save_path(storage_path, user, date), &data)
                            .await
                            .is_err()
                        {
                            return default_error_response(
                                StatusCode::INTERNAL_SERVER_ERROR,
                                host,
                                Some("failed to write to fs"),
                            )
                            .await;
                        }

                        FatResponse::no_cache(Response::default())
                    }
                    Method::DELETE => {
                        let Ok(Some(data)) = ItemsFile::read(storage_path, user, date, host).await
                        else {
                            return FatResponse::no_cache(Response::default());
                        };

                        let Ok(body) = req.body_mut().read_to_bytes(128).await else {
                            return default_error_response(StatusCode::BAD_REQUEST, host, None)
                                .await;
                        };
                        let Ok(body) = str::from_utf8(&body) else {
                            return default_error_response(StatusCode::BAD_REQUEST, host, None)
                                .await;
                        };
                        let needle = format_compact!("\n{body}");
                        let Some(start) = memchr::memmem::find(&data, needle.as_bytes()) else {
                            return FatResponse::no_cache(Response::default());
                        };
                        let end = memchr::memchr(b'\n', &data[start + 1..])
                            .map_or(data.len(), |end| end + start + 1);

                        // start is the index of the previous line's \n
                        // end is the index of the relevant line's \n
                        // therefore we can just remove everything between and be gucci
                        let mut new = Vec::with_capacity(data.len() + (end - start));
                        new.extend_from_slice(&data[..start]);
                        new.extend_from_slice(&data[end..]);

                        if tokio::fs::write(ItemsFile::save_path(storage_path, user, date), &new)
                            .await
                            .is_err()
                        {
                            return default_error_response(
                                StatusCode::INTERNAL_SERVER_ERROR,
                                host,
                                None,
                            )
                            .await;
                        }

                        return FatResponse::no_cache(Response::default());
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
// POST /items?date : add new item. read file, add / edit line, write.
//      BODY: `<category>\n<value>\n<comment>`
//      IF file is empty, then search for the previous one (tokio::fs::read_dir, manually track
//      biggest under a threshold), open and copy items with `repeat` set. copy others and set to
//      0. Add flag _empty_for_<n> for how many times it's been empty. If for more than 3 months, don't
//      include. When value set, remove flag. If duplicate, remove oldest
// PATCH /items?date : set item flags & props. item must exist. read file, edit line, write.
//      BODY: `<id>\n<amount>\n<flags>\n<category>\n<comment>`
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
// <shared email 1>
// <shared email 2...>
//
// <internal id> <value> <comma separated flags> <category> <comment>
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
    async fn read(
        storage_path: &str,
        user: &str,
        date: Date,
        host: &Host,
    ) -> Result<Option<Bytes>, CompactString> {
        let path = format!("{storage_path}/{user}/{date}.txt");
        let Some(bytes) = read_file(path, host.file_cache.as_ref()).await else {
            return Ok(None);
        };
        let _s = core::str::from_utf8(&bytes)
            .map_err(|_| CompactString::from("invalid file: not UTF-8"))?;
        Ok(Some(bytes))
    }
    fn save_path(storage_path: &str, user: &str, date: Date) -> CompactString {
        format_compact!("{storage_path}/{user}/{date}.txt")
    }
    async fn read_parse(
        storage_path: &str,
        user: &str,
        date: Date,
        host: &Host,
    ) -> Result<Option<Self>, CompactString> {
        let Some(read) = Self::read(storage_path, user, date, host).await? else {
            return Ok(None);
        };
        println!("Done reading");
        let s = core::str::from_utf8(&read).unwrap();
        println!("{s}");
        Ok(Some(s.parse()?))
    }
    fn into_bytes(self) -> Bytes {
        let latest = self.into_latest();
        latest.to_bytes()
    }
    /// # Panics
    ///
    /// Panics when we're not the latest version of this struct
    fn to_bytes(&self) -> Bytes {
        // change with new data version
        #[allow(unreachable_patterns)]
        match self {
            Self::V1(v) => {
                let mut b = BytesMut::new();
                writeln!(b, "1").unwrap();
                for shared_email in &v.shared_emails {
                    writeln!(b, "{shared_email}").unwrap();
                }
                writeln!(b).unwrap();
                for item in v.items.values() {
                    writeln!(b, "{item}").unwrap();
                }
                if b.last().copied() == Some(b'\n') {
                    b.truncate(b.len() - 1);
                }
                b.freeze()
            }
            _ => panic!("to_bytes called with a not-latest version of itself"),
        }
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
#[derive(Clone)]
struct ItemV1 {
    /// HEX 32-bit number
    id: CompactString,
    /// Must be finite and positive
    value: f64,
    /// Only ascii alphanumerics are allowed
    flags: Vec<CompactString>,
    /// Must not contain `\n` and the components not contain `\0`
    category: CompactString,
    /// user's note about what this item is
    comment: CompactString,
}
impl ItemV1 {
    fn new(
        value: f64,
        category: impl Into<CompactString>,
        comment: impl Into<CompactString>,
    ) -> Self {
        Self {
            id: new_id(),
            value,
            flags: Vec::new(),
            category: category.into(),
            comment: comment.into(),
        }
    }
}
impl FromStr for ItemV1 {
    type Err = CompactString;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let [id, value, flags, category, comment] =
            splitn(s, ' ').ok_or_else(|| CompactString::new("not 5 space separated components"))?;
        let value = f64::from_str(value).map_err(|_| CompactString::from("value not number"))?;
        if !value.is_finite() || value.is_sign_negative() {
            return Err(CompactString::from("value negative or nonfinite"));
        }
        let flags = flags.split(',').map(CompactString::from).collect();
        Ok(Self {
            id: id.into(),
            value,
            flags,
            category: category.into(),
            comment: comment.into(),
        })
    }
}
impl Display for ItemV1 {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        // not optimal to use `join`: it allocates, but idgaf
        write!(
            f,
            "{} {} {} {} {}",
            self.id,
            self.value,
            self.flags.join(","),
            self.category,
            self.comment
        )
    }
}
#[derive(Default)]
struct ItemsFileV1 {
    items: HashMap<CompactString, ItemV1>,
    shared_emails: Vec<CompactString>,
}
impl ItemsFileV1 {
    fn next_month(&self) -> Self {
        let repeat_str = CompactString::const_new("repeat");

        let mut new_items = HashMap::new();
        let mut non_repeating_categories: HashMap<&str, (u16, Vec<&str>)> = HashMap::new();

        for item in self.items.values() {
            if item.flags.contains(&repeat_str) {
                new_items.insert(item.id.clone(), item.clone());
            } else {
                let empty_for = item
                    .flags
                    .iter()
                    .map(|s| parse_empty_for_flag(s.as_str()))
                    .find(Option::is_some)
                    .flatten()
                    .unwrap_or(0);
                if let Some((prev, flags)) =
                    non_repeating_categories.get_mut(item.category.as_str())
                {
                    if empty_for < *prev {
                        *prev = empty_for
                    }
                    // remove flags which don't exist in `item.flags`
                    flags.retain(|flag| item.flags.iter().any(|f1| f1 == flag));
                } else {
                    non_repeating_categories.insert(
                        item.category.as_str(),
                        (
                            empty_for,
                            item.flags
                                .iter()
                                .map(|s| s.as_str())
                                .filter(|s| parse_empty_for_flag(s).is_none())
                                .collect(),
                        ),
                    );
                }
            }
        }
        for (category, (empty_for, flags)) in non_repeating_categories {
            let id = new_id();
            new_items.insert(
                id.clone(),
                ItemV1 {
                    id,
                    value: 0.,
                    flags: flags
                        .into_iter()
                        .map(|s| CompactString::new(s))
                        .chain(once(format_compact!("_empty_for_{empty_for}")))
                        .collect(),
                    category: CompactString::new(category),
                    comment: CompactString::new(""),
                },
            );
        }
        ItemsFileV1 {
            items: new_items,
            shared_emails: self.shared_emails.clone(),
        }
    }
}
impl FromStr for ItemsFileV1 {
    type Err = CompactString;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lines = s.split('\n');
        let mut items = HashMap::new();
        let mut shared_emails = Vec::new();
        let mut emails_done = false;
        for line in lines {
            if line.is_empty() {
                emails_done = true;
                continue;
            }
            if emails_done {
                let item = ItemV1::from_str(line)?;
                items.insert(item.id.clone(), item);
            } else {
                shared_emails.push(line.to_compact_string());
            }
        }
        Ok(Self {
            items,
            shared_emails,
        })
    }
}

fn parse_empty_for_flag(flag: &str) -> Option<u16> {
    flag.strip_prefix("_empty_for_")?.parse().ok()
}
fn splitn<const N: usize>(s: &str, sep: char) -> Option<[&str; N]> {
    let mut arr = [""; N];
    let mut iter = s.split(sep);
    for s in &mut arr {
        let next = iter.next()?;
        println!("next {next}");
        *s = next;
    }
    if iter.next().is_some() {
        println!("too many");
        return None;
    }
    Some(arr)
}
fn new_id() -> CompactString {
    format_compact!("{:X}", rand::random::<u32>())
}

async fn create_file(path: impl AsRef<Path>) -> Result<tokio::fs::File, io::Error> {
    let path: &Path = path.as_ref();
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    tokio::fs::File::create(path).await
}
async fn write_file(path: impl AsRef<Path>, contents: &[u8]) -> Result<(), io::Error> {
    let mut file = create_file(path).await?;
    file.write_all(contents).await
}
