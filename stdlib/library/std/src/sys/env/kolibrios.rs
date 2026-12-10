//! Process-local Rust environment; stock KEX startup has no ambient envp.

use crate::collections::BTreeMap;
use crate::ffi::{OsStr, OsString};
use crate::io::{self, ErrorKind};
use crate::sync::Mutex;
pub use super::common::Env;

static VARS: Mutex<BTreeMap<OsString, OsString>> = Mutex::new(BTreeMap::new());

pub fn env() -> Env {
    Env::new(VARS.lock().unwrap().iter().map(|(key, value)| (key.clone(), value.clone())).collect())
}

pub fn getenv(key: &OsStr) -> Option<OsString> {
    VARS.lock().unwrap().get(key).cloned()
}

fn validate_key(key: &OsStr) -> io::Result<()> {
    let bytes = key.as_encoded_bytes();
    if bytes.is_empty() || bytes.iter().any(|b| matches!(b, 0 | b'=')) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "invalid environment variable name"));
    }
    Ok(())
}

pub unsafe fn setenv(key: &OsStr, value: &OsStr) -> io::Result<()> {
    validate_key(key)?;
    if value.as_encoded_bytes().contains(&0) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "environment variable value contains NUL"));
    }
    VARS.lock().unwrap().insert(key.to_owned(), value.to_owned());
    Ok(())
}

pub unsafe fn unsetenv(key: &OsStr) -> io::Result<()> {
    validate_key(key)?;
    VARS.lock().unwrap().remove(key);
    Ok(())
}

pub(crate) fn install_child_env(values: BTreeMap<OsString, OsString>) {
    *VARS.lock().unwrap() = values;
}
