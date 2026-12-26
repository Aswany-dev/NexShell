use std::collections::HashMap;
use std::sync::OnceLock;

use nexshell_shell::registry::{all_command_specs, CommandStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FlagDoc {
    pub flag: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ArgDoc {
    pub name: String,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandDoc {
    pub name: String,
    pub aliases: Vec<String>,
    pub category: String,
    pub status: CommandStatus,
    pub status_note: String,
    pub summary: String,
    pub syntax: String,
    pub args: Vec<ArgDoc>,
    pub flags: Vec<FlagDoc>,
    pub examples: Vec<String>,
    pub distros: Vec<String>,
    pub related: Vec<String>,
}

static COMMAND_DOCS: OnceLock<Vec<CommandDoc>> = OnceLock::new();
static COMMAND_INDEX: OnceLock<HashMap<String, usize>> = OnceLock::new();

fn docs_cache() -> &'static [CommandDoc] {
    COMMAND_DOCS.get_or_init(|| {
        all_command_specs()
            .iter()
            .map(|spec| CommandDoc {
                name: spec.name.to_string(),
                aliases: spec.aliases.iter().map(|a| (*a).to_string()).collect(),
                category: spec.level_group.to_string(),
                status: spec.status,
                status_note: spec.status_note.to_string(),
                summary: spec.summary.to_string(),
                syntax: spec.syntax.to_string(),
                args: spec
                    .args
                    .iter()
                    .map(|a| ArgDoc {
                        name: a.name.to_string(),
                        description: a.description.to_string(),
                    })
                    .collect(),
                flags: spec
                    .flags
                    .iter()
                    .map(|f| FlagDoc {
                        flag: f.flag.to_string(),
                        description: f.description.to_string(),
                    })
                    .collect(),
                examples: spec.examples.iter().map(|e| (*e).to_string()).collect(),
                distros: spec.distros.iter().map(|d| (*d).to_string()).collect(),
                related: spec.related.iter().map(|r| (*r).to_string()).collect(),
            })
            .collect()
    })
}

fn index_cache() -> &'static HashMap<String, usize> {
    COMMAND_INDEX.get_or_init(|| {
        let docs = docs_cache();
        let mut map = HashMap::with_capacity(docs.len() + 16);
        for (idx, doc) in docs.iter().enumerate() {
            map.insert(doc.name.clone(), idx);
            for alias in &doc.aliases {
                map.insert(alias.clone(), idx);
            }
        }
        map
    })
}

/// Returns a cloned catalog derived directly from `nexshell_shell::registry`.
pub fn all_commands() -> Vec<CommandDoc> {
    docs_cache().to_vec()
}

/// Returns a zero-allocation slice reference to the cached command catalog.
pub fn all_commands_ref() -> &'static [CommandDoc] {
    docs_cache()
}

/// O(1) lookup resolving both canonical command names and aliases without cloning.
pub fn find_command_ref(name: &str) -> Option<&'static CommandDoc> {
    let idx = *index_cache().get(name)?;
    docs_cache().get(idx)
}

/// O(1) lookup resolving both canonical command names and aliases.
pub fn find_command(name: &str) -> Option<CommandDoc> {
    find_command_ref(name).cloned()
}
