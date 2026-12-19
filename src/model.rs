use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DiffSource {
    WorkingTree,
    Staged,
    Range(String),
    Pr(u64),
    Stdin,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileStatus {
    Added,
    Modified,
    Deleted,
    Renamed { from: String },
    Binary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    pub old_line: Option<usize>,
    pub new_line: Option<usize>,
    pub content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffHunk {
    pub id: String,
    pub file_path: String,
    pub old_start: usize,
    pub old_count: usize,
    pub new_start: usize,
    pub new_count: usize,
    pub header: String,
    pub lines: Vec<DiffLine>,
    pub raw: String,
    pub symbols: Vec<SymbolChange>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    Function,
    Method,
    Struct,
    Class,
    Interface,
    Trait,
    Enum,
    TypeAlias,
    Const,
    Other,
}

impl fmt::Display for SymbolKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            SymbolKind::Function => "fn",
            SymbolKind::Method => "method",
            SymbolKind::Struct => "struct",
            SymbolKind::Class => "class",
            SymbolKind::Interface => "interface",
            SymbolKind::Trait => "trait",
            SymbolKind::Enum => "enum",
            SymbolKind::TypeAlias => "type",
            SymbolKind::Const => "const",
            SymbolKind::Other => "sym",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolChangeKind {
    Added,
    Deleted,
    Modified,
    SignatureChanged,
}

impl fmt::Display for SymbolChangeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            SymbolChangeKind::Added => "added",
            SymbolChangeKind::Deleted => "deleted",
            SymbolChangeKind::Modified => "modified",
            SymbolChangeKind::SignatureChanged => "sig changed",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolChange {
    pub name: String,
    pub kind: SymbolKind,
    pub change: SymbolChangeKind,
    pub is_public: bool,
    pub old_sig: Option<String>,
    pub new_sig: Option<String>,
    pub start_line: usize,
    pub end_line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum Layer {
    Api,
    Core,
    Data,
    Ui,
    Tests,
    Config,
    Docs,
    Other,
}

impl fmt::Display for Layer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            Layer::Api => "API",
            Layer::Core => "CORE",
            Layer::Data => "DATA",
            Layer::Ui => "UI",
            Layer::Tests => "TESTS",
            Layer::Config => "CONFIG",
            Layer::Docs => "DOCS",
            Layer::Other => "OTHER",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum RiskSeverity {
    High,
    Medium,
    Low,
}

impl fmt::Display for RiskSeverity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            RiskSeverity::High => "HIGH",
            RiskSeverity::Medium => "MED",
            RiskSeverity::Low => "LOW",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RiskKind {
    PublicApiChange,
    UntestedChange,
    DeletedTest,
    HighFanIn,
    SecuritySensitive,
    MassiveChurn,
}

impl fmt::Display for RiskKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = match self {
            RiskKind::PublicApiChange => "PUBLIC_API_CHANGE",
            RiskKind::UntestedChange => "UNTESTED_CHANGE",
            RiskKind::DeletedTest => "DELETED_TEST",
            RiskKind::HighFanIn => "HIGH_FAN_IN",
            RiskKind::SecuritySensitive => "SECURITY_SENSITIVE",
            RiskKind::MassiveChurn => "MASSIVE_CHURN",
        };
        f.write_str(s)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RiskFlag {
    pub kind: RiskKind,
    pub severity: RiskSeverity,
    pub file: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallerRef {
    pub caller_file: String,
    pub line: usize,
    pub matched: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffFile {
    pub path: String,
    pub old_path: Option<String>,
    pub status: FileStatus,
    pub language: String,
    pub layer: Layer,
    pub is_noise: bool,
    pub additions: usize,
    pub deletions: usize,
    pub hunks: Vec<DiffHunk>,
    pub symbols: Vec<SymbolChange>,
    pub callers: Vec<CallerRef>,
    pub risks: Vec<RiskFlag>,
    pub raw_tokens: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffAnalysis {
    pub label: String,
    pub repo_root: Option<String>,
    pub files: Vec<DiffFile>,
    pub risks: Vec<RiskFlag>,
    pub total_additions: usize,
    pub total_deletions: usize,
    pub raw_diff_tokens: usize,
    pub compact_tokens: usize,
    pub saved_pct: f64,
}
