//! # TODO
//!
//! - [x] Calendar (two dropdowns, year and month)
//! - [x] edit view toggle
//! - [x] Search for category (fuzzy)
//! - [x] ignore with 0 value
//! - [x] make backend work
//! - [x] make query parameter date= and not just ?
//! - [x] impl auth on backend
//! - [x] Add "Create expense" & "Create income" when no search results found
//! - [x] Make same name for expense & income work
//! - [?] Add template button for empty month to populate with categories
//! - [x] LAUUUUNCH start using it!!
//! - [x] Add comment to UI
//! - [x] Make copying from pre month work
//! - [ ] keypad on phone when inputting numbers
//! - strategies for shared economy
//!     - one account each
//!     - m<space> before comment, makes it mutual (document in UI)
//!     - money spent that's mutual on each's card
//!     - make even:
//!         - split ratio
//!         - based on field both have that have been marked as mutual, can be list
//!         - show who needs to pay who
//!         - add button which adds this as a request, income for one & expense for another
//! - [ ] impl account page
//!     - [ ] requests feature (pair household, insert expenses in common (insert for both once
//!           accepted))
//!     - [ ] show mail & name & add logout button & delete account button
//! - [ ] Make copying from prev month increment spoil timer
//! - [ ] Make BG clickable in popup to cancel popup
//! - [ ] Add date to DB
//! - [ ] Preview next month's contents in frontend
//! - [ ] Add reset month button
//! - [x] implement server communication
//! - savings UI (what would this even be? because stuff grows all the time!)
//! - savings in sankey
//! - [x] rename values
//! - [ ] rename values (UI)
//! - offline mode
//! - allow copying results from shared budget to one's own next month disposable income (replaces
//!     previous with same name)

use kvarn::prelude::*;

use core::str;
use std::collections::HashSet;
use std::fmt::Write;
use std::iter::once;
use std::str::FromStr;

