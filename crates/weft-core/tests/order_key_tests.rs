use weft_core::order_key::{fractional_between, is_valid_order_key};
use weft_core::{DefaultRngJitter, JitterSource, WeftError};

#[derive(Debug, Clone, Copy)]
struct FixedJitter(u16);

impl JitterSource for FixedJitter {
    fn next_u16(&mut self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy)]
struct CountingJitter(u16);

impl JitterSource for CountingJitter {
    fn next_u16(&mut self) -> u16 {
        let cur = self.0;
        self.0 = self.0.wrapping_add(137);
        cur
    }
}

fn assert_valid_between(prev: Option<&str>, key: &str, next: Option<&str>) {
    assert!(
        is_valid_order_key(key),
        "generated key {key:?} must be valid base-62 and non-'0'-terminated"
    );
    if let Some(p) = prev {
        assert!(p < key, "expected prev {p:?} < key {key:?} (next={next:?})");
    }
    if let Some(n) = next {
        assert!(key < n, "expected key {key:?} < next {n:?} (prev={prev:?})");
    }
}

#[test]
fn validates_base62_and_non_zero_terminal_keys() {
    for valid in ["1", "01", "V01", "09AZaz", "1zV01", "z1"] {
        assert!(is_valid_order_key(valid), "{valid:?} should be valid");
    }

    for invalid in ["", "0", "00", "10", "V00", "a0", "1_2", "1-2", " 1", "1 "] {
        assert!(
            !is_valid_order_key(invalid),
            "{invalid:?} should be invalid"
        );
    }
}

#[test]
fn fractional_between_handles_canonical_and_adjacent_digit_cases() {
    let mut fixed = FixedJitter(0);

    let k_empty = fractional_between(None, None, &mut fixed).expect("between(None, None)");
    assert_valid_between(None, &k_empty, None);

    let k_15_2 = fractional_between(Some("15"), Some("2"), &mut fixed).expect("between(15, 2)");
    assert_valid_between(Some("15"), &k_15_2, Some("2"));

    let k_15_21 = fractional_between(Some("15"), Some("21"), &mut fixed).expect("between(15, 21)");
    assert_valid_between(Some("15"), &k_15_21, Some("21"));

    let k_1z_2 = fractional_between(Some("1z"), Some("2"), &mut fixed).expect("between(1z, 2)");
    assert_valid_between(Some("1z"), &k_1z_2, Some("2"));

    let k_none_01 = fractional_between(None, Some("01"), &mut fixed).expect("between(None, 01)");
    assert_valid_between(None, &k_none_01, Some("01"));
    assert!(
        k_none_01.starts_with("00"),
        "between(None, 01) should descend past leading zeros, got {k_none_01:?}"
    );

    let k_1_none = fractional_between(Some("1"), None, &mut fixed).expect("between(1, None)");
    assert_valid_between(Some("1"), &k_1_none, None);

    let k_z_none = fractional_between(Some("z"), None, &mut fixed).expect("between(z, None)");
    assert_valid_between(Some("z"), &k_z_none, None);

    let k_1_101 = fractional_between(Some("1"), Some("101"), &mut fixed).expect("between(1, 101)");
    assert_valid_between(Some("1"), &k_1_101, Some("101"));

    // Verify with real DefaultRngJitter too.
    let mut rng = DefaultRngJitter;
    for (p, n) in [
        (None, None),
        (Some("15"), Some("2")),
        (Some("15"), Some("21")),
        (Some("1z"), Some("2")),
        (None, Some("01")),
        (Some("1"), None),
    ] {
        let k = fractional_between(p, n, &mut rng).expect("between with DefaultRngJitter");
        assert_valid_between(p, &k, n);
    }
}

#[test]
fn fractional_between_rejects_inverted_equal_or_zero_terminated_bounds() {
    let mut jitter = FixedJitter(42);

    for (p, n) in [
        (Some("1"), Some("1")),
        (Some("2"), Some("1")),
        (Some("15"), Some("14")),
        (Some("0"), None),
        (Some("10"), Some("2")),
        (None, Some("0")),
        (None, Some("10")),
        (Some("1"), Some("20")),
        (Some(""), None),
        (None, Some("bad_key")),
    ] {
        let err = fractional_between(p, n, &mut jitter)
            .expect_err("invalid bounds must return InvalidOperation");
        assert!(
            matches!(err, WeftError::InvalidOperation(_)),
            "expected InvalidOperation for ({p:?}, {n:?}), got {err:?}"
        );
    }
}

#[test]
fn fractional_between_200_sequential_prepends_appends_and_bisections() {
    let mut jitter = CountingJitter(7);

    // 200 sequential appends
    let mut appends = Vec::with_capacity(200);
    let mut cur = fractional_between(None, None, &mut jitter).expect("initial key");
    assert_valid_between(None, &cur, None);
    appends.push(cur.clone());
    for _ in 1..200 {
        let next = fractional_between(Some(&cur), None, &mut jitter).expect("append key");
        assert_valid_between(Some(&cur), &next, None);
        cur = next.clone();
        appends.push(next);
    }
    for w in appends.windows(2) {
        assert!(w[0] < w[1], "appends not strictly increasing: {w:?}");
    }

    // 200 sequential prepends
    let mut prepends = Vec::with_capacity(200);
    let mut head = fractional_between(None, None, &mut jitter).expect("initial head");
    assert_valid_between(None, &head, None);
    prepends.push(head.clone());
    for _ in 1..200 {
        let prev = fractional_between(None, Some(&head), &mut jitter).expect("prepend key");
        assert_valid_between(None, &prev, Some(&head));
        head = prev.clone();
        prepends.push(prev);
    }
    for w in prepends.windows(2) {
        assert!(w[1] < w[0], "prepends not strictly decreasing: {w:?}");
    }

    // 200 sequential interior bisections
    let mut lo = fractional_between(None, None, &mut jitter).expect("lo");
    let mut hi = fractional_between(Some(&lo), None, &mut jitter).expect("hi");
    for step in 0..200 {
        let mid = fractional_between(Some(&lo), Some(&hi), &mut jitter).expect("bisect");
        assert_valid_between(Some(&lo), &mid, Some(&hi));
        if step % 2 == 0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
}
