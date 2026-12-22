mod packed;
use crate::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Int(i64),
    IntBoundary,
    Float(f64),
    Str(String),
    Name(String),
    True,
    False,
    None,
    If,
    Elif,
    Finally,
    Power,
    Else,
    While,
    Print,
    Pass,
    And,
    Or,
    Not,
    Def,
    Return,
    For,
    In,
    Break,
    Continue,
    Class,
    Import,
    Lambda,
    Yield,
    At,
    Arrow,
    Pipe,
    Coalesce,
    VectorAdd,
    VectorSub,
    VectorMul,
    VectorDiv,
    PlusEq,
    MinusEq,
    StarEq,
    FString(String),
    From,
    With,
    As,
    Try,
    Except,
    Raise,
    Plus,
    Minus,
    Star,
    Slash,
    FloorDiv,
    Percent,
    Equal,
    EqEq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Dot,
    Newline,
    Indent,
    Dedent,
    Eof,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub kind: Kind,
    pub span: Span,
}

pub fn lex(source: &str) -> Result<Vec<Token>, Diagnostic> {
    let (tokens, incomplete) = scan(source)?;
    if let Some(e) = incomplete {
        return Err(e);
    }
    Ok(tokens)
}

// A blank line submits a suite, but never an open expression.
pub fn needs_more_input(source: &str, blank: bool) -> bool {
    let Ok((tokens, incomplete)) = scan(source) else {
        return false;
    };
    incomplete.is_some()
        || (!blank
            && tokens
                .windows(2)
                .any(|pair| pair[0].kind == Kind::Colon && pair[1].kind == Kind::Newline))
}
fn scan(source: &str) -> Result<(Vec<Token>, Option<Diagnostic>), Diagnostic> {
    scan_inner(source, false, |_| Ok(()))
}

pub(super) fn scan_pages(
    source: &str,
    mut emit: impl FnMut(&mut Vec<Token>) -> Result<(), Diagnostic>,
) -> Result<(), Diagnostic> {
    let (mut tail, incomplete) = scan_inner(source, true, &mut emit)?;
    if let Some(error) = incomplete {
        return Err(error);
    }
    emit(&mut tail)
}

