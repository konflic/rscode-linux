//! mainThreadSecretState.ts over the macOS Keychain. Upstream encrypts each secret with Electron safeStorage,
//! whose key lives in the Keychain, and keeps it in application storage under `secret://<key>`. The port stores
//! each secret as a generic password item instead: service `Code - OSS Secret Storage`, account the same
//! `{"extensionId","key"}` key, so the Keychain encrypts it and no key handling is needed here. On Linux each
//! secret is a Secret Service item with the same `service` and `account` attributes (keytar's layout), on Windows a
//! Credential Manager credential (windows.rs).

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::rpc::{Arg, Message, Reply};

use futures::executor::block_on;
use oo7::Error as KeychainError;

const SERVICE: &str = "Code - OSS Secret Storage";

pub struct MainThreadSecretState {
    secrets: Secrets,
}

enum Secrets {
    Keyring(oo7::Keyring),
    /// Extension tests: application storage is in memory, and so are the secrets kept in it.
    Memory(BTreeMap<String, String>),
}

impl MainThreadSecretState {
    /// The default collection of the Secret Service (gnome-keyring, KWallet), unlocked.
    pub fn keychain() -> Result<Self, KeychainError> {
        let keyring = block_on(oo7::Keyring::new())?;
        block_on(keyring.unlock())?;
        Ok(MainThreadSecretState { secrets: Secrets::Keyring(keyring) })
    }

    pub fn in_memory() -> Self {
        MainThreadSecretState { secrets: Secrets::Memory(BTreeMap::new()) }
    }

    /// Request `req` from the host: the `$onDidChangePassword` argument to send first if a secret changed,
    /// and the reply. A Keychain failure rejects with its message.
    pub fn serve(&mut self, req: u32, method: &str, args: &[Arg]) -> (Option<Value>, Message) {
        match self.handle(method, args) {
            Ok((change, value)) => (change, Message::ReplyOk { req, value }),
            Err(error) => {
                let error = json!({ "$isError": true, "name": "Error", "message": error.to_string(), "stack": "" });
                (None, Message::ReplyErr { req, error: Some(error) })
            }
        }
    }

    fn handle(&mut self, method: &str, args: &[Arg]) -> Result<(Option<Value>, Reply), KeychainError> {
        let arg = |index: usize| match args.get(index) {
            Some(Arg::Json(Value::String(text))) => text.as_str(),
            _ => "",
        };
        let extension_id = arg(0);
        let key = json!({ "extensionId": extension_id, "key": arg(1) });
        let account = key.to_string();
        match method {
            "$getPassword" => Ok((None, self.get(&account)?.map_or(Reply::Empty, |secret| Reply::Json(Value::String(secret))))),
            "$setPassword" => {
                let value = arg(2);
                if self.get(&account)?.as_deref() == Some(value) {
                    return Ok((None, Reply::Empty));
                }
                self.set(&account, value)?;
                Ok((Some(key), Reply::Empty))
            }
            "$deletePassword" => {
                let deleted = self.delete(&account)?;
                Ok((deleted.then_some(key), Reply::Empty))
            }
            "$getKeys" => {
                let mut keys = Vec::new();
                for account in self.accounts()? {
                    let Ok(parsed) = serde_json::from_str::<Value>(&account) else { continue };
                    if parsed["extensionId"] == extension_id
                        && let Some(key) = parsed["key"].as_str()
                    {
                        keys.push(Value::String(key.to_owned()));
                    }
                }
                Ok((None, Reply::Json(Value::Array(keys))))
            }
            _ => Ok((None, Reply::Empty)),
        }
    }

    fn get(&self, account: &str) -> Result<Option<String>, KeychainError> {
        match &self.secrets {
            Secrets::Memory(secrets) => Ok(secrets.get(account).cloned()),
            Secrets::Keyring(keyring) => {
                let Some(item) = block_on(keyring.search_items(&[("service", SERVICE), ("account", account)]))?.into_iter().next() else { return Ok(None) };
                Ok(Some(String::from_utf8_lossy(&block_on(item.secret())?).into_owned()))
            }
        }
    }

