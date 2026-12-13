// SPDX-License-Identifier: MIT OR Apache-2.0
//! `SmolStrBuilder` doesn't have enough features for my use.
//! This is a re-implementation of it that has those features

use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::iter::repeat_n;

use smol_str::SmolStr;

const MAX_INLINE: usize = 23;

/// do not construct variants manually
pub enum SmolStrBuilder2 {
    Inline {
        size: usize,
        // buffer must always be valid utf-8
        buffer: [u8; MAX_INLINE],
    },
    Heap(String),
}

impl Default for SmolStrBuilder2 {
    fn default() -> Self {
        Self::Inline {
            size: 0,
            buffer: [0; MAX_INLINE],
        }
    }
}

impl SmolStrBuilder2 {
    pub fn new() -> Self {
        Self::default()
    }
    #[expect(unsafe_code, reason = "validated utf-8 buffer invariant")]
    pub fn finish(self) -> SmolStr {
        match self {
            SmolStrBuilder2::Inline { size, buffer } => {
                let buffer = &buffer[..size];
                // SAFETY: `Inline` only ever appends valid UTF-8 bytes and truncates on
                // character boundaries, so the live prefix is always valid UTF-8.
                SmolStr::new_inline(unsafe { str::from_utf8_unchecked(buffer) })
            }
            SmolStrBuilder2::Heap(text) => SmolStr::from(Arc::from(text.into_boxed_str())),
        }
    }
    pub fn len(&self) -> usize {
        match self {
            SmolStrBuilder2::Inline { size, .. } => *size,
            SmolStrBuilder2::Heap(text) => text.len(),
        }
    }
    #[expect(unsafe_code, reason = "validated utf-8 buffer invariant")]
    fn reserve(&mut self, n: usize) {
        match self {
            SmolStrBuilder2::Inline { size, buffer } => {
                if *size + n > MAX_INLINE {
                    let mut bytes = Vec::with_capacity(*size + n);
                    bytes.extend_from_slice(&buffer[..*size]);
                    // SAFETY: the copied inline prefix obeys the same UTF-8 invariant as
                    // `finish`, so promoting it into a heap `String` is sound.
                    *self = SmolStrBuilder2::Heap(unsafe { String::from_utf8_unchecked(bytes) });
                }
            }
            SmolStrBuilder2::Heap(text) => text.reserve(n),
        }
    }
    pub fn push(&mut self, c: char) {
        let len = c.len_utf8();
        self.reserve(len);
        match self {
            SmolStrBuilder2::Inline { size, buffer } => {
                // preserves utf-8: writes one codepoint (encoded). The write must stay
                // outside any `debug_assert!`: release builds drop those, which left the
                // inline buffer zeroed (every short name and string read as NULs).
                let written = c.encode_utf8(&mut buffer[*size..]).len();
                debug_assert_eq!(written, len, "utf8 horrors");
                *size += written;
            }
            SmolStrBuilder2::Heap(text) => text.push(c),
        }
    }
    pub fn push_str(&mut self, s: &str) {
        self.reserve(s.len());
        match self {
            SmolStrBuilder2::Inline { size, buffer } => {
                // preserves utf-8: writes a &str
                buffer[*size..][..s.len()].copy_from_slice(s.as_bytes());
                *size += s.len();
            }
            SmolStrBuilder2::Heap(text) => text.push_str(s),
        }
    }
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            SmolStrBuilder2::Inline { size, buffer } => &buffer[..*size],
            SmolStrBuilder2::Heap(text) => text.as_bytes(),
        }
    }
    // self.truncate(self.floor_char_boundary(len))
    pub fn truncate_floor(&mut self, len: usize) {
        // copy of `core::str::floor_char_boundary` for bytes
        #[expect(
            clippy::cast_possible_wrap,
            clippy::missing_assert_message,
            reason = "code from libcore"
        )]
        fn floor_char_boundary(text: &[u8], index: usize) -> usize {
            if index >= text.len() {
                text.len()
            } else {
                let mut i = index;
                while i > 0 && (text[i] as i8) < -0x40 {
                    i -= 1;
                }
                debug_assert!(i >= index.saturating_sub(3));
                i
            }
        }
        match self {
            SmolStrBuilder2::Inline { size, buffer } => {
                *size = floor_char_boundary(buffer, len.min(*size));
            }
            SmolStrBuilder2::Heap(text) => text.truncate(text.floor_char_boundary(len)),
        }
    }
    // TODO: use ascii::Char once it's stable
    pub fn push_repeated(&mut self, c: u8, n: usize) {
        assert!(c < 128, "bad char write");
        self.reserve(n);
        match self {
            SmolStrBuilder2::Inline { size, buffer } => {
                // preserves utf-8: writes ascii
                buffer[*size..][..n].fill(c);
                *size += n;
            }
            SmolStrBuilder2::Heap(text) => text.extend(repeat_n(c as char, n)),
        }
    }
    /// panics if first character isn't a byte
    #[expect(unsafe_code, reason = "single-byte ASCII replacement in valid string")]
    pub fn swap0(&mut self, c: u8) {
        assert!(c < 128, "bad char write");
        match self {
            SmolStrBuilder2::Inline { size, buffer } => {
                assert!(*size > 0, "out of bounds swap0");
                assert!(buffer[0] < 128, "bad swap0");
                buffer[0] = c;
            }
            SmolStrBuilder2::Heap(s) => {
                let substr = &mut s[..1];
                // SAFETY: `substr` is exactly one byte wide because `&mut s[..1]`
                // succeeded, so the current first character is ASCII. Replacing that
                // byte with another ASCII byte preserves UTF-8 validity and length.
                unsafe {
                    substr.as_bytes_mut()[0] = c;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::SmolStrBuilder2;

    /// Runs in `cargo test --release` too: pushed characters must reach the inline buffer
    /// with debug assertions off.
    #[test]
    fn push_writes_inline_and_heap_text() {
        let mut short = SmolStrBuilder2::new();
        for c in "play é".chars() {
            short.push(c);
        }
        assert_eq!(short.finish().as_str(), "play é");
        let long_text = "a longer name that no longer fits inline ✓";
        let mut long = SmolStrBuilder2::new();
        for c in long_text.chars() {
            long.push(c);
        }
        assert_eq!(long.finish().as_str(), long_text);
    }
}
