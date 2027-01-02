use std::fmt;

/// A `pat(...)` operand, matched like PHP's `fnmatch($pattern, $value, FNM_CASEFOLD)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternValue {
    pub pattern: String,
}

impl PatternValue {
    pub fn new(pattern: impl Into<String>) -> Self {
        Self {
            pattern: pattern.into(),
        }
    }

    pub fn matches(&self, value: &str) -> bool {
        let tokens = tokenize(&self.pattern);
        let text: Vec<char> = value.chars().collect();

        glob(&tokens, &text)
    }
}

impl fmt::Display for PatternValue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "pat({})", self.pattern)
    }
}

#[derive(Debug, PartialEq)]
enum Token {
    Literal(char),
    AnyChar,
    Star,
    Class { negated: bool, items: Vec<ClassItem> },
}

#[derive(Debug, PartialEq)]
enum ClassItem {
    Char(char),
    Range(char, char),
    Named(String),
}

impl Token {
    fn matches(&self, character: char) -> bool {
        match self {
            Self::Literal(literal) => fold_eq(*literal, character),
            Self::AnyChar => true,
            Self::Star => false,
            Self::Class { negated, items } => items.iter().any(|item| item.matches(character)) != *negated,
        }
    }
}

impl ClassItem {
    fn matches(&self, character: char) -> bool {
        match self {
            Self::Char(literal) => fold_eq(*literal, character),
            Self::Range(start, end) => folds(character).any(|c| (*start..=*end).contains(&c)),
            Self::Named(name) => folds(character).any(|c| named_class(name, c)),
        }
    }
}

fn folds(character: char) -> impl Iterator<Item = char> {
    [character]
        .into_iter()
        .chain(character.to_lowercase())
        .chain(character.to_uppercase())
}

fn fold_eq(a: char, b: char) -> bool {
    a == b || a.to_lowercase().eq(b.to_lowercase())
}

fn named_class(name: &str, c: char) -> bool {
    match name {
        "alpha" => c.is_alphabetic(),
        "digit" => c.is_ascii_digit(),
        "alnum" => c.is_alphanumeric(),
        "upper" => c.is_uppercase(),
        "lower" => c.is_lowercase(),
        "space" => c.is_whitespace(),
        "blank" => c == ' ' || c == '\t',
        "punct" => c.is_ascii_punctuation(),
        "xdigit" => c.is_ascii_hexdigit(),
        "cntrl" => c.is_control(),
        "print" => !c.is_control(),
        "graph" => !c.is_control() && !c.is_whitespace(),
        _ => false,
    }
}

fn tokenize(pattern: &str) -> Vec<Token> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < chars.len() {
        match chars[i] {
            '*' => {
                if tokens.last() != Some(&Token::Star) {
                    tokens.push(Token::Star);
                }
                i += 1;
            }
            '?' => {
                tokens.push(Token::AnyChar);
                i += 1;
            }
            '\\' if i + 1 < chars.len() => {
                tokens.push(Token::Literal(chars[i + 1]));
                i += 2;
            }
            '[' => match bracket(&chars, i + 1) {
                Some((token, next)) => {
                    tokens.push(token);
                    i = next;
                }
                None => {
                    tokens.push(Token::Literal('['));
                    i += 1;
                }
            },
            literal => {
                tokens.push(Token::Literal(literal));
                i += 1;
            }
        }
    }

    tokens
}

/// Parse a bracket expression starting just after `[`, returning the token and the index after `]`.
fn bracket(chars: &[char], start: usize) -> Option<(Token, usize)> {
    let mut i = start;
    let negated = matches!(chars.get(i), Some('!' | '^'));

    if negated {
        i += 1;
    }

    let mut items = Vec::new();
    let mut first = true;

    loop {
        let c = *chars.get(i)?;

        if c == ']' && !first {
            return Some((Token::Class { negated, items }, i + 1));
        }

        first = false;

        if c == '[' && chars.get(i + 1) == Some(&':') {
            let rest: String = chars[i + 2..].iter().collect();

            if let Some(end) = rest.find(":]") {
                let name = rest[..end].to_string();
                i += 2 + name.chars().count() + 2;
                items.push(ClassItem::Named(name));
                continue;
            }
        }

        let (low, after) = if c == '\\' && i + 1 < chars.len() {
            (chars[i + 1], i + 2)
        } else {
            (c, i + 1)
        };

        if chars.get(after) == Some(&'-') && chars.get(after + 1).is_some_and(|next| *next != ']') {
            let (high, next) = match chars[after + 1] {
                '\\' if after + 2 < chars.len() => (chars[after + 2], after + 3),
                high => (high, after + 2),
            };
            items.push(ClassItem::Range(low, high));
            i = next;
        } else {
            items.push(ClassItem::Char(low));
            i = after;
        }
    }
}

fn glob(tokens: &[Token], text: &[char]) -> bool {
    let (mut t, mut s) = (0, 0);
    let mut backtrack: Option<(usize, usize)> = None;

    while s < text.len() {
        match tokens.get(t) {
            Some(Token::Star) => {
                backtrack = Some((t, s));
                t += 1;
                continue;
            }
            Some(token) if token.matches(text[s]) => {
                t += 1;
                s += 1;
                continue;
            }
            _ => {}
        }

        match backtrack {
            Some((star, from)) => {
                t = star + 1;
                s = from + 1;
                backtrack = Some((star, from + 1));
            }
            None => return false,
        }
    }

    tokens[t..].iter().all(|token| *token == Token::Star)
}
