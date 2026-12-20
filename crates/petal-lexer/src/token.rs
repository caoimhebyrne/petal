use std::fmt::Display;

use petal_core::Span;

/// A token parsed from source code.
///
/// Tokens do not contain any data for literals (i.e. strings, numbers). The caller is expected to extract them (and
/// parse them) from the source string using [`Self::span`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    /// The kind of token that this is.
    pub kind: TokenKind,

    /// The span within the source code that this token was parsed at.
    pub span: Span,
}

impl Token {
    /// Create a new [`Token`] from a [`TokenKind`] and [`Span`].
    pub const fn new(kind: TokenKind, span: Span) -> Self {
        Self { kind, span }
    }
}

/// The different kinds of [`Token`]s that can be parsed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Identifier,
    Keyword(KeywordKind),
    Number,

    /// A string literal, the token's span includes the surrounding quotes.
    String,

    /// A string literal which is missing its closing quote.
    UnterminatedString,

    OpenBrace,
    CloseBrace,
    OpenParen,
    CloseParen,
    Colon,
    Semicolon,
    Comma,
    Hyphen,
    Slash,
    Plus,
    Asterisk,
    ExclamationMark,
    Equals,
    GreaterThan,
    LessThan,
    Period,

    DoubleEquals,
    NotEquals,
    GreaterThanEqualTo,
    LessThanEqualTo,
    Arrow,

    Unknown,
}

impl Display for TokenKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TokenKind::Identifier => write!(f, "identifier"),
            TokenKind::Keyword(keyword) => write!(f, "keyword `{keyword}`"),
            TokenKind::Number => write!(f, "number"),
            TokenKind::String => write!(f, "string"),
            TokenKind::UnterminatedString => write!(f, "unterminated string"),

            TokenKind::OpenBrace => write!(f, "`{{`"),
            TokenKind::CloseBrace => write!(f, "`}}`"),
            TokenKind::OpenParen => write!(f, "`(`"),
            TokenKind::CloseParen => write!(f, "`)`"),
            TokenKind::Colon => write!(f, "`:`"),
            TokenKind::Semicolon => write!(f, "`;`"),
            TokenKind::Comma => write!(f, "`,`"),
            TokenKind::Hyphen => write!(f, "`-`"),
            TokenKind::Slash => write!(f, "`/`"),
            TokenKind::Plus => write!(f, "`+`"),
            TokenKind::Asterisk => write!(f, "`*`"),
            TokenKind::ExclamationMark => write!(f, "!"),
            TokenKind::Equals => write!(f, "`=`"),
            TokenKind::GreaterThan => write!(f, "`>`"),
            TokenKind::LessThan => write!(f, "`<`"),
            TokenKind::Period => write!(f, "."),

            TokenKind::Arrow => write!(f, "`->`"),
            TokenKind::DoubleEquals => write!(f, "`==`"),
            TokenKind::NotEquals => write!(f, "`!=`"),
            TokenKind::GreaterThanEqualTo => write!(f, ">="),
            TokenKind::LessThanEqualTo => write!(f, "<="),

            TokenKind::Unknown => write!(f, "unknown token"),
        }
    }
}

impl Display for KeywordKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            KeywordKind::Func => write!(f, "func"),
            KeywordKind::Return => write!(f, "return"),
            KeywordKind::True => write!(f, "true"),
            KeywordKind::False => write!(f, "false"),
            KeywordKind::If => write!(f, "if"),
            KeywordKind::Else => write!(f, "else"),
            KeywordKind::While => write!(f, "while"),
            KeywordKind::Type => write!(f, "type"),
            KeywordKind::Struct => write!(f, "struct"),
            KeywordKind::Extern => write!(f, "extern"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeywordKind {
    Func,
    Return,
    True,
    False,
    If,
    Else,
    While,
    Type,
    Struct,
    Extern,
}

impl KeywordKind {
    pub fn from_string(string: &str) -> Option<KeywordKind> {
        Some(match string {
            "func" => KeywordKind::Func,
            "return" => KeywordKind::Return,
            "true" => KeywordKind::True,
            "false" => KeywordKind::False,
            "if" => KeywordKind::If,
            "else" => KeywordKind::Else,
            "while" => KeywordKind::While,
            "type" => KeywordKind::Type,
            "struct" => KeywordKind::Struct,
            "extern" => KeywordKind::Extern,
            _ => return None,
        })
    }
}