#[derive(serde::Deserialize)]
pub struct BackendOptions {
    path: CompactString,
    storage_path: PathBuf,
    accounts_file: PathBuf,
    accounts_secret_file: PathBuf,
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
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

/// (BLAKE3 hash, salt)
type AccountAuth = ([u8; 32], u128);
type Accounts = HashMap<String, AccountAuth>;
type AM<T> = Arc<Mutex<T>>;
pub fn backend(
    extensions: &mut Extensions,
    options: BackendOptions,
    config_path: PathBuf,
) -> extensions::RetSyncFut<'_, Result<(), String>> {
    Box::pin(async move {
        let accounts_file = config_path.join(options.accounts_file);
        let accounts: Accounts = tokio::fs::read(&accounts_file)
            .await
            .and_then(|bytes| {
                bincode::decode_from_slice(&bytes, bincode::config::standard())
                    .map(|(contents, _)| contents)
                    .map_err(|err| io::Error::other(format!("Failed to parse account file {err}")))
            })
            .or_else(|err| {
                if err.kind() == io::ErrorKind::NotFound {
                    Ok(HashMap::default())
                } else {
                    Err(err)
                }
            })
            .map_err(|err| format!("Failed to read account file {err}"))?;
        let accounts = Arc::new(Mutex::new(accounts));

        let secret = tokio::fs::read(config_path.join(options.accounts_secret_file))
            .await
            .map_err(|err| format!("Failed to read auth secret file: {err}"))?;

        let accounts1 = accounts.clone();
        let auth_config =
            kvarn_auth::Builder::new()
                // the authentication's scope is limited to routes starting with `/demo/`.
                // .with_cookie_path(options.path.as_str())
                .with_jwt_cookie_name("budget-jwt")
                .with_credentials_cookie_name("budget-credentials")
                .with_auth_page_name(format!("{}auth", options.path))
                .with_relaxed_httponly()
                .build::<(), _, _>(
                    move |user, password, _addr, _req| {
                        let accounts1 = accounts1.clone();
                        let user = user.to_compact_string();
                        let password = password.to_compact_string();
                        async move {
                            if accounts1.lock().await.get(user.as_str()).is_some_and(
                                |(hash, salt)| {
                                    let salted = format_compact!("{password}{salt:X}");
                                    blake3::hash(salted.as_bytes())
                                        == blake3::Hash::from_bytes(*hash)
                                },
                            ) {
                                kvarn_auth::Validation::Authorized(kvarn_auth::AuthData::Text(
                                    user.to_string(),
                                ))
                            } else {
                                kvarn_auth::Validation::Unauthorized
                            }
                        }
                    },
                    kvarn_auth::CryptoAlgo::EcdsaP256 { secret },
                );

        auth_config.mount(extensions);
        let login_status = auth_config.login_status();

        let storage_path = (config_path.join(options.storage_path))
            .to_string_lossy()
            .to_compact_string();

        extensions.add_prepare_single(
            format!("{}items", options.path),
            prepare!(
                req,
                host,
                _path,
                addr,
                move |storage_path: CompactString,
                      login_status: kvarn_auth::LoginStatusClosure<()>| {
                    let user =
                        if let kvarn_auth::Validation::Authorized(kvarn_auth::AuthData::Text(ad)) =
                            login_status(req, addr)
                        {
                            ad
                        } else {
                            return default_error_response(StatusCode::UNAUTHORIZED, host, None)
                                .await;
                        };

                    let Some(date) = parse::query(req.uri().query().unwrap_or(""))
                        .get("date")
                        .and_then(|date| date.value().parse::<Date>().ok())
                    else {
                        return default_error_response(
                            StatusCode::BAD_REQUEST,
                            host,
                            Some("date invalid in query parameter"),
                        )
                        .await;
                    };

                    match *req.method() {
                        Method::GET => {
                            let data = match ItemsFile::read_history(
                                storage_path,
                                &user,
                                date,
                                host,
                            )
                            .await
                            {
                                Err(err) => return err,
                                Ok(v) => v,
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

                            let data = match ItemsFile::read_history(
                                storage_path,
                                &user,
                                date,
                                host,
                            )
                            .await
                            {
                                Err(err) => return err,
                                Ok(v) => match ItemsFile::parse(&v) {
                                    Ok(v) => v,
                                    Err(err) => {
                                        return default_error_response(
                                            StatusCode::INTERNAL_SERVER_ERROR,
                                            host,
                                            Some(&err),
                                        )
                                        .await
                                    }
                                },
                            };

                            let Ok(mut file) =
                                create_file(ItemsFile::save_path(storage_path, &user, date)).await
                            else {
                                return default_error_response(
                                    StatusCode::INTERNAL_SERVER_ERROR,
                                    host,
                                    Some("failed to write to fs"),
                                )
                                .await;
                            };
                            let mut latest = data.into_latest_inner();
                            latest.add_item(ItemV1::new(value, category, comment));
                            let data = ItemsFile::V1(latest).into_bytes();
                            let _ = file.write_all(&data).await;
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

                            let file = match ItemsFile::read_parse(storage_path, &user, date, host)
                                .await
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
                            if write_file(ItemsFile::save_path(storage_path, &user, date), &data)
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
                            let Ok(Some(data)) =
                                ItemsFile::read_parse(storage_path, &user, date, host).await
                            else {
                                return default_error_response(
                                    StatusCode::INTERNAL_SERVER_ERROR,
                                    host,
                                    None,
                                )
                                .await;
                            };

                            let Ok(body) = req.body_mut().read_to_bytes(128).await else {
                                return default_error_response(StatusCode::BAD_REQUEST, host, None)
                                    .await;
                            };
                            let Ok(body) = str::from_utf8(&body) else {
                                return default_error_response(StatusCode::BAD_REQUEST, host, None)
                                    .await;
                            };
                            let mut latest = data.into_latest_inner();
                            latest.items.remove(body);
                            let data = ItemsFile::V1(latest).into_bytes();

                            if tokio::fs::write(
                                ItemsFile::save_path(storage_path, &user, date),
                                &data,
                            )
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
                            return default_error_response(
                                StatusCode::METHOD_NOT_ALLOWED,
                                host,
                                None,
                            )
                            .await
                        }
                    }
                }
            ),
        );
        let email_throttle = Arc::new(Mutex::new(HashSet::new()));
        let tokens = Arc::new(Mutex::new(HashMap::new()));
        let account_api_path = format!("{}account", options.path);
        extensions.add_prepare_single(
            account_api_path.clone(),
            prepare!(
                req,
                host,
                _,
                _long_name_to_fix_formatting,
                move |accounts: AM<Accounts>,
                      email_throttle: AM<HashSet<CompactString>>,
                      tokens: AM<HashMap<u128, tokio::sync::mpsc::Sender<()>>>,
                      account_api_path: String,
                      accounts_file: PathBuf| {
                    match *req.method() {
                        Method::POST => {
                            let Ok(body) = req.body_mut().read_to_bytes(512).await else {
                                return default_error_response(StatusCode::BAD_REQUEST, host, None)
                                    .await;
                            };
                            let Some((email, password)) =
                                str::from_utf8(&body).ok().and_then(|s| s.split_once('\n'))
                            else {
                                return default_error_response(
                                    StatusCode::BAD_REQUEST,
                                    host,
                                    Some("body has to have email and password"),
                                )
                                .await;
                            };

                            // throttle email
                            if !email_throttle
                                .lock()
                                .await
                                .insert(CompactString::new(email))
                            {
                                return default_error_response(
                                    StatusCode::TOO_MANY_REQUESTS,
                                    host,
                                    Some("wait a minute to try again"),
                                )
                                .await;
                            }
                            let email_throttle = email_throttle.clone();
                            let email1 = CompactString::new(email);
                            tokio::spawn(async move {
                                tokio::time::sleep(Duration::from_secs(60)).await;
                                email_throttle.lock().await.remove(&email1);
                            });

                            let token: u128 = rand::random();

                            if !accounts.lock().await.contains_key(email) {
                                let mut parts = req.uri().clone().into_parts();
                                parts.path_and_query = Some(
                                    format_compact!("{account_api_path}?token={token:X}")
                                        .parse()
                                        .expect("failed to parse path"),
                                );
                                let link = Uri::from_parts(parts)
                                    .expect("uri failed to be constructed from parts");
                                info!("Sending email with link to verify mail: {link}");
                                // send email
                                let content = format!(
                                    "<p>You've created an account for Icelk's budget planner. \
                                    Press <a href=\"{link}\">this link</a> \
                                    to verify your email.</p> \
                                    <p>If you have not registred an account, \
                                    you may ignore this message.</p>
                                    <p><a href='https://icelk.dev/budget/'>icelk.dev</a></p>",
                                );

                                if let Err(err) =
                                    send_mail(email, &content, "Verify your budget planner account")
                                {
                                    error!("Failed to send verification email: {err}");
                                }
                            }

                            let (tx, mut rx) = tokio::sync::mpsc::channel(1);
                            let timeout = Duration::from_secs(60 * 15);
                            tokens.lock().await.insert(token, tx);
                            let tokens = tokens.clone();
                            tokio::spawn(async move {
                                tokio::time::sleep(timeout).await;
                                tokens.lock().await.remove(&token);
                            });

                            if tokio::time::timeout(timeout, rx.recv())
                                .await
                                .ok()
                                .flatten()
                                .is_some()
                            {
                                // email verified, create account!
                                let salt = rand::random();
                                let salted = format_compact!("{password}{salt:X}");
                                let mut lock = accounts.lock().await;
                                lock.insert(
                                    email.to_string(),
                                    (*blake3::hash(salted.as_bytes()).as_bytes(), salt),
                                );
                                if let Err(err) = save_accounts(&lock, accounts_file).await {
                                    error!("Failed to save accounts: {err}")
                                }
                            }

                            FatResponse::no_cache(Response::default())
                        }
                        Method::GET => {
                            let Some(token) = parse::query(req.uri().query().unwrap_or(""))
                                .get("token")
                                .and_then(|token| u128::from_str_radix(token.value(), 16).ok())
                            else {
                                return default_error_response(
                                    StatusCode::BAD_REQUEST,
                                    host,
                                    Some("expected token query param"),
                                )
                                .await;
                            };
                            {
                                let mut lock = tokens.lock().await;
                                if let Some(tx) = lock.remove(&token) {
                                    let _ = tx.send(()).await;
                                }
                            }
                            const BODY: &[u8] = b"Verification successful. \
                                                Please return to your previous tab.";
                            FatResponse::no_cache(Response::new(Bytes::from_static(BODY)))
                        }
                        _ => {
                            default_error_response(StatusCode::METHOD_NOT_ALLOWED, host, None).await
                        }
                    }
                }
            ),
        );
        Ok(())
    })
}

async fn save_accounts(accounts: &Accounts, accounts_path: &Path) -> io::Result<()> {
    let encoded = bincode::encode_to_vec(accounts, bincode::config::standard())
        .expect("failed to serialize accounts");
    tokio::fs::write(accounts_path, &encoded).await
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
    fn parse(bytes: &[u8]) -> Result<Self, CompactString> {
        let s = core::str::from_utf8(bytes).unwrap();
        s.parse()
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
        Self::parse(&read).map(Some)
    }
    fn into_bytes(self) -> Bytes {
        let latest = self.into_latest();
        latest.to_bytes()
    }
    async fn read_history(
        storage_path: &str,
        user: &str,
        date: Date,
        host: &Host,
    ) -> Result<Bytes, FatResponse> {
        match ItemsFile::read(storage_path, user, date, host).await {
            Err(err) => {
                Err(
                    default_error_response(StatusCode::INTERNAL_SERVER_ERROR, host, Some(&err))
                        .await,
                )
            }
            Ok(Some(v)) => Ok(v),
            Ok(None) => {
                // println!("Search for history");
                let walkdir = walkdir::WalkDir::new(format!("{storage_path}/{user}"));
                let files: Vec<_> = walkdir
                    .sort_by_file_name()
                    .min_depth(1)
                    .into_iter()
                    .filter_map(|entry| Some(entry.ok()?.into_path()))
                    .collect();
                // println!("{:?}", files);
                let needle = PathBuf::from(format!("{date}.txt"));
                let precedent = if let Some(idx) = files
                    .binary_search_by(|a| {
                        a.components()
                            .next_back()
                            .unwrap()
                            .cmp(&needle.components().next_back().unwrap())
                    })
                    .err()
                {
                    // idx is where it should be inserted (a.k.a. where the next
                    // after is right now), so we're interested in idx - 1
                    // read old file & copy recurring & decrement
                    if idx == 0 {
                        // no precedent
                        ItemsFile::DEFAULT_BYTES
                    } else {
                        // println!("Got match: {:?} {}", files[idx - 1], idx);
                        let date = files[idx - 1].file_stem().unwrap().to_str().unwrap();
                        let Ok(date) = date.parse() else {
                            return Err(default_error_response(
                                StatusCode::INTERNAL_SERVER_ERROR,
                                host,
                                Some("invalid file names in data directory"),
                            )
                            .await);
                        };
                        match ItemsFile::read_parse(storage_path, user, date, host).await {
                            Ok(Some(v)) => {
                                // change with new data version
                                let v = v.into_latest_inner();
                                let v = v.next_month();
                                ItemsFile::V1(v).to_bytes()
                            }
                            _ => ItemsFile::DEFAULT_BYTES,
                        }
                    }
                } else {
                    // no precedent
                    ItemsFile::DEFAULT_BYTES
                };
                Ok(precedent)
            }
        }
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
#[derive(Clone, Debug)]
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
#[derive(Default, Debug)]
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
    fn add_item(&mut self, item: ItemV1) {
        self.items.insert(item.id.clone(), item);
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
    let mut iter = s.splitn(N, sep);
    for s in &mut arr {
        let next = iter.next()?;
        *s = next;
    }
    if iter.next().is_some() {
        eprintln!("SHOULD NEVER HAPPEN");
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

fn send_mail(to: &str, content: &str, subject: &str) -> Result<(), CompactString> {
    use lettre::message::header::ContentType;
    use lettre::message::Message;
    use lettre::Transport;

    let transport = lettre::transport::smtp::SmtpTransport::unencrypted_localhost();

    let mail = Message::builder()
        .from("Icelk budget <noreply@icelk.dev>".parse().unwrap())
        .reply_to(
            "Icelk budget management <budget@icelk.dev>"
                .parse()
                .unwrap(),
        )
        .to(to
            .parse()
            .map_err(|_| CompactString::from("failed to parse recipient"))?)
        .subject(subject)
        .header(ContentType::TEXT_HTML)
        .body(content.to_string())
        .unwrap();
    if let Err(err) = transport.send(&mail) {
        error!("Failed to send mail about {subject} to {to}: {err}");
        Err(err.to_compact_string())
    } else {
        Ok(())
    }
}
