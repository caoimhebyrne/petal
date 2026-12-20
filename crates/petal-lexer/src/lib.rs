mod cursor;
mod token;

use petal_core::Span;

pub use crate::{cursor::*, token::*};

struct Lexer<'a> {
    source: &'a str,

    /// The [`Cursor`] to consume characters from.
    cursor: CharCursor<'a>,
}

impl<'a> Lexer<'a> {
    /// Create a new [`Lexer`] from a string slice.
    pub fn new(string: &'a str) -> Self {
        Self {
            source: string,
            cursor: CharCursor::new(string),
        }
    }

    /// Return the token at the lexer's current position, advancing its cursor.
    pub fn next_token(&mut self) -> Option<Token> {
        // Before we parse a token, we must consume any whitespace, otherwise the offsets will be all wrong.
        loop {
            self.cursor.consume_while(char::is_whitespace);

            if self.cursor.peek() == Some('/') && self.cursor.peek_nth(1) == Some('/') {
                self.cursor.consume_while(|c| c != '\n');
            } else {
                break;
            }
        }

        let start = self.cursor.offset();
        let kind = self.next_token_kind()?;
        let end = self.cursor.offset();

        let span = Span::new(
            u32::try_from(start).expect("source was over 4 GiB"),
            u32::try_from(end).expect("source was over 4 GiB"),
        );

        // identifiers could be keywords, so if it is one, we use a different token kind
        let kind = if kind == TokenKind::Identifier {
            KeywordKind::from_string(span.slice(self.source)).map_or(kind, TokenKind::Keyword)
        } else {
            kind
        };

        Some(Token::new(kind, span))
    }

    /// Return the token kind at the lexer's current position, advancing its cursor.
    fn next_token_kind(&mut self) -> Option<TokenKind> {
        let kind = match self.cursor.consume()? {
            '{' => TokenKind::OpenBrace,
            '}' => TokenKind::CloseBrace,
            '(' => TokenKind::OpenParen,
            ')' => TokenKind::CloseParen,
            ':' => TokenKind::Colon,
            ';' => TokenKind::Semicolon,
            ',' => TokenKind::Comma,
            '+' => TokenKind::Plus,
            '*' => TokenKind::Asterisk,

            '!' => {
                if self.cursor.consume_if(|it| it == '=').is_some() {
                    TokenKind::NotEquals
                } else {
                    TokenKind::ExclamationMark
                }
            }

            '=' => {
                if self.cursor.consume_if(|it| it == '=').is_some() {
                    TokenKind::DoubleEquals
                } else {
                    TokenKind::Equals
                }
            }

            '>' => {
                if self.cursor.consume_if(|it| it == '=').is_some() {
                    TokenKind::GreaterThanEqualTo
                } else {
                    TokenKind::GreaterThan
                }
            }

            '<' => {
                if self.cursor.consume_if(|it| it == '=').is_some() {
                    TokenKind::LessThanEqualTo
                } else {
                    TokenKind::LessThan
                }
            }

            '-' => {
                if self.cursor.consume_if(|it| it == '>').is_some() {
                    TokenKind::Arrow
                } else {
                    TokenKind::Hyphen
                }
            }

            '/' => TokenKind::Slash,

            '.' => TokenKind::Period,

            '"' => {
                self.consume_string_contents();

                // the span of a string includes both of its quotes, so the closing one must be consumed too.
                if self.cursor.consume_if(|it| it == '"').is_some() {
                    TokenKind::String
                } else {
                    TokenKind::UnterminatedString
                }
            }

            char if Self::is_identifier_start(char) => {
                self.cursor.consume_while(Self::is_identifier);
                TokenKind::Identifier
            }

            char if char.is_numeric() => {
                self.cursor.consume_while(char::is_numeric);

                let float = self.cursor.consume_if(|it| it == '.').is_some();
                if float {
                    self.cursor.consume_while(char::is_numeric);
                }

                TokenKind::Number
            }

            _ => TokenKind::Unknown,
        };

        Some(kind)
    }

    /// Advance the cursor to the closing quote of a string, or to wherever the string was cut off if it is missing one.
    fn consume_string_contents(&mut self) {
        loop {
            self.cursor.consume_while(|it| !matches!(it, '"' | '\\' | '\n'));

            if self.cursor.consume_if(|it| it == '\\').is_none() {
                break;
            }

            // an escaped character can't end the string, the parser will check whether the escape is valid. strings
            // can't span multiple lines though, so an escaped newline is still treated as the end of the line.
            self.cursor.consume_if(|it| it != '\n');
        }
    }

    /// Return whether a character is valid as the start of an identifier.
    fn is_identifier_start(character: char) -> bool {
        character.is_alphabetic() || character == '_'
    }

    /// Return whether a character is valid as part of an identifier (not the start)
    fn is_identifier(character: char) -> bool {
        character.is_alphanumeric() || character == '_'
    }
}

/// Parse tokens from the provided string literal.
pub fn tokenize(string: &str) -> impl Iterator<Item = Token> + '_ {
    let mut lexer = Lexer::new(string);
    std::iter::from_fn(move || lexer.next_token())
}
