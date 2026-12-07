//! Streaming FNV-1a 64-bit hasher, `CanonicalHash` trait, and declarative
//! structural-encoding macros.

use crate::rational::Rational;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Streaming FNV-1a 64-bit hasher with explicit length-prefixed, domain-separated
/// canonical framing.
#[derive(Debug, Clone)]
pub struct FingerprintHasher {
    state: u64,
}

impl Default for FingerprintHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl FingerprintHasher {
    pub fn new() -> Self {
        Self { state: FNV_OFFSET }
    }

    /// Write a length-prefixed string part in the legacy decimal-prefixed format
    /// (`"<len>:<bytes>"`), preserving exact compatibility for [`hash_parts`] and
    /// [`stable_fingerprint`].
    pub fn write(&mut self, part: &str) {
        // Length-prefix each part so that ("ab", "c") and ("a", "bc") differ.
        self.write_decimal_len_prefix(part.len());
        self.write_raw(part.as_bytes());
    }

    fn write_decimal_len_prefix(&mut self, mut len: usize) {
        // Format decimal digits + ':' onto a stack buffer (no heap allocation).
        let mut buf = [0u8; 24];
        let mut idx = buf.len() - 1;
        buf[idx] = b':';
        if len == 0 {
            idx -= 1;
            buf[idx] = b'0';
        } else {
            while len > 0 {
                idx -= 1;
                buf[idx] = b'0' + (len % 10) as u8;
                len /= 10;
            }
        }
        self.write_raw(&buf[idx..]);
    }

    fn write_raw(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.state ^= u64::from(byte);
            self.state = self.state.wrapping_mul(FNV_PRIME);
        }
    }

    fn write_byte(&mut self, byte: u8) {
        self.state ^= u64::from(byte);
        self.state = self.state.wrapping_mul(FNV_PRIME);
    }

    fn write_len(&mut self, len: usize) {
        // Cast to u64 little-endian so 32-bit and 64-bit targets agree byte-for-byte.
        self.write_raw(&(len as u64).to_le_bytes());
    }

    fn write_bytes_prefixed(&mut self, bytes: &[u8]) {
        self.write_len(bytes.len());
        self.write_raw(bytes);
    }

    /// Write a domain-separation tag.
    pub fn write_tag(&mut self, tag: &str) {
        self.write_byte(b'T');
        self.write_bytes_prefixed(tag.as_bytes());
    }

    /// Write a canonical UTF-8 string value.
    pub fn write_str(&mut self, value: &str) {
        self.write_byte(b'S');
        self.write_bytes_prefixed(value.as_bytes());
    }

    /// Write a canonical boolean value.
    pub fn write_bool(&mut self, value: bool) {
        self.write_byte(b'B');
        self.write_byte(u8::from(value));
    }

    /// Write a canonical `u32` (little-endian).
    pub fn write_u32(&mut self, value: u32) {
        self.write_byte(b'U');
        self.write_raw(&value.to_le_bytes());
    }

    /// Write a canonical `u64` (little-endian).
    pub fn write_u64(&mut self, value: u64) {
        self.write_byte(b'W');
        self.write_raw(&value.to_le_bytes());
    }

    /// Write a canonical `i32` (little-endian).
    pub fn write_i32(&mut self, value: i32) {
        self.write_byte(b'I');
        self.write_raw(&value.to_le_bytes());
    }

    /// Write a canonical `i64` (little-endian).
    pub fn write_i64(&mut self, value: i64) {
        self.write_byte(b'J');
        self.write_raw(&value.to_le_bytes());
    }

    /// Write a canonical normalized [`Rational`] (numerator and denominator as `i64` LE).
    pub fn write_rational(&mut self, value: Rational) {
        self.write_byte(b'Q');
        self.write_raw(&value.numerator().to_le_bytes());
        self.write_raw(&value.denominator().to_le_bytes());
    }

    pub(super) fn begin_struct(&mut self, name: &str) {
        self.write_byte(b'<');
        self.write_bytes_prefixed(name.as_bytes());
    }

    pub(super) fn end_struct(&mut self) {
        self.write_byte(b'>');
    }

    pub(super) fn write_field(&mut self, name: &str) {
        self.write_byte(b'F');
        self.write_bytes_prefixed(name.as_bytes());
    }

    pub(super) fn write_variant(&mut self, enum_name: &str, variant: &str) {
        self.write_byte(b'V');
        self.write_bytes_prefixed(enum_name.as_bytes());
        self.write_bytes_prefixed(variant.as_bytes());
    }

    pub(super) fn write_canonical<T: CanonicalHash + ?Sized>(&mut self, value: &T) {
        value.canonical_hash(self);
    }

    pub(super) fn write_named_field<T: CanonicalHash + ?Sized>(&mut self, name: &str, value: &T) {
        self.write_field(name);
        value.canonical_hash(self);
    }

    pub(super) fn write_map<K, V>(
        &mut self,
        map: &BTreeMap<K, V>,
        mut encode_key: impl FnMut(&mut Self, &K),
        mut encode_value: impl FnMut(&mut Self, &V),
    ) {
        self.write_byte(b'M');
        self.write_len(map.len());
        for (key, value) in map {
            encode_key(self, key);
            encode_value(self, value);
        }
        self.write_byte(b'E');
    }

    pub(super) fn finish_u64(self) -> u64 {
        self.state
    }

    pub fn finish(self) -> String {
        format!("fnv1a64:{:016x}", self.state)
    }
}

