//! Language-neutral output of parsing one source file.

/// What a definition is, across all languages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SymbolKind {
    Function,
    Method,
    Class,
    Struct,
    Enum,
    Union,
    Interface,
    Trait,
    Impl,
    Module,
    Type,
    Const,
    Macro,
}

impl SymbolKind {
    pub const ALL: [SymbolKind; 13] = [
        SymbolKind::Function,
        SymbolKind::Method,
        SymbolKind::Class,
        SymbolKind::Struct,
        SymbolKind::Enum,
        SymbolKind::Union,
        SymbolKind::Interface,
        SymbolKind::Trait,
        SymbolKind::Impl,
        SymbolKind::Module,
        SymbolKind::Type,
        SymbolKind::Const,
        SymbolKind::Macro,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SymbolKind::Function => "function",
            SymbolKind::Method => "method",
            SymbolKind::Class => "class",
            SymbolKind::Struct => "struct",
            SymbolKind::Enum => "enum",
            SymbolKind::Union => "union",
            SymbolKind::Interface => "interface",
            SymbolKind::Trait => "trait",
            SymbolKind::Impl => "impl",
            SymbolKind::Module => "module",
            SymbolKind::Type => "type",
            SymbolKind::Const => "const",
            SymbolKind::Macro => "macro",
        }
    }

    /// Parses a kind name or a common alias (case-insensitive).
    pub fn parse(text: &str) -> Option<SymbolKind> {
        let kind = match text.trim().to_ascii_lowercase().as_str() {
            "function" | "fn" | "func" => SymbolKind::Function,
            "method" => SymbolKind::Method,
            "class" => SymbolKind::Class,
            "struct" => SymbolKind::Struct,
            "enum" => SymbolKind::Enum,
            "union" => SymbolKind::Union,
            "interface" => SymbolKind::Interface,
            "trait" => SymbolKind::Trait,
            "impl" => SymbolKind::Impl,
            "module" | "mod" | "namespace" => SymbolKind::Module,
            "type" => SymbolKind::Type,
            "const" | "constant" | "static" => SymbolKind::Const,
            "macro" => SymbolKind::Macro,
            _ => return None,
        };
        Some(kind)
    }

    /// Kinds whose nested functions are methods.
    pub fn holds_methods(self) -> bool {
        matches!(
            self,
            SymbolKind::Class
                | SymbolKind::Struct
                | SymbolKind::Enum
                | SymbolKind::Union
                | SymbolKind::Interface
                | SymbolKind::Trait
                | SymbolKind::Impl
        )
    }

    /// Kinds whose body is data (fields, variants) rather than code.
    pub fn is_data(self) -> bool {
        matches!(
            self,
            SymbolKind::Struct
                | SymbolKind::Enum
                | SymbolKind::Union
                | SymbolKind::Interface
                | SymbolKind::Type
                | SymbolKind::Const
        )
    }

    /// False for `impl` blocks, which extend a type defined elsewhere.
    pub fn defines_name(self) -> bool {
        self != SymbolKind::Impl
    }
}

/// A source region: byte offsets (end exclusive) and 1-based inclusive lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_line: usize,
    pub end_line: usize,
}

/// One definition found in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Def {
    pub name: String,
    /// Name including enclosing definitions, e.g. `Server::start` or `app.Store.add`.
    pub qualified: String,
    pub kind: SymbolKind,
    pub span: Span,
    /// The block/body region, when the definition has one.
    pub body: Option<Span>,
    /// One-line header such as `pub fn start(&self) -> Result<()>`.
    pub signature: String,
    /// Index of the enclosing definition in `ParsedFile::defs`.
    pub parent: Option<usize>,
    pub depth: usize,
}

/// How an identifier is used at a reference site.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RefKind {
    Call,
    Type,
    Name,
}

/// One identifier occurrence that is not a definition name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ref {
    pub name: String,
    /// 1-based line.
    pub line: usize,
    /// 1-based byte column.
    pub column: usize,
    pub kind: RefKind,
}

/// Everything extracted from one file. Definitions are sorted by start offset.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedFile {
    pub defs: Vec<Def>,
    pub refs: Vec<Ref>,
    pub line_count: usize,
    /// The file has syntax errors (results are best-effort).
    pub has_errors: bool,
}