fn scan_inner(
    source: &str,
    streaming: bool,
    mut emit: impl FnMut(&mut Vec<Token>) -> Result<(), Diagnostic>,
) -> Result<(Vec<Token>, Option<Diagnostic>), Diagnostic> {
    let mut packed = packed::Packed::default();
    let mut top = 0;
    let mut decorator = false;
    let mut delimiters: Vec<(char, Span)> = Vec::new();
    let mut continuation = None;
    let mut query = false;
    let mut projection = false;
    let mut tokens = Vec::with_capacity((source.len() / 4).min(4096));
    let mut unicode = Vec::new();
    let mut end_line = 1;
    let mut levels = vec![0usize];
    for (li, line) in source.lines().enumerate() {
        let line_num = li + 1;
        end_line = line_num + 1;
        let ascii = line.is_ascii();
        if !ascii {
            unicode.clear();
            unicode.extend(line.chars());
        }
        let at = |i: usize| {
            if ascii {
                line.as_bytes()[i] as char
            } else {
                unicode[i]
            }
        };
        let get = |i: usize| {
            if ascii {
                line.as_bytes().get(i).copied().map(char::from)
            } else {
                unicode.get(i).copied()
            }
        };
        // Token positions count Unicode scalar values, not UTF-8 bytes.
        let word = |start: usize, end: usize| -> std::borrow::Cow<'_, str> {
            if ascii {
                line[start..end].into()
            } else {
                std::borrow::Cow::Owned(unicode[start..end].iter().collect())
            }
        };
        let len = if ascii { line.len() } else { unicode.len() };
        let mut i = 0;
        while i < len && at(i) == ' ' {
            i += 1;
        }
        let make = |column| Span {
            line: line_num,
            column,
        };
        if i == len || at(i) == '#' {
            continue;
        }
        if at(i) == '\t' {
            return Err(Diagnostic::new(
                make(i + 1),
                "tabs are not supported; use spaces",
            ));
        }
        let level = *levels.last().unwrap();
        // A fallback clause can start its own indented line after an attempt.
        if delimiters.is_empty()
            && i > level
            && line.trim_start().starts_with("fallback ")
            && tokens
                .last()
                .is_some_and(|t: &Token| t.kind == Kind::Newline)
            && tokens
                .iter()
                .rev()
                .skip(1)
                .take_while(|t| t.kind != Kind::Newline)
                .any(|t| matches!(&t.kind,Kind::Name(n) if n=="attempt"))
        {
            continuation = tokens.pop().map(|t| t.span);
        }
        let boundary = streaming && delimiters.is_empty() && continuation.is_none();
        if !delimiters.is_empty() {
            // A physical line inside delimiters never changes the enclosing suite.
        } else if continuation.take().is_some() {
            if i <= level {
                return Err(Diagnostic::new(
                    make(i + 1),
                    "indent the continuation after an operator",
                ));
            }
        } else if i > level {
            if levels.len() > super::parser::MAX_BLOCK_DEPTH {
                return Err(Diagnostic::new(make(1), "block nesting limit exceeded"));
            }
            levels.push(i);
            tokens.push(Token {
                kind: Kind::Indent,
                span: make(1),
            });
        } else if i < level {
            while i < *levels.last().unwrap() {
                levels.pop();
                tokens.push(Token {
                    kind: Kind::Dedent,
                    span: make(i + 1),
                });
            }
            if i != *levels.last().unwrap() {
                return Err(Diagnostic::new(make(i + 1), "inconsistent indentation"));
            }
        }
        if boundary {
            packed.append(&mut tokens)?;
            if i == 0 {
                let word = line
                    .split(|c: char| !c.is_alphanumeric() && c != '_')
                    .next();
                let attached = matches!(word, Some("elif" | "else" | "except" | "finally"));
                if !attached && !decorator && (top >= 256 || packed.len() >= 4096) {
                    packed.expand(&mut tokens);
                    tokens.push(Token {
                        kind: Kind::Eof,
                        span: make(1),
                    });
                    emit(&mut tokens)?;
                    top = 0;
                }
                decorator = line.starts_with('@');
                top += 1;
            }
        }
        while i < len {
            let start = i;
            let span = make(start + 1);
            let ch = at(i);
            i += 1;
            let kind = match ch {
                ' ' => continue,
                '#' => break,
                '\t' => return Err(Diagnostic::new(span, "tabs are not supported")),
                '0'..='9' => {
                    while i < len && at(i).is_ascii_digit() {
                        i += 1;
                    }
                    let mut is_float = i + 1 < len && at(i) == '.' && at(i + 1).is_ascii_digit();
                    if is_float {
                        i += 1;
                        while i < len && at(i).is_ascii_digit() {
                            i += 1;
                        }
                    }
                    if matches!(get(i), Some('e' | 'E')) {
                        is_float = true;
                        i += 1;
                        if matches!(get(i), Some('+' | '-')) {
                            i += 1;
                        }
                        if !get(i).is_some_and(|c| c.is_ascii_digit()) {
                            return Err(Diagnostic::new(span, "missing exponent digits"));
                        }
                        while i < len && at(i).is_ascii_digit() {
                            i += 1;
                        }
                    }
                    let text = word(start, i);
                    if is_float {
                        let number: f64 = text
                            .parse()
                            .map_err(|_| Diagnostic::new(span, "invalid float"))?;
                        if !number.is_finite() {
                            return Err(Diagnostic::new(span, "float out of range"));
                        }
                        Kind::Float(number)
                    } else {
                        match text.parse::<u64>() {
                            Ok(n) if n <= i64::MAX as u64 => Kind::Int(n as i64),
                            Ok(n) if n == (i64::MAX as u64) + 1 => Kind::IntBoundary,
                            _ => return Err(Diagnostic::new(span, "integer out of range (i64)")),
                        }
                    }
                }
                'a'..='z' | 'A'..='Z' | '_' => {
                    while i < len && (at(i).is_ascii_alphanumeric() || at(i) == '_') {
                        i += 1;
                    }
                    let text = word(start, i);
                    match text.as_ref() {
                        "True" => Kind::True,
                        "False" => Kind::False,
                        "None" => Kind::None,
                        "try" => Kind::Try,
                        "except" => Kind::Except,
                        "raise" => Kind::Raise,
                        "if" => Kind::If,
                        "elif" => Kind::Elif,
                        "finally" => Kind::Finally,
                        "else" => Kind::Else,
                        "while" => Kind::While,
                        "print" => Kind::Print,
                        "pass" => Kind::Pass,
                        "and" => Kind::And,
                        "or" => Kind::Or,
                        "not" => Kind::Not,
                        "yield" => Kind::Yield,
                        "lambda" => Kind::Lambda,
                        "def" => Kind::Def,
                        "return" => Kind::Return,
                        "class" => Kind::Class,
                        "from" => Kind::From,
                        "with" => Kind::With,
                        "import" => Kind::Import,
                        "as" => Kind::As,
                        "for" => Kind::For,
                        "in" => Kind::In,
                        "break" => Kind::Break,
                        "continue" => Kind::Continue,
                        _ => Kind::Name(text.into_owned()),
                    }
                }
                '\'' | '"' => {
                    let mut value = String::new();
                    let mut closed = false;
                    while i < len {
                        let c = at(i);
                        i += 1;
                        if c == ch {
                            closed = true;
                            break;
                        }
                        if c == '\\' {
                            if i == len {
                                break;
                            }
                            let escaped = at(i);
                            i += 1;
                            value.push(match escaped {
                                'n' => '\n',
                                't' => '\t',
                                'r' => '\r',
                                '\\' => '\\',
                                '\'' => '\'',
                                '"' => '"',
                                _ => {
                                    return Err(Diagnostic::new(span, "unsupported string escape"))
                                }
                            });
                        } else {
                            value.push(c);
                        }
                    }
                    if !closed {
                        return Err(Diagnostic::new(span, "unterminated string"));
                    }
                    if start > 0
                        && at(start - 1) == 'f'
                        && matches!(tokens.last().map(|t|&t.kind),Some(Kind::Name(prefix)) if prefix=="f")
                    {
                        tokens.pop();
                        Kind::FString(value)
                    } else {
                        Kind::Str(value)
                    }
                }
                '|' if get(i) == Some('>') => {
                    i += 1;
                    Kind::Pipe
                }
                '?' if get(i) == Some('?') => {
                    i += 1;
                    Kind::Coalesce
                }
                '@' => Kind::At,
                '+' if get(i) == Some('=') => {
                    i += 1;
                    Kind::PlusEq
                }
                '-' if get(i) == Some('=') => {
                    i += 1;
                    Kind::MinusEq
                }
                '*' if get(i) == Some('=') => {
                    i += 1;
                    Kind::StarEq
                }
                '-' if get(i) == Some('>') => {
                    i += 1;
                    Kind::Arrow
                }
                '+' => Kind::Plus,
                '-' => Kind::Minus,
                '*' if get(i) == Some('*') => {
                    i += 1;
                    Kind::Power
                }
                '*' => Kind::Star,
                '%' => Kind::Percent,
                '(' => Kind::LParen,
                ')' => Kind::RParen,
                ',' => Kind::Comma,
                ':' => Kind::Colon,
                '.' if matches!(get(i), Some('+' | '-' | '*' | '/')) => {
                    i += 1;
                    match at(i - 1) {
                        '+' => Kind::VectorAdd,
                        '-' => Kind::VectorSub,
                        '*' => Kind::VectorMul,
                        _ => Kind::VectorDiv,
                    }
                }
                '.' => Kind::Dot,
                '[' => Kind::LBracket,
                ']' => Kind::RBracket,
                '{' => Kind::LBrace,
                '}' => Kind::RBrace,
                '/' if get(i) == Some('/') => {
                    i += 1;
                    Kind::FloorDiv
                }
                '/' => Kind::Slash,
                '=' if get(i) == Some('=') => {
                    i += 1;
                    Kind::EqEq
                }
                '=' => Kind::Equal,
                '!' if get(i) == Some('=') => {
                    i += 1;
                    Kind::Ne
                }
                '<' if get(i) == Some('=') => {
                    i += 1;
                    Kind::Le
                }
                '<' => Kind::Lt,
                '>' if get(i) == Some('=') => {
                    i += 1;
                    Kind::Ge
                }
                '>' => Kind::Gt,
                _ => {
                    return Err(Diagnostic::new(
                        span,
                        format!("unexpected character {ch:?}"),
                    ))
                }
            };
            match kind {
                Kind::LParen => delimiters.push((')', span)),
                Kind::LBracket => delimiters.push((']', span)),
                Kind::LBrace => delimiters.push(('}', span)),
                Kind::RParen | Kind::RBracket | Kind::RBrace => match delimiters.pop() {
                    Some((expected, _)) if expected == ch => {}
                    Some((expected, open)) => {
                        return Err(Diagnostic::new(
                            span,
                            format!(
                                "expected '{expected}' for delimiter at {}:{}, found '{ch}'",
                                open.line, open.column
                            ),
                        ))
                    }
                    None => {
                        return Err(Diagnostic::new(
                            span,
                            format!("unexpected closing delimiter '{ch}'"),
                        ))
                    }
                },
                _ => {}
            }
            // Reject pathological nesting before calling the recursive Pratt parser.
            if delimiters.len() > super::parser::MAX_EXPRESSION_DEPTH {
                return Err(Diagnostic::new(span, "expression nesting limit exceeded"));
            }
            if kind == Kind::From
                && matches!(
                    tokens.last().map(|t| &t.kind),
                    Some(Kind::Equal | Kind::Return)
                )
            {
                query = true;
            }
            if query && matches!(&kind,Kind::Name(n) if n=="select") {
                query = false;
                projection = true;
            }
            tokens.push(Token { kind, span });
        }
        if !delimiters.is_empty() {
            continue;
        }
        if let Some(t) = tokens.last() {
            if query
                || (projection
                    && (t.kind == Kind::Comma || matches!(&t.kind,Kind::Name(n) if n=="select")))
                || matches!(
                    t.kind,
                    Kind::Equal
                        | Kind::VectorAdd
                        | Kind::VectorSub
                        | Kind::VectorMul
                        | Kind::VectorDiv
                        | Kind::PlusEq
                        | Kind::MinusEq
                        | Kind::StarEq
                        | Kind::Pipe
                        | Kind::Coalesce
                        | Kind::Plus
                        | Kind::Minus
                        | Kind::Star
                        | Kind::Power
                        | Kind::Slash
                        | Kind::FloorDiv
                        | Kind::Percent
                        | Kind::And
                        | Kind::Or
                        | Kind::EqEq
                        | Kind::Ne
                        | Kind::Lt
                        | Kind::Le
                        | Kind::Gt
                        | Kind::Ge
                )
            {
                continuation = Some(t.span);
                continue;
            }
        }
        projection = false;
        tokens.push(Token {
            kind: Kind::Newline,
            span: make(len + 1),
        });
    }
    let end = Span {
        line: end_line,
        column: 1,
    };
    while levels.len() > 1 {
        levels.pop();
        tokens.push(Token {
            kind: Kind::Dedent,
            span: end,
        });
    }
    tokens.push(Token {
        kind: Kind::Eof,
        span: end,
    });
    if streaming {
        packed.append(&mut tokens)?;
        packed.expand(&mut tokens);
    }
    let incomplete = if let Some((expected, open)) = delimiters.pop() {
        Some(Diagnostic::new(
            open,
            format!("unclosed delimiter, expected '{expected}'"),
        ))
    } else {
        continuation.map(|s| Diagnostic::new(s, "expected continuation after operator"))
    };
    Ok((tokens, incomplete))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn indentation_and_comments() {
        let tokens = lex("if True:\n    # comment\n    print(1)\nprint(2)").unwrap();
        assert_eq!(tokens.iter().filter(|t| t.kind == Kind::Indent).count(), 1);
        assert_eq!(tokens.iter().filter(|t| t.kind == Kind::Dedent).count(), 1);
        assert!(lex("if True:\n    pass\n  pass").is_err());
        assert!(lex("if True:\n\tpass").is_err());
    }
}
