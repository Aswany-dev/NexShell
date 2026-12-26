use crate::lexer::Word;

#[derive(Debug, Clone)]
pub enum RedirectKind {
    StdoutTrunc,
    StdoutAppend,
    Stdin,
    StderrTrunc,
    StderrAppend,
    StderrToStdout,
    BothTrunc,
    BothAppend,
}

#[derive(Debug, Clone)]
pub struct Redirect {
    pub kind: RedirectKind,
    pub target: Option<Word>,
}

#[derive(Debug, Clone)]
pub struct SimpleCommand {
    pub assignments: Vec<(String, Word)>,
    pub args: Vec<Word>,
    pub redirects: Vec<Redirect>,
}

#[derive(Debug, Clone)]
pub enum Command {
    Simple(SimpleCommand),
    If {
        branches: Vec<(List, List)>,
        else_body: Option<List>,
    },
    For {
        var: String,
        words: Vec<Word>,
        body: List,
    },
    While {
        cond: List,
        body: List,
    },
    FunctionDef {
        name: String,
        body: List,
    },
}

#[derive(Debug, Clone)]
pub struct Pipeline {
    pub commands: Vec<Command>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListOp {
    Seq,
    And,
    Or,
    Background,
}

#[derive(Debug, Clone)]
pub struct ListItem {
    pub pipeline: Pipeline,
    pub op: ListOp,
}

#[derive(Debug, Clone)]
pub struct List {
    pub items: Vec<ListItem>,
}