/// Hash an ordered list of string parts into a stable fingerprint string.
pub fn hash_parts(parts: &[String]) -> String {
    let mut hasher = FingerprintHasher::new();
    for part in parts {
        hasher.write(part);
    }
    hasher.finish()
}

/// Hash an ordered list of string slices into a stable fingerprint string.
pub fn stable_fingerprint<I, S>(parts: I) -> String
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut hasher = FingerprintHasher::new();
    for part in parts {
        hasher.write(part.as_ref());
    }
    hasher.finish()
}

/// Internal canonical byte-stream encoder for deterministic rule-pack digests.
///
/// Every implementation must preserve the exact `pcgen-rust/rules/v2` wire
/// framing with zero `Debug` formatting, exhaustive enum matching, and explicit
/// struct destructuring.
pub(super) trait CanonicalHash {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher);
}

impl<T: CanonicalHash + ?Sized> CanonicalHash for &T {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        (**self).canonical_hash(hasher);
    }
}

impl<T: CanonicalHash + ?Sized> CanonicalHash for Box<T> {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        (**self).canonical_hash(hasher);
    }
}

impl CanonicalHash for str {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_str(self);
    }
}

impl CanonicalHash for String {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_str(self);
    }
}

impl CanonicalHash for bool {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_bool(*self);
    }
}

impl CanonicalHash for u32 {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_u32(*self);
    }
}

impl CanonicalHash for u64 {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_u64(*self);
    }
}

impl CanonicalHash for usize {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_u64(*self as u64);
    }
}

impl CanonicalHash for i32 {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_i32(*self);
    }
}

impl CanonicalHash for i64 {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_i64(*self);
    }
}

impl CanonicalHash for Rational {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_rational(*self);
    }
}

impl<T: CanonicalHash> CanonicalHash for Option<T> {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            None => hasher.write_byte(b'N'),
            Some(value) => {
                hasher.write_byte(b'P');
                value.canonical_hash(hasher);
            }
        }
    }
}

impl<T: CanonicalHash> CanonicalHash for [T] {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_byte(b'[');
        hasher.write_len(self.len());
        for item in self {
            item.canonical_hash(hasher);
        }
        hasher.write_byte(b']');
    }
}

impl<T: CanonicalHash> CanonicalHash for Vec<T> {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        self.as_slice().canonical_hash(hasher);
    }
}

impl<T: CanonicalHash> CanonicalHash for BTreeSet<T> {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_byte(b'{');
        hasher.write_len(self.len());
        for item in self {
            item.canonical_hash(hasher);
        }
        hasher.write_byte(b'}');
    }
}

impl<K: CanonicalHash, V: CanonicalHash> CanonicalHash for BTreeMap<K, V> {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        hasher.write_map(
            self,
            |h, key| key.canonical_hash(h),
            |h, value| value.canonical_hash(h),
        );
    }
}

impl<A: CanonicalHash, B: CanonicalHash> CanonicalHash for (A, B) {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        self.0.canonical_hash(hasher);
        self.1.canonical_hash(hasher);
    }
}

