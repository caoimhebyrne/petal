use std::str::Chars;

use crate::cursor::Cursor;

/// A wrapper around a string slice and a [`Chars`] iterator, which allows you to peek ahead past the next character
/// in the iterator.
pub struct CharCursor<'a> {
    /// The string slice that this cursor is wrapping.
    string: &'a str,

    /// The iterator over the characters of `source`.
    chars: Chars<'a>,
}

impl<'a> CharCursor<'a> {
    /// Create a new [`Cursor`] from a string slice.
    pub fn new(string: &'a str) -> Self {
        Self {
            string,
            chars: string.chars(),
        }
    }

    /// Return the offset that the cursor is currently at compared to the start of the source string.
    pub fn offset(&self) -> usize {
        // `as_str` returns a pointer to a string slice, which is cheap, and `len` just peeks into that slice's
        // metadata, so this operation is not expensive.
        self.string.len() - self.chars.as_str().len()
    }

    /// Return the character `n` positions ahead of the cursor, without advancing it. `peek_nth(0)` is equivalent to
    /// [`Cursor::peek`].
    pub fn peek_nth(&self, n: usize) -> Option<char> {
        // cloning the iterator is cheap, as it only clones the pointer that the iterator is currently at, alongside
        // some metadata.
        self.chars.clone().nth(n)
    }
}

impl Cursor<char> for CharCursor<'_> {
    fn consume(&mut self) -> Option<char> {
        self.chars.next()
    }

    fn peek(&mut self) -> Option<char> {
        self.peek_nth(0)
    }
}
