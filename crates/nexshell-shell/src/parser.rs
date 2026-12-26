use crate::ast::{
    Command, List, ListItem, ListOp, Pipeline, Redirect, RedirectKind, SimpleCommand,
};
use crate::lexer::{Token, Word};

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

/// Parses tokenized shell input into a structured `List` AST.
pub fn parse(tokens: Vec<Token>) -> Result<List, String> {
    let mut p = Parser { tokens, pos: 0 };
    let list = p.parse_list(&[])?;
    p.skip_separators();
    if let Some(tok) = p.peek() {
        return Err(format!("syntax error near unexpected token `{:?}'", tok));
    }
    Ok(list)
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek(), Some(Token::Newline)) {
            self.pos += 1;
        }
    }

    fn skip_separators(&mut self) {
        while matches!(self.peek(), Some(Token::Newline | Token::Semi)) {
            self.pos += 1;
        }
    }

    fn peek_keyword(&self) -> Option<&str> {
        match self.peek() {
            Some(Token::Word(w)) => w.as_literal_keyword(),
            _ => None,
        }
    }

    fn is_stop_keyword(&self, stops: &[&str]) -> bool {
        self.peek_keyword().is_some_and(|kw| stops.contains(&kw))
    }

    fn expect_keyword(&mut self, kw: &str) -> Result<(), String> {
        self.skip_newlines();
        match self.peek_keyword() {
            Some(k) if k == kw => {
                self.pos += 1;
                Ok(())
            }
            Some(other) => Err(format!(
                "syntax error: expected `{}', found `{}'",
                kw, other
            )),
            None => Err(format!(
                "syntax error: expected `{}', found end of input",
                kw
            )),
        }
    }

    fn parse_list(&mut self, stops: &[&str]) -> Result<List, String> {
        let mut items = Vec::new();
        loop {
            self.skip_separators();
            if self.peek().is_none() || self.is_stop_keyword(stops) {
                break;
            }
            let pipeline = self.parse_pipeline()?;
            let op = match self.peek() {
                Some(Token::And) => {
                    self.pos += 1;
                    self.skip_newlines();
                    ListOp::And
                }
                Some(Token::Or) => {
                    self.pos += 1;
                    self.skip_newlines();
                    ListOp::Or
                }
                Some(Token::Amp) => {
                    self.pos += 1;
                    ListOp::Background
                }
                Some(Token::Semi | Token::Newline) => {
                    self.pos += 1;
                    ListOp::Seq
                }
                _ => ListOp::Seq,
            };
            items.push(ListItem { pipeline, op });
        }
        Ok(List { items })
    }

    fn parse_pipeline(&mut self) -> Result<Pipeline, String> {
        let mut commands = Vec::new();
        loop {
            self.skip_newlines();
            commands.push(self.parse_command()?);
            if matches!(self.peek(), Some(Token::Pipe)) {
                self.pos += 1;
                self.skip_newlines();
                if self.peek().is_none() {
                    return Err("syntax error near unexpected token `|'".to_string());
                }
            } else {
                break;
            }
        }
        Ok(Pipeline { commands })
    }

    fn parse_command(&mut self) -> Result<Command, String> {
        match self.peek_keyword() {
            Some("if") => self.parse_if(),
            Some("for") => self.parse_for(),
            Some("while") => self.parse_while(),
            Some("function") => self.parse_keyword_function(),
            _ => {
                if self.starts_sh_function() {
                    self.parse_sh_function()
                } else {
                    self.parse_simple().map(Command::Simple)
                }
            }
        }
    }

    fn starts_sh_function(&self) -> bool {
        let Some(Token::Word(w)) = self.tokens.get(self.pos) else {
            return false;
        };
        let Some(lit) = w.as_literal_keyword() else {
            return false;
        };
        if let Some(prefix) = lit.strip_suffix("(){") {
            return is_valid_ident(prefix);
        }
        if let Some(prefix) = lit.strip_suffix("()") {
            return is_valid_ident(prefix);
        }
        if is_valid_ident(lit) {
            if let Some(Token::Word(w2)) = self.tokens.get(self.pos + 1) {
                return matches!(w2.as_literal_keyword(), Some("()") | Some("(){"));
            }
        }
        false
    }

    fn parse_keyword_function(&mut self) -> Result<Command, String> {
        self.expect_keyword("function")?;
        let raw_name = match self.next() {
            Some(Token::Word(w)) => w.raw_text(),
            _ => return Err("syntax error: expected function name after `function'".into()),
        };
        let (name, opened_brace) = if let Some(n) = raw_name.strip_suffix("(){") {
            (n.to_string(), true)
        } else if let Some(n) = raw_name.strip_suffix("()") {
            (n.to_string(), false)
        } else if let Some(n) = raw_name.strip_suffix('{') {
            (n.to_string(), true)
        } else {
            (raw_name, false)
        };
        if !is_valid_ident(&name) {
            return Err(format!("syntax error: invalid function name `{}'", name));
        }
        let mut have_brace = opened_brace;
        if !have_brace {
            if matches!(self.peek_keyword(), Some("()")) {
                self.pos += 1;
            } else if matches!(self.peek_keyword(), Some("(){")) {
                self.pos += 1;
                have_brace = true;
            }
        }
        self.finish_function_body(name, have_brace)
    }

    fn parse_sh_function(&mut self) -> Result<Command, String> {
        let raw = match self.next() {
            Some(Token::Word(w)) => w.raw_text(),
            _ => return Err("syntax error: expected function definition".into()),
        };
        let (name, have_brace) = if let Some(n) = raw.strip_suffix("(){") {
            (n.to_string(), true)
        } else if let Some(n) = raw.strip_suffix("()") {
            (n.to_string(), false)
        } else {
            let next_kw = self.peek_keyword().unwrap_or("");
            let opened = next_kw == "(){";
            self.pos += 1;
            (raw, opened)
        };
        self.finish_function_body(name, have_brace)
    }

    fn finish_function_body(
        &mut self,
        name: String,
        already_open: bool,
    ) -> Result<Command, String> {
        if !already_open {
            self.skip_newlines();
            self.expect_keyword("{")?;
        }
        let body = self.parse_list(&["}"])?;
        self.expect_keyword("}")?;
        Ok(Command::FunctionDef { name, body })
    }

    fn parse_if(&mut self) -> Result<Command, String> {
        self.expect_keyword("if")?;
        let mut branches = Vec::new();
        let cond = self.parse_list(&["then"])?;
        self.expect_keyword("then")?;
        let body = self.parse_list(&["elif", "else", "fi"])?;
        branches.push((cond, body));

        while self.peek_keyword() == Some("elif") {
            self.pos += 1;
            let c = self.parse_list(&["then"])?;
            self.expect_keyword("then")?;
            let b = self.parse_list(&["elif", "else", "fi"])?;
            branches.push((c, b));
        }

        let else_body = if self.peek_keyword() == Some("else") {
            self.pos += 1;
            Some(self.parse_list(&["fi"])?)
        } else {
            None
        };

        self.expect_keyword("fi")?;
        Ok(Command::If {
            branches,
            else_body,
        })
    }

    fn parse_for(&mut self) -> Result<Command, String> {
        self.expect_keyword("for")?;
        let var = match self.next() {
            Some(Token::Word(w)) => w.raw_text(),
            _ => return Err("syntax error: expected variable name after `for'".to_string()),
        };
        let mut words = Vec::new();
        self.skip_newlines();
        if self.peek_keyword() == Some("in") {
            self.pos += 1;
            while let Some(Token::Word(_)) = self.peek() {
                if self.peek_keyword() == Some("do") {
                    break;
                }
                if let Some(Token::Word(w)) = self.next() {
                    words.push(w);
                }
            }
        }
        self.skip_separators();
        self.expect_keyword("do")?;
        let body = self.parse_list(&["done"])?;
        self.expect_keyword("done")?;
        Ok(Command::For { var, words, body })
    }

    fn parse_while(&mut self) -> Result<Command, String> {
        self.expect_keyword("while")?;
        let cond = self.parse_list(&["do"])?;
        self.expect_keyword("do")?;
        let body = self.parse_list(&["done"])?;
        self.expect_keyword("done")?;
        Ok(Command::While { cond, body })
    }

    fn parse_simple(&mut self) -> Result<SimpleCommand, String> {
        let mut assignments = Vec::new();
        let mut args = Vec::new();
        let mut redirects = Vec::new();

        loop {
            match self.peek() {
                Some(Token::Word(w)) => {
                    // Check leading VAR=value assignment before any command word
                    if args.is_empty() {
                        if let Some((name, val)) = split_assignment(w) {
                            assignments.push((name, val));
                            self.pos += 1;
                            continue;
                        }
                    }
                    args.push(w.clone());
                    self.pos += 1;
                }
                Some(Token::RedirOut) => {
                    self.pos += 1;
                    redirects.push(self.expect_redir_target(RedirectKind::StdoutTrunc)?);
                }
                Some(Token::RedirAppend) => {
                    self.pos += 1;
                    redirects.push(self.expect_redir_target(RedirectKind::StdoutAppend)?);
                }
                Some(Token::RedirIn) => {
                    self.pos += 1;
                    redirects.push(self.expect_redir_target(RedirectKind::Stdin)?);
                }
                Some(Token::RedirErr) => {
                    self.pos += 1;
                    redirects.push(self.expect_redir_target(RedirectKind::StderrTrunc)?);
                }
                Some(Token::RedirErrAppend) => {
                    self.pos += 1;
                    redirects.push(self.expect_redir_target(RedirectKind::StderrAppend)?);
                }
                Some(Token::RedirBoth) => {
                    self.pos += 1;
                    redirects.push(self.expect_redir_target(RedirectKind::BothTrunc)?);
                }
                Some(Token::RedirBothAppend) => {
                    self.pos += 1;
                    redirects.push(self.expect_redir_target(RedirectKind::BothAppend)?);
                }
                Some(Token::RedirErrToOut) => {
                    self.pos += 1;
                    redirects.push(Redirect {
                        kind: RedirectKind::StderrToStdout,
                        target: None,
                    });
                }
                _ => break,
            }
        }

        if assignments.is_empty() && args.is_empty() && redirects.is_empty() {
            return Err(format!(
                "syntax error near unexpected token `{:?}'",
                self.peek()
            ));
        }

        Ok(SimpleCommand {
            assignments,
            args,
            redirects,
        })
    }

    fn expect_redir_target(&mut self, kind: RedirectKind) -> Result<Redirect, String> {
        match self.next() {
            Some(Token::Word(w)) => Ok(Redirect {
                kind,
                target: Some(w),
            }),
            _ => Err("syntax error near unexpected token `newline'".to_string()),
        }
    }
}

fn is_valid_ident(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn split_assignment(word: &Word) -> Option<(String, Word)> {
    use crate::lexer::WordPart;
    let first = word.0.first()?;
    let WordPart::Literal(lit) = first else {
        return None;
    };
    let eq_idx = lit.find('=')?;
    let name = &lit[..eq_idx];
    if !is_valid_ident(name) {
        return None;
    }
    let mut parts = Vec::new();
    let rest = &lit[eq_idx + 1..];
    if !rest.is_empty() {
        parts.push(WordPart::Literal(rest.to_string()));
    }
    parts.extend(word.0[1..].iter().cloned());
    Some((name.to_string(), Word(parts)))
}
