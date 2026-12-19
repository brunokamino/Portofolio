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
    let mut tokens = Vec::new();
    let mut levels = vec![0usize];
    for (li, line) in source.lines().enumerate() {
        let line_num = li + 1;
        let chars: Vec<char> = line.chars().collect();
        let len = chars.len();
        let mut i = 0;
        while i < len && chars[i] == ' ' {
            i += 1;
        }
        let make = |column| Span {
            line: line_num,
            column,
        };
        if i == len || chars[i] == '#' {
            continue;
        }
        if chars[i] == '\t' {
            return Err(Diagnostic::new(
                make(i + 1),
                "tabs are not supported; use spaces",
            ));
        }
        let level = *levels.last().unwrap();
        if i > level {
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
        while i < len {
            let start = i;
            let span = make(start + 1);
            let ch = chars[i];
            i += 1;
            let kind = match ch {
                ' ' => continue,
                '#' => break,
                '\t' => return Err(Diagnostic::new(span, "tabs are not supported")),
                '0'..='9' => {
                    while i < len && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                    let is_float = i + 1 < len && chars[i] == '.' && chars[i + 1].is_ascii_digit();
                    if is_float {
                        i += 1;
                        while i < len && chars[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                    let text: String = chars[start..i].iter().collect();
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
                    while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                        i += 1;
                    }
                    let text: String = chars[start..i].iter().collect();
                    match text.as_str() {
                        "True" => Kind::True,
                        "False" => Kind::False,
                        "None" => Kind::None,
                        "try" => Kind::Try,
                        "except" => Kind::Except,
                        "raise" => Kind::Raise,
                        "if" => Kind::If,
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
                        _ => Kind::Name(text),
                    }
                }
                '\'' | '"' => {
                    let mut value = String::new();
                    let mut closed = false;
                    while i < len {
                        let c = chars[i];
                        i += 1;
                        if c == ch {
                            closed = true;
                            break;
                        }
                        if c == '\\' {
                            if i == len {
                                break;
                            }
                            let escaped = chars[i];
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
                        && chars[start - 1] == 'f'
                        && matches!(tokens.last().map(|t|&t.kind),Some(Kind::Name(prefix)) if prefix=="f")
                    {
                        tokens.pop();
                        Kind::FString(value)
                    } else {
                        Kind::Str(value)
                    }
                }
                '@' => Kind::At,
                '+' if chars.get(i) == Some(&'=') => {
                    i += 1;
                    Kind::PlusEq
                }
                '-' if chars.get(i) == Some(&'=') => {
                    i += 1;
                    Kind::MinusEq
                }
                '*' if chars.get(i) == Some(&'=') => {
                    i += 1;
                    Kind::StarEq
                }
                '-' if chars.get(i) == Some(&'>') => {
                    i += 1;
                    Kind::Arrow
                }
                '+' => Kind::Plus,
                '-' => Kind::Minus,
                '*' => Kind::Star,
                '%' => Kind::Percent,
                '(' => Kind::LParen,
                ')' => Kind::RParen,
                ',' => Kind::Comma,
                ':' => Kind::Colon,
                '.' => Kind::Dot,
                '[' => Kind::LBracket,
                ']' => Kind::RBracket,
                '{' => Kind::LBrace,
                '}' => Kind::RBrace,
                '/' if chars.get(i) == Some(&'/') => {
                    i += 1;
                    Kind::FloorDiv
                }
                '/' => Kind::Slash,
                '=' if chars.get(i) == Some(&'=') => {
                    i += 1;
                    Kind::EqEq
                }
                '=' => Kind::Equal,
                '!' if chars.get(i) == Some(&'=') => {
                    i += 1;
                    Kind::Ne
                }
                '<' if chars.get(i) == Some(&'=') => {
                    i += 1;
                    Kind::Le
                }
                '<' => Kind::Lt,
                '>' if chars.get(i) == Some(&'=') => {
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
            tokens.push(Token { kind, span });
        }
        tokens.push(Token {
            kind: Kind::Newline,
            span: make(len + 1),
        });
    }
    let end = Span {
        line: source.lines().count() + 1,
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
    Ok(tokens)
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
