/// A single piece of a shell word, preserving quote context so expansion knows whether to
/// expand variables or perform glob matching.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WordPart {
    Literal(String),
    /// Single-quoted literal — never expands variables or globs.
    SingleQuoted(String),
    /// Double-quoted segment — may contain inner Variable/CmdSubst parts, never globs.
    DoubleQuoted(Vec<WordPart>),
    /// `$VAR`, `${VAR}`, `$?`, `$1`, etc.
    Variable(String),
    /// `$(...)` command substitution.
    CmdSubst(String),
    /// `$((...))` integer arithmetic expansion.
    Arith(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word(pub Vec<WordPart>);

impl Word {
    pub fn raw_text(&self) -> String {
        fn push_parts(parts: &[WordPart], out: &mut String) {
            for p in parts {
                match p {
                    WordPart::Literal(s) | WordPart::SingleQuoted(s) => out.push_str(s),
                    WordPart::DoubleQuoted(inner) => push_parts(inner, out),
                    WordPart::Variable(name) => {
                        out.push('$');
                        out.push_str(name);
                    }
                    WordPart::CmdSubst(cmd) => {
                        out.push_str("$(");
                        out.push_str(cmd);
                        out.push(')');
                    }
                    WordPart::Arith(expr) => {
                        out.push_str("$((");
                        out.push_str(expr);
                        out.push_str("))");
                    }
                }
            }
        }
        let mut s = String::new();
        push_parts(&self.0, &mut s);
        s
    }

    pub fn is_keyword(&self, kw: &str) -> bool {
        self.0.len() == 1 && matches!(&self.0[0], WordPart::Literal(s) if s == kw)
    }

    pub fn as_literal_keyword(&self) -> Option<&str> {
        if self.0.len() == 1 {
            if let WordPart::Literal(s) = &self.0[0] {
                return Some(s.as_str());
            }
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Word(Word),
    Pipe,
    And,
    Or,
    Semi,
    Amp,
    Newline,
    RedirOut,        // >
    RedirAppend,     // >>
    RedirIn,         // <
    RedirErr,        // 2>
    RedirErrAppend,  // 2>>
    RedirErrToOut,   // 2>&1
    RedirBoth,       // &>
    RedirBothAppend, // &>>
}

/// Tokenizes a shell command line while preserving quoting, escaping, variables, and `$(...)`.
pub fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < chars.len() {
        let c = chars[i];

        // Skip horizontal whitespace
        if c == ' ' || c == '\t' || c == '\r' {
            i += 1;
            continue;
        }

        // Line continuation outside quotes
        if c == '\\' && i + 1 < chars.len() && chars[i + 1] == '\n' {
            i += 2;
            continue;
        }

        // Comments run to end of line
        if c == '#' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }

        // Operators
        match c {
            '\n' => {
                tokens.push(Token::Newline);
                i += 1;
                continue;
            }
            ';' => {
                tokens.push(Token::Semi);
                i += 1;
                continue;
            }
            '|' => {
                if i + 1 < chars.len() && chars[i + 1] == '|' {
                    tokens.push(Token::Or);
                    i += 2;
                } else {
                    tokens.push(Token::Pipe);
                    i += 1;
                }
                continue;
            }
            '&' => {
                if i + 2 < chars.len() && chars[i + 1] == '>' && chars[i + 2] == '>' {
                    tokens.push(Token::RedirBothAppend);
                    i += 3;
                } else if i + 1 < chars.len() && chars[i + 1] == '>' {
                    tokens.push(Token::RedirBoth);
                    i += 2;
                } else if i + 1 < chars.len() && chars[i + 1] == '&' {
                    tokens.push(Token::And);
                    i += 2;
                } else {
                    tokens.push(Token::Amp);
                    i += 1;
                }
                continue;
            }
            '>' => {
                if i + 1 < chars.len() && chars[i + 1] == '>' {
                    tokens.push(Token::RedirAppend);
                    i += 2;
                } else {
                    tokens.push(Token::RedirOut);
                    i += 1;
                }
                continue;
            }
            '<' => {
                tokens.push(Token::RedirIn);
                i += 1;
                continue;
            }
            '2' => {
                // Check 2>&1, 2>>, 2>
                if i + 3 < chars.len()
                    && chars[i + 1] == '>'
                    && chars[i + 2] == '&'
                    && chars[i + 3] == '1'
                    && is_boundary_before(&chars, i)
                {
                    tokens.push(Token::RedirErrToOut);
                    i += 4;
                    continue;
                }
                if i + 2 < chars.len()
                    && chars[i + 1] == '>'
                    && chars[i + 2] == '>'
                    && is_boundary_before(&chars, i)
                {
                    tokens.push(Token::RedirErrAppend);
                    i += 3;
                    continue;
                }
                if i + 1 < chars.len() && chars[i + 1] == '>' && is_boundary_before(&chars, i) {
                    tokens.push(Token::RedirErr);
                    i += 2;
                    continue;
                }
            }
            _ => {}
        }

        // Read a word
        let word = read_word(&chars, &mut i)?;
        tokens.push(Token::Word(word));
    }

    Ok(tokens)
}

fn is_boundary_before(chars: &[char], idx: usize) -> bool {
    idx == 0 || matches!(chars[idx - 1], ' ' | '\t' | '\n' | ';' | '|' | '&')
}

fn is_word_break(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n' | ';' | '|' | '&' | '>' | '<')
}

fn read_word(chars: &[char], i: &mut usize) -> Result<Word, String> {
    let mut parts: Vec<WordPart> = Vec::new();
    let mut literal = String::new();

    let flush_lit = |lit: &mut String, parts: &mut Vec<WordPart>| {
        if !lit.is_empty() {
            parts.push(WordPart::Literal(std::mem::take(lit)));
        }
    };

    while *i < chars.len() && !is_word_break(chars[*i]) {
        match chars[*i] {
            '\\' => {
                *i += 1;
                if *i < chars.len() {
                    let ch = chars[*i];
                    *i += 1;
                    if matches!(ch, '*' | '?' | '[' | ']' | '~' | '$' | ' ') {
                        flush_lit(&mut literal, &mut parts);
                        parts.push(WordPart::SingleQuoted(ch.to_string()));
                    } else {
                        literal.push(ch);
                    }
                }
            }
            '\'' => {
                flush_lit(&mut literal, &mut parts);
                *i += 1;
                let mut sq = String::new();
                let mut closed = false;
                while *i < chars.len() {
                    if chars[*i] == '\'' {
                        *i += 1;
                        closed = true;
                        break;
                    }
                    sq.push(chars[*i]);
                    *i += 1;
                }
                if !closed {
                    return Err(
                        "syntax error: unexpected EOF while looking for matching `''".to_string(),
                    );
                }
                parts.push(WordPart::SingleQuoted(sq));
            }
            '"' => {
                flush_lit(&mut literal, &mut parts);
                let inner = read_double_quoted(chars, i)?;
                parts.push(WordPart::DoubleQuoted(inner));
            }
            '$' => {
                flush_lit(&mut literal, &mut parts);
                if let Some(p) = read_dollar(chars, i)? {
                    parts.push(p);
                } else {
                    literal.push('$');
                }
            }
            ch => {
                literal.push(ch);
                *i += 1;
            }
        }
    }

    flush_lit(&mut literal, &mut parts);
    Ok(Word(parts))
}

fn read_double_quoted(chars: &[char], i: &mut usize) -> Result<Vec<WordPart>, String> {
    *i += 1; // skip opening "
    let mut inner = Vec::new();
    let mut lit = String::new();

    let flush = |l: &mut String, out: &mut Vec<WordPart>| {
        if !l.is_empty() {
            out.push(WordPart::Literal(std::mem::take(l)));
        }
    };

    while *i < chars.len() {
        match chars[*i] {
            '"' => {
                *i += 1;
                flush(&mut lit, &mut inner);
                return Ok(inner);
            }
            '\\' => {
                *i += 1;
                if *i < chars.len() {
                    let next = chars[*i];
                    if matches!(next, '"' | '\\' | '$' | '`' | '\n') {
                        if next != '\n' {
                            lit.push(next);
                        }
                    } else {
                        lit.push('\\');
                        lit.push(next);
                    }
                    *i += 1;
                }
            }
            '$' => {
                flush(&mut lit, &mut inner);
                if let Some(p) = read_dollar(chars, i)? {
                    inner.push(p);
                } else {
                    lit.push('$');
                }
            }
            ch => {
                lit.push(ch);
                *i += 1;
            }
        }
    }

    Err("syntax error: unexpected EOF while looking for matching `\"'".to_string())
}

fn read_dollar(chars: &[char], i: &mut usize) -> Result<Option<WordPart>, String> {
    *i += 1; // skip $
    if *i >= chars.len() {
        return Ok(None);
    }
    match chars[*i] {
        '(' if chars.get(*i + 1) == Some(&'(') => {
            *i += 2; // skip ((
            let mut paren_depth = 0usize;
            let mut expr = String::new();
            while *i < chars.len() {
                let c = chars[*i];
                if c == '(' {
                    paren_depth += 1;
                    expr.push(c);
                    *i += 1;
                } else if c == ')' {
                    if paren_depth == 0 && chars.get(*i + 1) == Some(&')') {
                        *i += 2; // skip ))
                        return Ok(Some(WordPart::Arith(expr)));
                    }
                    paren_depth = paren_depth.saturating_sub(1);
                    expr.push(c);
                    *i += 1;
                } else {
                    expr.push(c);
                    *i += 1;
                }
            }
            Err("syntax error: unexpected EOF while looking for matching `))'".to_string())
        }
        '(' => {
            *i += 1; // skip (
            let mut depth = 1usize;
            let mut body = String::new();
            let mut in_sq = false;
            let mut in_dq = false;
            while *i < chars.len() {
                let c = chars[*i];
                if in_sq {
                    body.push(c);
                    if c == '\'' {
                        in_sq = false;
                    }
                } else if in_dq {
                    body.push(c);
                    if c == '\\' && *i + 1 < chars.len() {
                        *i += 1;
                        body.push(chars[*i]);
                    } else if c == '"' {
                        in_dq = false;
                    }
                } else if c == '\'' {
                    in_sq = true;
                    body.push(c);
                } else if c == '"' {
                    in_dq = true;
                    body.push(c);
                } else if c == '(' {
                    depth += 1;
                    body.push(c);
                } else if c == ')' {
                    depth -= 1;
                    if depth == 0 {
                        *i += 1;
                        return Ok(Some(WordPart::CmdSubst(body)));
                    }
                    body.push(c);
                } else {
                    body.push(c);
                }
                *i += 1;
            }
            Err("syntax error: unexpected EOF while looking for matching `)'".to_string())
        }
        '{' => {
            *i += 1;
            let mut name = String::new();
            while *i < chars.len() && chars[*i] != '}' {
                name.push(chars[*i]);
                *i += 1;
            }
            if *i >= chars.len() {
                return Err("syntax error: bad substitution (missing `}')".to_string());
            }
            *i += 1; // skip }
            Ok(Some(WordPart::Variable(name)))
        }
        '?' | '#' | '@' | '*' | '$' | '0'..='9' => {
            let name = chars[*i].to_string();
            *i += 1;
            Ok(Some(WordPart::Variable(name)))
        }
        c if c.is_ascii_alphabetic() || c == '_' => {
            let mut name = String::new();
            while *i < chars.len() && (chars[*i].is_ascii_alphanumeric() || chars[*i] == '_') {
                name.push(chars[*i]);
                *i += 1;
            }
            Ok(Some(WordPart::Variable(name)))
        }
        _ => Ok(None),
    }
}