    fn set(&mut self, account: &str, value: &str) -> Result<(), KeychainError> {
        match &mut self.secrets {
            Secrets::Memory(secrets) => {
                secrets.insert(account.to_owned(), value.to_owned());
                Ok(())
            }
            Secrets::Keyring(keyring) => block_on(keyring.create_item(SERVICE, &[("service", SERVICE), ("account", account)], value, true)),
        }
    }

    /// Whether a secret was there to delete.
    fn delete(&mut self, account: &str) -> Result<bool, KeychainError> {
        match &mut self.secrets {
            Secrets::Memory(secrets) => Ok(secrets.remove(account).is_some()),
            Secrets::Keyring(keyring) => {
                let items = block_on(keyring.search_items(&[("service", SERVICE), ("account", account)]))?;
                for item in &items {
                    block_on(item.delete())?;
                }
                Ok(!items.is_empty())
            }
        }
    }

    /// The account of every secret, for `secretStorageService.keys()`.
    fn accounts(&self) -> Result<Vec<String>, KeychainError> {
        let keyring = match &self.secrets {
            Secrets::Memory(secrets) => return Ok(secrets.keys().cloned().collect()),
            Secrets::Keyring(keyring) => keyring,
        };
        let mut accounts = Vec::new();
        for item in block_on(keyring.search_items(&[("service", SERVICE)]))? {
            accounts.extend(block_on(item.attributes())?.remove("account"));
        }
        Ok(accounts)
    }

}

/// The secret storage flow of extHostSecretState and mainThreadSecretState on a throwaway keychain file, so the
/// login keychain is never touched.
#[cfg(test)]
mod tests {

    use super::*;

    fn call(state: &mut MainThreadSecretState, method: &str, args: &[&str]) -> (Option<Value>, Value) {
        let args: Vec<Arg> = args.iter().map(|arg| Arg::Json(json!(arg))).collect();
        match state.serve(1, method, &args) {
            (change, Message::ReplyOk { value: Reply::Empty, .. }) => (change, Value::Null),
            (change, Message::ReplyOk { value: Reply::Json(value), .. }) => (change, value),
            (_, reply) => panic!("{method} failed: {reply:?}"),
        }
    }

    fn check_flow(state: &mut MainThreadSecretState) {
        assert_eq!(call(state, "$getPassword", &["pub.ext", "token"]), (None, Value::Null));
        let changed = Some(json!({ "extensionId": "pub.ext", "key": "token" }));
        assert_eq!(call(state, "$setPassword", &["pub.ext", "token", "s3cret"]), (changed.clone(), Value::Null));
        assert_eq!(call(state, "$setPassword", &["pub.ext", "token", "s3cret"]), (None, Value::Null), "unchanged value fires no event");
        call(state, "$setPassword", &["pub.ext", "other", "x"]);
        call(state, "$setPassword", &["pub.another", "token", "y"]);
        assert_eq!(call(state, "$getPassword", &["pub.ext", "token"]), (None, json!("s3cret")));
        let (_, keys) = call(state, "$getKeys", &["pub.ext"]);
        let mut keys: Vec<&str> = keys.as_array().unwrap().iter().map(|key| key.as_str().unwrap()).collect();
        keys.sort();
        assert_eq!(keys, ["other", "token"]);
        assert_eq!(call(state, "$deletePassword", &["pub.ext", "token"]), (changed, Value::Null));
        assert_eq!(call(state, "$deletePassword", &["pub.ext", "token"]), (None, Value::Null));
        assert_eq!(call(state, "$getPassword", &["pub.ext", "token"]), (None, Value::Null));
        assert_eq!(call(state, "$getPassword", &["pub.another", "token"]), (None, json!("y")));
    }

    /// oo7's file backend, the one it uses inside a Flatpak, stands in for the Secret Service.
    #[test]
    fn secrets_in_a_keyring() {
        let file = block_on(oo7::file::UnlockedKeyring::temporary(oo7::Secret::text("test"))).unwrap();
        let keyring = oo7::Keyring::File(std::sync::Arc::new(async_lock::RwLock::new(Some(oo7::file::Keyring::Unlocked(file)))), oo7::Secret::text("test"));
        check_flow(&mut MainThreadSecretState { secrets: Secrets::Keyring(keyring) });
    }

    #[test]
    fn secrets_in_memory() {
        check_flow(&mut MainThreadSecretState::in_memory());
    }
}
