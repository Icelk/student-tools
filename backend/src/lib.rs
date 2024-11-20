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
