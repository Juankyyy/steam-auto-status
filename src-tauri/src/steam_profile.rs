//! Read-only profile details from the running Steam client and its local cache.

use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SteamProfile {
    name: Option<String>,
    avatar_url: Option<String>,
}

#[cfg(windows)]
mod windows {
    use std::fs::File;
    use std::io::Read;
    use std::path::{Path, PathBuf};

    use base64::{engine::general_purpose::STANDARD, Engine};
    use keyvalues_parser::Vdf;
    use windows_registry::{Key, CURRENT_USER};

    use super::SteamProfile;
    use crate::steam;

    const STEAM_KEY: &str = r"Software\Valve\Steam";
    const STEAM_ID_BASE: u64 = 76561197960265728;

    #[derive(PartialEq, Eq)]
    struct ActiveAccount {
        pid: u32,
        account_id: u32,
    }

    fn active_account(key: &Key) -> Option<ActiveAccount> {
        let pid = key.get_u32("pid").ok()?;
        let account_id = key.get_u32("ActiveUser").ok()?;
        (pid != 0 && account_id != 0).then_some(ActiveAccount { pid, account_id })
    }

    fn read_limited(path: &Path, limit: u64) -> Option<Vec<u8>> {
        let mut bytes = Vec::new();
        File::open(path)
            .ok()?
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .ok()?;
        (bytes.len() as u64 <= limit).then_some(bytes)
    }

    fn persona_name(text: &str, steam_id: &str) -> Option<String> {
        let vdf = keyvalues_parser::parse(text.trim_start_matches('\u{feff}'))
            .map(Vdf::from)
            .ok()?;
        if vdf.key != "users" {
            return None;
        }
        let accounts = vdf.value.get_obj()?;
        let account = accounts.get(steam_id)?.first()?.get_obj()?;
        let name = account.get("PersonaName")?.first()?.get_str()?.trim();
        (!name.is_empty()).then(|| name.to_owned())
    }

    fn avatar_url(path: &Path) -> Option<String> {
        let png = read_limited(path, 512 * 1024)?;
        if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
            return None;
        }
        Some(format!("data:image/png;base64,{}", STANDARD.encode(png)))
    }

    pub(super) fn read() -> Option<SteamProfile> {
        let steam_key = CURRENT_USER.open(STEAM_KEY).ok()?;
        let active = steam_key.open("ActiveProcess").ok()?;
        let account = active_account(&active)?;
        if !steam::has_process(Some(account.pid)) {
            return None;
        }

        let steam_id = (STEAM_ID_BASE + u64::from(account.account_id)).to_string();
        let mut profile = SteamProfile {
            name: None,
            avatar_url: None,
        };
        if let Ok(path) = steam_key.get_string("SteamPath") {
            let config = PathBuf::from(path).join("config");
            if config.is_absolute() {
                profile.name = read_limited(&config.join("loginusers.vdf"), 64 * 1024)
                    .and_then(|bytes| persona_name(std::str::from_utf8(&bytes).ok()?, &steam_id));
                profile.avatar_url =
                    avatar_url(&config.join("avatarcache").join(format!("{steam_id}.png")));
            }
        }

        // A logout or account switch can happen while the cache is being read.
        (active_account(&active)? == account).then_some(profile)
    }

    #[cfg(test)]
    mod tests {
        use super::persona_name;

        #[test]
        fn selects_only_the_active_accounts_display_name() {
            let text = r#" "users" {
                "76561197960265729" {
                    "AccountName" "private-login"
                    "PersonaName" " Ana \"Ace\" "
                    "MostRecent" "0"
                }
                "76561197960265730" {
                    "AccountName" "other-login"
                    "MostRecent" "1"
                }
            } "#;
            assert_eq!(
                persona_name(text, "76561197960265729").as_deref(),
                Some("Ana \"Ace\"")
            );
            assert_eq!(persona_name(text, "76561197960265730"), None);
            assert_eq!(persona_name(text, "76561197960265731"), None);
        }
    }
}

pub fn read() -> Option<SteamProfile> {
    #[cfg(windows)]
    {
        windows::read()
    }
    #[cfg(not(windows))]
    {
        None
    }
}
