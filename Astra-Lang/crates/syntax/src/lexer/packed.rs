//! Compact logical lines until a complete top-level page can be parsed.
use super::{Diagnostic, Kind, Span, Token};
use std::collections::HashMap;
use std::mem::{discriminant, Discriminant};

#[derive(Default)]
pub(super) struct Packed {
    entries: Vec<[u32; 3]>,
    kinds: Vec<Kind>,
    names: HashMap<String, u32>,
    symbols: HashMap<Discriminant<Kind>, u32>,
}

impl Packed {
    pub(super) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(super) fn append(&mut self, tokens: &mut Vec<Token>) -> Result<(), Diagnostic> {
        for Token { kind, span } in tokens.drain(..) {
            let narrow = |n| u32::try_from(n).map_err(|_| Diagnostic::new(span, "page too large"));
            let next = narrow(self.kinds.len())?;
            let id = match &kind {
                Kind::Name(name) => match self.names.get(name) {
                    Some(&id) => id,
                    None => {
                        self.names.insert(name.clone(), next);
                        next
                    }
                },
                Kind::Int(_) | Kind::Float(_) | Kind::Str(_) | Kind::FString(_) => next,
                _ => *self.symbols.entry(discriminant(&kind)).or_insert(next),
            };
            if id == next {
                self.kinds.push(kind);
            }
            self.entries
                .push([id, narrow(span.line)?, narrow(span.column)?]);
        }
        Ok(())
    }

    pub(super) fn expand(&mut self, out: &mut Vec<Token>) {
        out.extend(self.entries.drain(..).map(|[id, line, column]| Token {
            kind: match &mut self.kinds[id as usize] {
                Kind::Str(s) => Kind::Str(std::mem::take(s)),
                Kind::FString(s) => Kind::FString(std::mem::take(s)),
                other => other.clone(),
            },
            span: Span {
                line: line as usize,
                column: column as usize,
            },
        }));
        self.kinds.clear();
        self.names.clear();
        self.symbols.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_symbols_round_trip() {
        let mut tokens = super::super::lex("price = price + price\n").unwrap();
        let expected = tokens.clone();
        let mut page = Packed::default();
        page.append(&mut tokens).unwrap();
        assert_eq!(page.names.len(), 1);
        assert_eq!(page.len(), expected.len());
        page.expand(&mut tokens);
        assert_eq!(tokens, expected);
    }
}
