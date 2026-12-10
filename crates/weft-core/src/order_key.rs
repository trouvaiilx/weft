//! Base-62 jittered fractional indexing for sibling `order_key` generation (`ADR-0002`).

use crate::error::WeftError;
use crate::traits::JitterSource;

const BASE62_ALPHABET: &[u8; 62] =
    b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Returns `true` if `key` is a non-empty ASCII base-62 string whose final byte is not `'0'`.
pub fn is_valid_order_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    if bytes.is_empty() || bytes[bytes.len() - 1] == b'0' {
        return false;
    }
    bytes.iter().all(|b| b.is_ascii_alphanumeric())
}

/// Computes a valid base-62 fractional key strictly ordered between `prev` and `next`.
///
/// Both `prev` and `next` (when `Some`) must pass [`is_valid_order_key`], and when both are
/// provided, `prev < next` must hold in standard ASCII byte order.
pub fn fractional_between(
    prev: Option<&str>,
    next: Option<&str>,
    jitter: &mut (impl JitterSource + ?Sized),
) -> Result<String, WeftError> {
    if let Some(p) = prev {
        if !is_valid_order_key(p) {
            return Err(WeftError::InvalidOperation(
                "invalid prev order_key: must be non-empty base-62 and not end with '0'".into(),
            ));
        }
    }
    if let Some(n) = next {
        if !is_valid_order_key(n) {
            return Err(WeftError::InvalidOperation(
                "invalid next order_key: must be non-empty base-62 and not end with '0'".into(),
            ));
        }
    }
    if let (Some(p), Some(n)) = (prev, next) {
        if p >= n {
            return Err(WeftError::InvalidOperation(
                "fractional_between requires prev < next".into(),
            ));
        }
    }

    let prev_bytes = prev.unwrap_or("").as_bytes();
    let mut upper: Option<&[u8]> = next.map(str::as_bytes);
    let mut out = Vec::new();
    let mut i = 0usize;

    loop {
        let lo = prev_bytes.get(i).copied().map(digit_from_byte).unwrap_or(0);
        let hi = match upper {
            None => 62,
            Some(u) => u.get(i).copied().map(digit_from_byte).unwrap_or(62),
        };

        if lo == hi {
            out.push(BASE62_ALPHABET[lo as usize]);
            i += 1;
        } else if lo + 1 == hi {
            // Emitting `lo < hi` already keeps the prefix strictly smaller than `next`,
            // so we drop the upper bound (`hi = 62` for all remaining positions).
            out.push(BASE62_ALPHABET[lo as usize]);
            upper = None;
            i += 1;
        } else {
            let mid = (lo + hi) / 2;
            out.push(BASE62_ALPHABET[mid as usize]);
            break;
        }
    }

    let sample = jitter.next_u16() as usize;
    let s1 = (sample / 61) % 62;
    let s2 = (sample % 61) + 1;
    out.push(BASE62_ALPHABET[s1]);
    out.push(BASE62_ALPHABET[s2]);

    Ok(String::from_utf8(out).expect("base62 alphabet is valid ASCII"))
}

/// Generates `count` strictly increasing valid order keys strictly within `(left, right)`.
pub(crate) fn fractional_keys_between(
    left: Option<&str>,
    right: Option<&str>,
    count: usize,
    jitter: &mut (impl JitterSource + ?Sized),
) -> Result<Vec<String>, WeftError> {
    let mut slots: Vec<Option<String>> = vec![None; count];
    fill_balanced_keys(left, right, &mut slots, jitter)?;
    Ok(slots
        .into_iter()
        .map(|slot| slot.expect("every key slot populated"))
        .collect())
}

fn fill_balanced_keys(
    left: Option<&str>,
    right: Option<&str>,
    slots: &mut [Option<String>],
    jitter: &mut (impl JitterSource + ?Sized),
) -> Result<(), WeftError> {
    if slots.is_empty() {
        return Ok(());
    }
    let mid = slots.len() / 2;
    let mid_key = fractional_between(left, right, jitter)?;
    let (head, rest) = slots.split_at_mut(mid);
    let (center, tail) = rest.split_first_mut().expect("mid < slots.len()");
    fill_balanced_keys(left, Some(&mid_key), head, jitter)?;
    fill_balanced_keys(Some(&mid_key), right, tail, jitter)?;
    *center = Some(mid_key);
    Ok(())
}

fn digit_from_byte(b: u8) -> u8 {
    match b {
        b'0'..=b'9' => b - b'0',
        b'A'..=b'Z' => 10 + (b - b'A'),
        b'a'..=b'z' => 36 + (b - b'a'),
        _ => unreachable!("validated base-62 byte"),
    }
}