/// Implement [`CanonicalHash`] for a struct using exhaustive field destructuring.
///
/// Any newly added field on `$ty` causes a compile error until either added to
/// the hashed field list or explicitly listed under `ignore { ... }`.
macro_rules! canonical_struct {
    ($ty:ident { $($field:ident),+ $(,)? }) => {
        impl $crate::fingerprint::hasher::CanonicalHash for $ty {
            fn canonical_hash(&self, hasher: &mut $crate::fingerprint::hasher::FingerprintHasher) {
                let Self { $($field),+ } = self;
                hasher.begin_struct(stringify!($ty));
                $(
                    hasher.write_named_field(stringify!($field), $field);
                )+
                hasher.end_struct();
            }
        }
    };
    ($ty:ident { $($field:ident),+ $(,)? } ignore { $($ignored:ident),+ $(,)? }) => {
        impl $crate::fingerprint::hasher::CanonicalHash for $ty {
            fn canonical_hash(&self, hasher: &mut $crate::fingerprint::hasher::FingerprintHasher) {
                let Self { $($field),+, $($ignored: _),+ } = self;
                hasher.begin_struct(stringify!($ty));
                $(
                    hasher.write_named_field(stringify!($field), $field);
                )+
                hasher.end_struct();
            }
        }
    };
}

/// Implement [`CanonicalHash`] for an enum using an exhaustive `match`.
///
/// Supports a shorthand for unit-only enums and grouped `unit` / `tuple` /
/// `fields` sections for data-carrying enums (zero recursion depth, compile-time
/// exhaustiveness over variants and variant fields).
macro_rules! canonical_enum {
    ($ty:ident { $($var:ident),+ $(,)? }) => {
        impl $crate::fingerprint::hasher::CanonicalHash for $ty {
            fn canonical_hash(&self, hasher: &mut $crate::fingerprint::hasher::FingerprintHasher) {
                match self {
                    $(
                        Self::$var => hasher.write_variant(stringify!($ty), stringify!($var)),
                    )+
                }
            }
        }
    };
    (
        $ty:ident {
            $(unit: [ $($uvar:ident),* $(,)? ],)?
            $(tuple: [ $($tvar:ident ( $($telem:ident),+ $(,)? )),* $(,)? ],)?
            $(fields: [ $($svar:ident { $($sfield:ident),+ $(,)? }),* $(,)? ],)?
        }
    ) => {
        impl $crate::fingerprint::hasher::CanonicalHash for $ty {
            fn canonical_hash(&self, hasher: &mut $crate::fingerprint::hasher::FingerprintHasher) {
                match self {
                    $($(
                        Self::$uvar => {
                            hasher.write_variant(stringify!($ty), stringify!($uvar));
                        }
                    )*)?
                    $($(
                        Self::$tvar($($telem),+) => {
                            hasher.write_variant(stringify!($ty), stringify!($tvar));
                            $(hasher.write_canonical($telem);)+
                        }
                    )*)?
                    $($(
                        Self::$svar { $($sfield),+ } => {
                            hasher.write_variant(stringify!($ty), stringify!($svar));
                            $(hasher.write_named_field(stringify!($sfield), $sfield);)+
                        }
                    )*)?
                }
            }
        }
    };
}

pub(super) use canonical_enum;
pub(super) use canonical_struct;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_parts_is_separator_safe() {
        let ab = hash_parts(&["ab".to_string(), "c".to_string()]);
        let bc = hash_parts(&["a".to_string(), "bc".to_string()]);
        assert_ne!(ab, bc);
    }

    #[test]
    fn decimal_len_prefix_matches_legacy_format_bytes() {
        // Verify zero-alloc decimal length prefix matches `format!("{}:", s.len())` exactly.
        for sample in ["", "a", "hello", "0123456789abcdef"] {
            let mut h1 = FingerprintHasher::new();
            h1.write(sample);

            let mut h2 = FingerprintHasher::new();
            let prefix = format!("{}:", sample.len());
            h2.write_raw(prefix.as_bytes());
            h2.write_raw(sample.as_bytes());

            assert_eq!(h1.finish(), h2.finish(), "mismatch on sample '{sample}'");
        }
    }
}
