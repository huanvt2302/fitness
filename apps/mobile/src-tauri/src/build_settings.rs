//! Addresses and public IDs fixed when the app is built. None of them is secret.

use fitness_mobile_core::BuildSettings;

const API_URL: Option<&str> = option_env!("FITNESS_API_URL");
const AUTH_URL: Option<&str> = option_env!("FITNESS_AUTH_URL");
/// The public page with the privacy policy.
const POLICY_URL: Option<&str> = option_env!("FITNESS_POLICY_URL");
const GOOGLE_CLIENT_ID: Option<&str> = option_env!("FITNESS_GOOGLE_CLIENT_ID");

// A wrong address stops the build instead of the first sign-in.
const _: () = assert!(is_usable(API_URL, cfg!(debug_assertions)), "FITNESS_API_URL must use https");
const _: () = assert!(is_usable(AUTH_URL, cfg!(debug_assertions)), "FITNESS_AUTH_URL must use https");
const _: () = assert!(is_usable(POLICY_URL, false), "FITNESS_POLICY_URL must use https");

pub fn build_settings() -> BuildSettings {
    BuildSettings {
        api_url: owned(API_URL),
        auth_url: owned(AUTH_URL),
        google_client_id: owned(GOOGLE_CLIENT_ID),
        policy_url: owned(POLICY_URL),
        #[cfg(debug_assertions)]
        dev_issuer: owned(option_env!("FITNESS_DEV_ISSUER")),
    }
}

/// CI passes an empty text for a value that is not set.
fn owned(value: Option<&str>) -> Option<String> {
    value.filter(|text| !text.is_empty()).map(str::to_owned)
}

/// Only HTTPS. A debug build may also use this computer or phone itself.
const fn is_usable(address: Option<&str>, debug: bool) -> bool {
    let Some(address) = address else { return true };
    let address = address.as_bytes();
    address.is_empty()
        || matches!(after(address, b"https://"), Some([_, ..]))
        || (debug && (is_here(address, b"http://localhost") || is_here(address, b"http://127.0.0.1")))
}

const fn is_here(address: &[u8], here: &[u8]) -> bool {
    matches!(after(address, here), Some([] | [b':' | b'/', ..]))
}

/// `strip_prefix` cannot run while the app is being compiled.
const fn after<'a>(text: &'a [u8], start: &[u8]) -> Option<&'a [u8]> {
    let Some((head, rest)) = text.split_at_checked(start.len()) else { return None };
    let mut i = 0;
    while i < start.len() {
        if head[i] != start[i] {
            return None;
        }
        i += 1;
    }
    Some(rest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_accepts_only_https() {
        for good in [None, Some(""), Some("https://api.example.test"), Some("https://api.example.test/x")] {
            assert!(is_usable(good, false) && is_usable(good, true), "{good:?}");
        }
        for bad in
            ["http://localhost:1", "http://127.0.0.1", "http://api.example.test", "https://", "api", "h"]
        {
            assert!(!is_usable(Some(bad), false), "{bad}");
        }
    }

    #[test]
    fn a_debug_build_may_use_this_computer_only() {
        for good in ["http://localhost", "http://localhost:58080", "http://127.0.0.1/x"] {
            assert!(is_usable(Some(good), true), "{good}");
        }
        for bad in
            ["http://localhost.example.test", "http://127.0.0.10", "http://10.0.2.2:1", "ftp://localhost"]
        {
            assert!(!is_usable(Some(bad), true), "{bad}");
        }
    }

    #[test]
    fn an_empty_value_is_not_set() {
        assert_eq!(owned(Some("")), None);
        assert_eq!(owned(Some("x")).as_deref(), Some("x"));
    }
}
