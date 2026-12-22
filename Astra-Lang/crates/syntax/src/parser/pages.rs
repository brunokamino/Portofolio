use super::{Diagnostic, Kind, Parser, Stmt, Token};
use crate::lexer;

#[derive(Default, Debug)]
pub struct PageStats {
    pub pages: usize,
    pub peak_tokens: usize,
    pub peak_statements: usize,
}

// Own the top-level nodes in a contiguous arena. A visitor may borrow a
// page only for this call. Dropping nested boxes precedes slot reuse.
#[derive(Default)]
struct StatementArena(Vec<Stmt>);

pub fn visit_pages(
    source: &str,
    mut visit: impl FnMut(&[Stmt]) -> Result<(), Diagnostic>,
) -> Result<PageStats, Diagnostic> {
    let mut stats = PageStats::default();
    let mut arena = StatementArena::default();
    lexer::scan_pages(source, |tokens: &mut Vec<Token>| {
        stats.peak_tokens = stats.peak_tokens.max(tokens.len());
        let mut parser = Parser::new(std::mem::take(tokens));
        while !parser.at(&Kind::Eof) {
            parser.append_statement(&mut arena.0)?;
        }
        if !arena.0.is_empty() {
            stats.pages += 1;
            stats.peak_statements = stats.peak_statements.max(arena.0.len());
            visit(&arena.0)?;
            arena.0.clear();
        }
        *tokens = parser.tokens;
        tokens.clear();
        Ok(())
    })?;
    Ok(stats)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_preserve_suites_unicode_and_continuations() {
        for n in [255, 256, 257, 4097] {
            let mut src = "x = 1\n".repeat(n);
            src.push_str("if x:\n    print('ação')\nelse:\n    pass\ny = (1 +\n    2)\n");
            src.push_str("try:\n    pass\nexcept ValueError:\n    pass\nfinally:\n    pass\n");
            let mut actual = Vec::new();
            let stats = visit_pages(&src, |page| {
                actual.extend_from_slice(page);
                Ok(())
            })
            .unwrap();
            assert_eq!(actual, crate::parse(&src).unwrap());
            assert!(stats.peak_tokens < 2048);
            assert!(stats.pages >= 2);
        }
    }
}
