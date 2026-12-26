//! `filter_var($value, FILTER_VALIDATE_URL)`, which php2rs-compatibility-tools's
//! `filter_var()` does not reproduce yet. It belongs there; it is here
//! until then, checked against PHP with
//! `oracle/recorders/filter_validate_url.php`.
//!
//! The behaviour, from the PHP manual and the recorded vectors: only the
//! characters of RFC 1738 URLs are allowed; `parse_url()` must succeed
//! and find a scheme; `http` and `https` URLs need a host that is a valid
//! host name (or an IPv6 address in brackets); other schemes need a host
//! too, except `mailto`, `news` and `file`; the user and password may
//! hold only unreserved and sub-delimiter characters, `:` and
//! percent-escapes.
//!
//! Upstream: none

use std::net::Ipv6Addr;
use std::str;

use php2rs_compatibility_tools::value::url;

/// The characters `FILTER_SANITIZE_URL` keeps besides letters and
/// digits.
const URL_CHARACTERS: &[u8] = b"$-_.+!*'(),{}|\\^~[]`<>#%\";/?:@&=";

/// The characters a user name or password may hold besides letters,
/// digits and percent-escapes.
const USERINFO_CHARACTERS: &[u8] = b"-._~!$&'()*+,;=:";

/// Whether `filter_var($value, FILTER_VALIDATE_URL)` accepts `value`.
pub fn is_valid_url(value: &[u8]) -> bool {
    if !value
        .iter()
        .all(|byte| byte.is_ascii_alphanumeric() || URL_CHARACTERS.contains(byte))
    {
        return false;
    }
    let Some(url) = url::parse_url(value) else {
        return false;
    };
    let Some(scheme) = &url.scheme else {
        return false;
    };
    if scheme.eq_ignore_ascii_case(b"http") || scheme.eq_ignore_ascii_case(b"https") {
        let Some(host) = &url.host else {
            return false;
        };
        let bracketed_ipv6 = host.len() >= 2
            && host.first() == Some(&b'[')
            && host.last() == Some(&b']')
            && str::from_utf8(&host[1..host.len() - 1])
                .is_ok_and(|address| address.parse::<Ipv6Addr>().is_ok());
        if bracketed_ipv6 {
            return true;
        }
        if !is_valid_host_name(host) {
            return false;
        }
    }
    if url.host.is_none() && !matches!(scheme.as_slice(), b"mailto" | b"news" | b"file") {
        return false;
    }
    url.user.as_deref().is_none_or(is_valid_userinfo)
        && url.pass.as_deref().is_none_or(is_valid_userinfo)
}

/// `FILTER_VALIDATE_DOMAIN` with `FILTER_FLAG_HOSTNAME`: labels of
/// letters, digits and inner hyphens, at most 63 characters each and 253
/// in all; a final dot is ignored.
fn is_valid_host_name(host: &[u8]) -> bool {
    let end = if host.last() == Some(&b'.') {
        host.len() - 1
    } else {
        host.len()
    };
    if end > 253 {
        return false;
    }
    let Some(&first) = host.first() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    let mut label_length = 1;
    for index in 0..end {
        let byte = host[index];
        let next = host.get(index + 1).copied();
        if byte == b'.' {
            let previous_ok = index > 0 && host[index - 1].is_ascii_alphanumeric();
            if next == Some(b'.')
                || !previous_ok
                || !next.is_some_and(|next| next.is_ascii_alphanumeric())
            {
                return false;
            }
            label_length = 1;
        } else {
            // a hyphen is allowed, except as the last character of all
            let hyphen_ok = byte == b'-' && next.is_some();
            if label_length > 63 || (!hyphen_ok && !byte.is_ascii_alphanumeric()) {
                return false;
            }
            label_length += 1;
        }
    }
    true
}

/// A user name or password: unreserved and sub-delimiter characters,
/// `:`, and `%` with two hexadecimal digits.
fn is_valid_userinfo(userinfo: &[u8]) -> bool {
    let mut index = 0;
    while index < userinfo.len() {
        let byte = userinfo[index];
        if byte.is_ascii_alphanumeric() || USERINFO_CHARACTERS.contains(&byte) {
            index += 1;
        } else if byte == b'%'
            && userinfo
                .get(index + 1..index + 3)
                .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit))
        {
            index += 3;
        } else {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use php2rs_compatibility_tools::value::{Value, json};

    use super::is_valid_url;

    /// The `[input, accepted]` pairs PHP recorded.
    fn recorded() -> Vec<(Vec<u8>, bool)> {
        let data = include_str!("../tests/data/filter_validate_url.json");
        let Ok(Value::Array(pairs)) = json::decode_assoc(data.as_bytes(), 512, false) else {
            return Vec::new();
        };
        pairs
            .values()
            .filter_map(|pair| match pair {
                Value::Array(pair) => match (pair.get(&0.into()), pair.get(&1.into())) {
                    (Some(Value::String(input)), Some(Value::Bool(accepted))) => {
                        Some((input.as_bytes().to_vec(), *accepted))
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    #[test]
    fn matches_the_recorded_vectors() {
        let expected = recorded();
        let actual: Vec<(Vec<u8>, bool)> = expected
            .iter()
            .map(|(input, _)| (input.clone(), is_valid_url(input)))
            .collect();
        assert_eq!((56, expected), (actual.len(), actual));
    }
}
