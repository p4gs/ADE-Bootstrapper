//! A small Rust lexer and token-tree builder.
//!
//! It knows just enough Rust to find items, attributes and macro calls:
//! comments, all string and char literal forms, lifetimes, raw identifiers,
//! numbers and punctuation. Anything it cannot close (a string, a block
//! comment, a bracket) is an error, so a file it cannot read is never
//! mistaken for a file with no tests.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Ident,
    Lifetime,
    Literal,
    Punct,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LexError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for LexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// A token, or a delimited group of token trees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Tree {
    Leaf(Token),
    Group {
        delim: char,
        line: usize,
        trees: Vec<Tree>,
    },
}

impl Tree {
    pub fn leaf_text(&self) -> Option<&str> {
        match self {
            Tree::Leaf(t) => Some(&t.text),
            Tree::Group { .. } => None,
        }
    }

    pub fn is_punct(&self, p: &str) -> bool {
        matches!(self, Tree::Leaf(t) if t.kind == Kind::Punct && t.text == p)
    }

    pub fn ident(&self) -> Option<&str> {
        match self {
            Tree::Leaf(t) if t.kind == Kind::Ident => Some(&t.text),
            _ => None,
        }
    }

    pub fn group(&self, want: char) -> Option<&[Tree]> {
        match self {
            Tree::Group { delim, trees, .. } if *delim == want => Some(trees),
            _ => None,
        }
    }

    pub fn line(&self) -> usize {
        match self {
            Tree::Leaf(t) => t.line,
            Tree::Group { line, .. } => *line,
        }
    }
}

const MULTI_PUNCT: [&str; 25] = [
    "..=", "...", "<<=", ">>=", "::", "->", "=>", "==", "!=", "<=", ">=", "&&", "||", "+=", "-=",
    "*=", "/=", "%=", "^=", "&=", "|=", "<<", ">>", "..", "#!",
];

struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    out: Vec<Token>,
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_continue(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

impl Lexer {
    fn peek(&self, off: usize) -> Option<char> {
        self.chars.get(self.pos + off).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.chars.get(self.pos).copied();
        if let Some(ch) = c {
            self.pos += 1;
            if ch == '\n' {
                self.line += 1;
            }
        }
        c
    }

    fn err<T>(&self, line: usize, message: impl Into<String>) -> Result<T, LexError> {
        Err(LexError {
            line,
            message: message.into(),
        })
    }

    fn push(&mut self, kind: Kind, start: usize, line: usize) {
        let text: String = self.chars[start..self.pos].iter().collect();
        self.out.push(Token { kind, text, line });
    }

    fn run(mut self) -> Result<Vec<Token>, LexError> {
        while let Some(c) = self.peek(0) {
            let start = self.pos;
            let line = self.line;
            if c.is_whitespace() {
                self.bump();
            } else if c == '/' && self.peek(1) == Some('/') {
                while let Some(ch) = self.peek(0) {
                    if ch == '\n' {
                        break;
                    }
                    self.bump();
                }
            } else if c == '/' && self.peek(1) == Some('*') {
                self.block_comment(line)?;
            } else if c == '"' {
                self.bump();
                self.quoted('"', line)?;
                self.suffix();
                self.push(Kind::Literal, start, line);
            } else if c == '\'' {
                self.quote_or_lifetime(start, line)?;
            } else if c.is_ascii_digit() {
                self.number();
                self.push(Kind::Literal, start, line);
            } else if is_ident_start(c) {
                self.word(start, line)?;
            } else {
                self.punct(start, line);
            }
        }
        Ok(self.out)
    }

    fn block_comment(&mut self, line: usize) -> Result<(), LexError> {
        self.bump();
        self.bump();
        let mut depth = 1;
        while depth > 0 {
            match (self.peek(0), self.peek(1)) {
                (Some('/'), Some('*')) => {
                    self.bump();
                    self.bump();
                    depth += 1;
                }
                (Some('*'), Some('/')) => {
                    self.bump();
                    self.bump();
                    depth -= 1;
                }
                (Some(_), _) => {
                    self.bump();
                }
                (None, _) => return self.err(line, "unterminated block comment"),
            }
        }
        Ok(())
    }

    /// Reads up to and including the closing `close`, honouring backslash escapes.
    fn quoted(&mut self, close: char, line: usize) -> Result<(), LexError> {
        loop {
            match self.bump() {
                Some('\\') => {
                    self.bump();
                }
                Some(ch) if ch == close => return Ok(()),
                Some(_) => {}
                None => return self.err(line, "unterminated literal"),
            }
        }
    }

    /// Reads a raw string body after the `r`: `#…#"…"#…#`.
    fn raw_string(&mut self, line: usize) -> Result<(), LexError> {
        let mut hashes = 0;
        while self.peek(0) == Some('#') {
            self.bump();
            hashes += 1;
        }
        if self.bump() != Some('"') {
            return self.err(line, "malformed raw string");
        }
        loop {
            match self.bump() {
                Some('"') => {
                    let mut n = 0;
                    while n < hashes && self.peek(0) == Some('#') {
                        self.bump();
                        n += 1;
                    }
                    if n == hashes {
                        return Ok(());
                    }
                }
                Some(_) => {}
                None => return self.err(line, "unterminated raw string"),
            }
        }
    }

    /// Literal suffixes such as `1u8` or `"x"suffix`.
    fn suffix(&mut self) {
        while self.peek(0).is_some_and(is_ident_continue) {
            self.bump();
        }
    }

    fn quote_or_lifetime(&mut self, start: usize, line: usize) -> Result<(), LexError> {
        // `'\n'`, `'\''`, `'\u{1F600}'`
        if self.peek(1) == Some('\\') {
            self.bump();
            self.quoted('\'', line)?;
            self.push(Kind::Literal, start, line);
            return Ok(());
        }
        // `'a'`, `'"'`, `'é'`
        if self.peek(1).is_some() && self.peek(2) == Some('\'') {
            self.bump();
            self.bump();
            self.bump();
            self.push(Kind::Literal, start, line);
            return Ok(());
        }
        // `'a`, `'static`, `'outer:`
        if self.peek(1).is_some_and(is_ident_start) {
            self.bump();
            self.suffix();
            self.push(Kind::Lifetime, start, line);
            return Ok(());
        }
        self.err(line, "unterminated character literal")
    }

    fn number(&mut self) {
        let hex = self.peek(0) == Some('0') && matches!(self.peek(1), Some('x' | 'X' | 'b' | 'o'));
        while let Some(ch) = self.peek(0) {
            if is_ident_continue(ch) {
                let exp = !hex && (ch == 'e' || ch == 'E');
                self.bump();
                if exp && matches!(self.peek(0), Some('+' | '-')) {
                    self.bump();
                }
            } else if ch == '.' && self.peek(1).is_some_and(|d| d.is_ascii_digit()) && !hex {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn word(&mut self, start: usize, line: usize) -> Result<(), LexError> {
        // Raw identifier `r#match` (but not raw string `r#"…"#`).
        if self.peek(0) == Some('r')
            && self.peek(1) == Some('#')
            && self.peek(2).is_some_and(is_ident_start)
        {
            self.bump();
            self.bump();
            self.suffix();
            self.push(Kind::Ident, start, line);
            return Ok(());
        }
        self.suffix();
        let word: String = self.chars[start..self.pos].iter().collect();
        let next = self.peek(0);
        match (word.as_str(), next) {
            ("b" | "c", Some('"')) => {
                self.bump();
                self.quoted('"', line)?;
            }
            ("b", Some('\'')) => {
                self.bump();
                self.quoted('\'', line)?;
            }
            ("r" | "br" | "cr", Some('"' | '#')) => self.raw_string(line)?,
            _ => {
                self.push(Kind::Ident, start, line);
                return Ok(());
            }
        }
        self.suffix();
        self.push(Kind::Literal, start, line);
        Ok(())
    }

    fn punct(&mut self, start: usize, line: usize) {
        for p in MULTI_PUNCT {
            let n = p.chars().count();
            let matches = p
                .chars()
                .enumerate()
                .all(|(i, pc)| self.peek(i) == Some(pc));
            if matches {
                // `#!` is only an inner attribute opener when `[` follows;
                // otherwise lex `#` and `!` separately.
                if p == "#!" && self.peek(2) != Some('[') {
                    continue;
                }
                for _ in 0..n {
                    self.bump();
                }
                self.push(Kind::Punct, start, line);
                return;
            }
        }
        self.bump();
        self.push(Kind::Punct, start, line);
    }
}

/// Splits Rust source into tokens. Comments and whitespace are dropped.
pub fn lex(src: &str) -> Result<Vec<Token>, LexError> {
    Lexer {
        chars: src.chars().collect(),
        pos: 0,
        line: 1,
        out: Vec::new(),
    }
    .run()
}

fn closer(open: char) -> char {
    match open {
        '(' => ')',
        '[' => ']',
        _ => '}',
    }
}

/// Groups tokens by their brackets. Unbalanced brackets are an error.
pub fn build(tokens: Vec<Token>) -> Result<Vec<Tree>, LexError> {
    let mut stack: Vec<(char, usize, Vec<Tree>)> = vec![(' ', 0, Vec::new())];
    for tok in tokens {
        let first = if tok.kind == Kind::Punct {
            tok.text.chars().next()
        } else {
            None
        };
        match first {
            Some(open @ ('(' | '[' | '{')) => stack.push((open, tok.line, Vec::new())),
            Some(close @ (')' | ']' | '}')) => {
                let (open, line, trees) = stack.pop().unwrap_or((' ', 0, Vec::new()));
                if open == ' ' || closer(open) != close {
                    let message = if open == ' ' {
                        format!("unexpected `{close}`")
                    } else {
                        format!("`{close}` does not match `{open}` opened at line {line}")
                    };
                    return Err(LexError {
                        line: tok.line,
                        message,
                    });
                }
                let group = Tree::Group {
                    delim: open,
                    line,
                    trees,
                };
                if let Some(top) = stack.last_mut() {
                    top.2.push(group);
                }
            }
            _ => {
                if let Some(top) = stack.last_mut() {
                    top.2.push(Tree::Leaf(tok));
                }
            }
        }
    }
    let (open, line, trees) = stack.pop().unwrap_or((' ', 0, Vec::new()));
    if open != ' ' {
        return Err(LexError {
            line,
            message: format!("unclosed `{open}` (no matching `{}`)", closer(open)),
        });
    }
    Ok(trees)
}

/// Lexes and groups in one step.
pub fn parse_trees(src: &str) -> Result<Vec<Tree>, LexError> {
    build(lex(src)?)
}

fn word_like(t: &Token) -> bool {
    t.kind != Kind::Punct
}

/// Writes token trees as compact text: layout and comments disappear, so two
/// pieces of code that differ only in formatting give the same string.
pub fn normalize(trees: &[Tree]) -> String {
    let mut out = String::new();
    let mut prev_word = false;
    write_norm(trees, &mut out, &mut prev_word);
    out
}

fn write_norm(trees: &[Tree], out: &mut String, prev_word: &mut bool) {
    for tree in trees {
        match tree {
            Tree::Leaf(t) => {
                let w = word_like(t);
                if w && *prev_word {
                    out.push(' ');
                }
                out.push_str(&t.text);
                *prev_word = w;
            }
            Tree::Group { delim, trees, .. } => {
                out.push(*delim);
                *prev_word = false;
                write_norm(trees, out, prev_word);
                out.push(closer(*delim));
                *prev_word = false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(src: &str) -> Vec<String> {
        lex(src).unwrap().into_iter().map(|t| t.text).collect()
    }

    #[test]
    fn drops_comments_and_keeps_tokens() {
        assert_eq!(
            texts("a // x\n /* b /* nested */ c */ d"),
            vec!["a".to_string(), "d".to_string()]
        );
    }

    #[test]
    fn lexes_literal_forms() {
        let src = r####"x "a\"b" b"by" c"cs" r"raw" r#"h"a"# br##"x"##x cr"c" b'q' '\'' 'é' '\u{41}' 1.5e-3 0x1e 7u8 "s"sfx"####;
        let toks = lex(src).unwrap();
        let lits: Vec<_> = toks.iter().filter(|t| t.kind == Kind::Literal).collect();
        assert_eq!(lits.len(), 15, "{lits:?}");
        assert_eq!(lits[5].text, "br##\"x\"##x");
        assert_eq!(lits[11].text, "1.5e-3");
        assert_eq!(lits[12].text, "0x1e");
    }

    #[test]
    fn lexes_lifetimes_and_raw_idents() {
        let toks = lex("fn f<'a>(x: &'a str) { 'outer: loop {} r#match }").unwrap();
        let lifetimes: Vec<_> = toks
            .iter()
            .filter(|t| t.kind == Kind::Lifetime)
            .map(|t| t.text.as_str())
            .collect();
        assert_eq!(lifetimes, vec!["'a", "'a", "'outer"]);
        assert!(toks
            .iter()
            .any(|t| t.text == "r#match" && t.kind == Kind::Ident));
    }

    #[test]
    fn lexes_multi_char_punct() {
        assert_eq!(
            texts("a>=b==c..=d"),
            vec!["a", ">=", "b", "==", "c", "..=", "d"]
        );
        assert_eq!(texts("#![x]"), vec!["#!", "[", "x", "]"]);
        assert_eq!(texts("#!x"), vec!["#", "!", "x"]);
    }

    #[test]
    fn counts_lines() {
        let toks = lex("a\n\"x\ny\"\nb").unwrap();
        assert_eq!(toks[0].line, 1);
        assert_eq!(toks[1].line, 2);
        assert_eq!(toks[2].line, 4);
    }

    #[test]
    fn reports_unterminated_things() {
        assert_eq!(
            lex("/* x").unwrap_err().message,
            "unterminated block comment"
        );
        assert_eq!(lex("\"x").unwrap_err().message, "unterminated literal");
        assert_eq!(
            lex("r#\"x\"").unwrap_err().message,
            "unterminated raw string"
        );
        assert_eq!(lex("r#x").unwrap()[0].text, "r#x");
        assert_eq!(lex("br#x").unwrap_err().message, "malformed raw string");
        assert_eq!(
            lex("' ").unwrap_err().message,
            "unterminated character literal"
        );
        assert_eq!(
            lex("x\n\"y").unwrap_err().to_string(),
            "line 2: unterminated literal"
        );
    }

    #[test]
    fn builds_groups_and_reports_imbalance() {
        let trees = parse_trees("a(b[c]{d})").unwrap();
        assert_eq!(trees.len(), 2);
        assert_eq!(trees[1].group('(').unwrap().len(), 3);
        assert_eq!(trees[1].line(), 1);
        assert!(trees[0].group('(').is_none());
        assert_eq!(trees[0].leaf_text(), Some("a"));
        assert_eq!(trees[1].leaf_text(), None);

        let e = parse_trees("{\n(}").unwrap_err();
        assert_eq!(e.message, "`}` does not match `(` opened at line 2");
        assert_eq!(parse_trees(")").unwrap_err().message, "unexpected `)`");
        let e = parse_trees("mod t {\n fn x() {}\n").unwrap_err();
        assert_eq!(e.message, "unclosed `{` (no matching `}`)");
        assert_eq!(e.line, 1);
        assert_eq!(
            parse_trees("[").unwrap_err().message,
            "unclosed `[` (no matching `]`)"
        );
    }

    #[test]
    fn normalize_ignores_layout() {
        let a = parse_trees("assert_eq!(\n  sub(5, 3),\n  2 // two\n);").unwrap();
        let b = parse_trees("assert_eq!(sub(5,3),2);").unwrap();
        assert_eq!(normalize(&a), normalize(&b));
        assert_eq!(normalize(&b), "assert_eq!(sub(5,3),2);");
        let c = parse_trees("let q = x [0];").unwrap();
        assert_eq!(normalize(&c), "let q=x[0];");
    }
}
