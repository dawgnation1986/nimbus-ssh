use crate::models::RemoteEntry;
use eframe::egui::text::LayoutJob;
use eframe::egui::{Color32, FontId, TextFormat};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    Rust,
    Python,
    Js,
    Ts,
    Json,
    Toml,
    Yaml,
    Shell,
    C,
    Cpp,
    CSharp,
    Java,
    Go,
    Html,
    Css,
    Markdown,
    Sql,
    Config,
    Plain,
}

impl Lang {
    pub fn from_path(path: &Path) -> Lang {
        let name = path.file_name().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        let ext = path.extension().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        if name == "dockerfile" || name.starts_with("dockerfile.") {
            return Lang::Shell;
        }
        if name == "makefile" || name == "cmakelists.txt" {
            return Lang::Shell;
        }
        match ext.as_str() {
            "rs" => Lang::Rust,
            "py" | "pyw" => Lang::Python,
            "js" | "mjs" | "cjs" | "jsx" => Lang::Js,
            "ts" | "tsx" => Lang::Ts,
            "json" | "jsonc" | "json5" => Lang::Json,
            "toml" => Lang::Toml,
            "yaml" | "yml" => Lang::Yaml,
            "sh" | "bash" | "zsh" | "fish" | "bat" | "cmd" | "ps1" => Lang::Shell,
            "c" | "h" => Lang::C,
            "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => Lang::Cpp,
            "cs" => Lang::CSharp,
            "java" | "kt" | "kts" => Lang::Java,
            "go" => Lang::Go,
            "html" | "htm" | "xml" | "svg" | "vue" => Lang::Html,
            "css" | "scss" | "less" => Lang::Css,
            "md" | "markdown" | "mdx" => Lang::Markdown,
            "sql" => Lang::Sql,
            "ini" | "conf" | "cfg" | "properties" | "env" | "gitignore" | "editorconfig" => Lang::Config,
            _ => Lang::Plain,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Lang::Rust => "Rust",
            Lang::Python => "Python",
            Lang::Js => "JavaScript",
            Lang::Ts => "TypeScript",
            Lang::Json => "JSON",
            Lang::Toml => "TOML",
            Lang::Yaml => "YAML",
            Lang::Shell => "Shell",
            Lang::C => "C",
            Lang::Cpp => "C++",
            Lang::CSharp => "C#",
            Lang::Java => "Java / Kotlin",
            Lang::Go => "Go",
            Lang::Html => "HTML / XML",
            Lang::Css => "CSS",
            Lang::Markdown => "Markdown",
            Lang::Sql => "SQL",
            Lang::Config => "Config",
            Lang::Plain => "Plain Text",
        }
    }

    fn keywords(self) -> &'static [&'static str] {
        match self {
            Lang::Rust => &[
                "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in",
                "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait", "true", "type",
                "unsafe", "use", "where", "while", "macro_rules",
            ],
            Lang::Python => &[
                "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif", "else", "except", "False", "finally", "for",
                "from", "global", "if", "import", "in", "is", "lambda", "None", "nonlocal", "not", "or", "pass", "raise", "return", "True", "try", "while",
                "with", "yield", "match", "case",
            ],
            Lang::Js | Lang::Ts => &[
                "abstract", "as", "async", "await", "break", "case", "catch", "class", "const", "continue", "debugger", "default", "delete", "do", "else",
                "enum", "export", "extends", "false", "finally", "for", "from", "function", "get", "if", "implements", "import", "in", "instanceof",
                "interface", "let", "namespace", "new", "null", "of", "private", "protected", "public", "readonly", "return", "set", "static", "super",
                "switch", "this", "throw", "true", "try", "type", "typeof", "undefined", "var", "void", "while", "with", "yield",
            ],
            Lang::Json => &["true", "false", "null"],
            Lang::Toml | Lang::Yaml | Lang::Config => &["true", "false", "null"],
            Lang::Shell => &[
                "if", "then", "else", "elif", "fi", "for", "in", "do", "done", "while", "until", "case", "esac", "function", "return", "exit", "export",
                "local", "readonly", "set", "unset", "source", "alias", "echo", "cd", "sudo",
            ],
            Lang::C => &[
                "auto", "break", "case", "char", "const", "continue", "default", "do", "double", "else", "enum", "extern", "float", "for", "goto", "if",
                "int", "long", "register", "return", "short", "signed", "sizeof", "static", "struct", "switch", "typedef", "union", "unsigned", "void",
                "volatile", "while", "NULL", "true", "false",
            ],
            Lang::Cpp => &[
                "auto", "bool", "break", "case", "catch", "char", "class", "const", "constexpr", "continue", "default", "delete", "do", "double", "else",
                "enum", "explicit", "extern", "false", "float", "for", "friend", "if", "inline", "int", "long", "namespace", "new", "noexcept", "nullptr",
                "operator", "private", "protected", "public", "return", "short", "signed", "sizeof", "static", "struct", "switch", "template", "this",
                "throw", "true", "try", "typedef", "typename", "union", "unsigned", "using", "virtual", "void", "volatile", "while",
            ],
            Lang::CSharp => &[
                "abstract", "as", "async", "await", "base", "bool", "break", "byte", "case", "catch", "char", "class", "const", "continue", "decimal",
                "default", "delegate", "do", "double", "else", "enum", "event", "false", "finally", "fixed", "float", "for", "foreach", "get", "if",
                "implicit", "in", "int", "interface", "internal", "is", "lock", "long", "namespace", "new", "null", "object", "operator", "out", "override",
                "params", "private", "protected", "public", "readonly", "ref", "return", "sealed", "set", "short", "sizeof", "static", "string", "struct",
                "switch", "this", "throw", "true", "try", "typeof", "uint", "ulong", "using", "var", "virtual", "void", "while", "yield",
            ],
            Lang::Java => &[
                "abstract", "assert", "boolean", "break", "byte", "case", "catch", "char", "class", "const", "continue", "default", "do", "double", "else",
                "enum", "extends", "false", "final", "finally", "float", "for", "fun", "if", "implements", "import", "instanceof", "int", "interface", "long",
                "new", "null", "object", "override", "package", "private", "protected", "public", "return", "short", "static", "super", "switch", "this",
                "throw", "throws", "true", "try", "val", "var", "void", "when", "while",
            ],
            Lang::Go => &[
                "break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough", "false", "for", "func", "go", "goto", "if",
                "import", "interface", "map", "nil", "package", "range", "return", "select", "struct", "switch", "true", "type", "var",
            ],
            Lang::Html => &["DOCTYPE", "html", "head", "body", "div", "span", "script", "style", "class", "id"],
            Lang::Css => &["important", "media", "import", "keyframes", "root", "from", "to"],
            Lang::Sql => &[
                "SELECT", "FROM", "WHERE", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "CREATE", "TABLE", "DROP", "ALTER", "JOIN", "LEFT",
                "RIGHT", "INNER", "OUTER", "ON", "GROUP", "BY", "ORDER", "HAVING", "LIMIT", "OFFSET", "AS", "AND", "OR", "NOT", "NULL", "IS", "IN", "LIKE",
                "PRIMARY", "KEY", "FOREIGN", "REFERENCES", "DEFAULT", "UNIQUE", "INDEX", "COUNT", "SUM", "AVG", "MIN", "MAX", "select", "from", "where",
                "insert", "into", "values", "update", "set", "delete", "create", "table", "join", "on", "and", "or", "not", "null", "as", "order", "by",
            ],
            Lang::Markdown | Lang::Plain => &[],
        }
    }

    fn types(self) -> &'static [&'static str] {
        match self {
            Lang::Rust => &["String", "Vec", "Option", "Result", "Box", "Arc", "Rc", "HashMap", "HashSet", "BTreeMap", "usize", "isize", "u8", "u16", "u32", "u64", "u128", "i8", "i16", "i32", "i64", "i128", "f32", "f64", "bool", "char", "str"],
            Lang::Python => &["int", "float", "str", "bool", "list", "dict", "set", "tuple", "bytes", "object", "Exception", "ValueError", "RuntimeError"],
            Lang::Js | Lang::Ts => &["string", "number", "boolean", "any", "unknown", "never", "void", "object", "Array", "Promise", "Map", "Set", "Record", "Partial"],
            Lang::C => &["int", "char", "long", "short", "float", "double", "void", "size_t", "ssize_t", "uint8_t", "uint16_t", "uint32_t", "uint64_t", "int32_t", "int64_t", "bool", "FILE"],
            Lang::Cpp => &["int", "char", "long", "short", "float", "double", "void", "bool", "size_t", "string", "vector", "map", "set", "unique_ptr", "shared_ptr", "auto", "uint32_t", "uint64_t"],
            Lang::CSharp => &["int", "string", "bool", "float", "double", "decimal", "long", "short", "byte", "char", "void", "object", "var", "Task", "List", "Dictionary", "IEnumerable", "Guid"],
            Lang::Java => &["int", "long", "short", "byte", "float", "double", "boolean", "char", "void", "String", "Object", "List", "Map", "Set", "Integer", "Long", "Boolean", "Double"],
            Lang::Go => &["int", "int8", "int16", "int32", "int64", "uint", "uint8", "uint16", "uint32", "uint64", "float32", "float64", "string", "bool", "byte", "rune", "error", "any"],
            Lang::Sql => &["INT", "INTEGER", "BIGINT", "VARCHAR", "TEXT", "BOOLEAN", "DATE", "TIMESTAMP", "FLOAT", "DOUBLE", "DECIMAL", "int", "varchar", "text"],
            _ => &[],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorDialogMode {
    OpenFile,
    OpenFolder,
    NewFile,
    SaveAs,
}

#[derive(Clone, Debug)]
pub struct DirEntryInfo {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EditorScope {
    Local,
    Remote,
}

impl EditorScope {
    pub fn label(self) -> &'static str {
        match self {
            EditorScope::Local => "本地",
            EditorScope::Remote => "远程",
        }
    }
}

#[derive(Clone, Debug)]
pub struct RemoteFileRef {
    pub session_id: u64,
    pub host_label: String,
    pub path: String,
}

#[derive(Clone)]
pub struct RemoteHostOption {
    pub id: u64,
    pub name: String,
    pub endpoint: String,
    pub ready: bool,
}

#[derive(Clone, Debug)]
pub struct PendingRemoteOpen {
    pub request_id: u64,
    pub session_id: u64,
    pub path: String,
}

pub struct EditorTab {
    pub id: u64,
    pub path: PathBuf,
    pub name: String,
    pub content: String,
    pub saved: String,
    pub language: Lang,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub remote: Option<RemoteFileRef>,
    pub saving: bool,
    pub save_req: Option<u64>,
    pub save_snapshot: Option<String>,
}

impl EditorTab {
    pub fn modified(&self) -> bool {
        self.content != self.saved
    }
}

pub struct EditorState {
    pub current_dir: PathBuf,
    pub tree_entries: Vec<DirEntryInfo>,
    pub tree_error: Option<String>,
    pub tabs: Vec<EditorTab>,
    pub active_tab: Option<u64>,
    pub next_tab_id: u64,
    pub find_open: bool,
    pub find_query: String,
    pub replace_query: String,
    pub show_hidden: bool,
    pub word_wrap: bool,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub focus_editor_once: bool,
    pub reset_cursor_once: bool,
    pub focus_find_once: bool,
    // ---------- 远程编辑（SFTP） ----------
    pub scope: EditorScope,
    pub remote_session: Option<u64>,
    pub remote_path: String,
    pub remote_entries: Vec<RemoteEntry>,
    pub remote_loading: bool,
    pub remote_loaded: bool,
    pub remote_error: Option<String>,
    pub remote_req: u64,
    pub next_remote_req: u64,
    pub remote_need_load: bool,
    pub remote_opening: Option<String>,
    pub pending_open: Option<PendingRemoteOpen>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            current_dir: PathBuf::new(),
            tree_entries: Vec::new(),
            tree_error: None,
            tabs: Vec::new(),
            active_tab: None,
            next_tab_id: 1,
            find_open: false,
            find_query: String::new(),
            replace_query: String::new(),
            show_hidden: false,
            word_wrap: false,
            cursor_line: 1,
            cursor_col: 1,
            focus_editor_once: false,
            reset_cursor_once: false,
            focus_find_once: false,
            scope: EditorScope::Local,
            remote_session: None,
            remote_path: "~".into(),
            remote_entries: Vec::new(),
            remote_loading: false,
            remote_loaded: false,
            remote_error: None,
            remote_req: 0,
            next_remote_req: 1,
            remote_need_load: false,
            remote_opening: None,
            pending_open: None,
        }
    }
}

pub fn expand_home(raw: &str) -> PathBuf {
    let raw = raw.trim();
    if raw == "~" {
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            return PathBuf::from(home);
        }
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(raw)
}

impl EditorState {
    pub fn new(workspace: &str) -> Self {
        let mut st = Self::default();
        let raw = workspace.trim();
        if !raw.is_empty() {
            let path = expand_home(raw);
            if path.is_dir() {
                st.current_dir = path;
            } else if path.is_file() {
                if let Some(parent) = path.parent() {
                    st.current_dir = parent.to_path_buf();
                }
            }
        }
        st.refresh_tree();
        st
    }

    pub fn refresh_tree(&mut self) {
        self.tree_error = None;
        if self.current_dir.as_os_str().is_empty() || !self.current_dir.is_dir() {
            self.tree_entries.clear();
            return;
        }
        let rd = match std::fs::read_dir(&self.current_dir) {
            Ok(rd) => rd,
            Err(e) => {
                self.tree_error = Some(format!("读取目录失败：{e}"));
                self.tree_entries.clear();
                return;
            }
        };
        let mut entries: Vec<DirEntryInfo> = Vec::new();
        for item in rd.flatten() {
            let path = item.path();
            let name = item.file_name().to_string_lossy().to_string();
            if !self.show_hidden && name.starts_with('.') {
                continue;
            }
            let Ok(meta) = item.metadata() else { continue };
            let is_dir = meta.is_dir();
            let modified = meta.modified().ok();
            entries.push(DirEntryInfo { path, name, is_dir, size: if is_dir { 0 } else { meta.len() }, modified });
        }
        entries.sort_by(|a, b| match (a.is_dir, b.is_dir) {
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
        });
        self.tree_entries = entries;
    }

    pub fn set_dir(&mut self, dir: &Path) -> Result<(), String> {
        let dir = dir.canonicalize().map_err(|e| format!("无法访问目录：{e}"))?;
        if !dir.is_dir() {
            return Err(format!("不是文件夹：{}", dir.display()));
        }
        self.current_dir = dir;
        self.refresh_tree();
        Ok(())
    }

    pub fn open_file(&mut self, raw: &Path) -> Result<(), String> {
        let path = raw.canonicalize().map_err(|e| format!("无法打开文件：{e}"))?;
        if path.is_dir() {
            return Err("目标是文件夹，不是文件".into());
        }
        if let Some(tab) = self.tabs.iter().find(|t| t.path == path) {
            self.active_tab = Some(tab.id);
            self.focus_editor_once = true;
            return Ok(());
        }
        let meta = std::fs::metadata(&path).map_err(|e| format!("无法读取文件信息：{e}"))?;
        if meta.len() > 4 * 1024 * 1024 {
            return Err(format!("文件超过 4 MB（{}），内置编辑器暂不打开大文件", meta.len()));
        }
        let bytes = std::fs::read(&path).map_err(|e| format!("读取文件失败：{e}"))?;
        if bytes.iter().take(8192).any(|b| *b == 0) {
            return Err("检测到二进制内容，无法以文本方式打开".into());
        }
        let content = String::from_utf8_lossy(&bytes).to_string();
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "untitled".into());
        let language = Lang::from_path(&path);
        self.tabs.push(EditorTab {
            id,
            path,
            name,
            saved: content.clone(),
            content,
            language,
            cursor_line: 1,
            cursor_col: 1,
            remote: None,
            saving: false,
            save_req: None,
            save_snapshot: None,
        });
        self.active_tab = Some(id);
        self.find_query.clear();
        self.replace_query.clear();
        self.focus_editor_once = true;
        self.reset_cursor_once = true;
        Ok(())
    }

    /// 打开远端文本内容为标签页（同一远端路径已打开时直接切换）。
    pub fn open_remote_tab(&mut self, session_id: u64, host_label: String, path: String, content: String) {
        if let Some(tab) = self
            .tabs
            .iter()
            .find(|t| t.remote.as_ref().map(|r| r.session_id == session_id && r.path == path).unwrap_or(false))
        {
            self.active_tab = Some(tab.id);
            self.focus_editor_once = true;
            return;
        }
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let name = path.rsplit('/').find(|s| !s.is_empty()).unwrap_or("untitled").to_string();
        let language = Lang::from_path(Path::new(&path));
        self.tabs.push(EditorTab {
            id,
            path: PathBuf::from(&path),
            name,
            saved: content.clone(),
            content,
            language,
            cursor_line: 1,
            cursor_col: 1,
            remote: Some(RemoteFileRef { session_id, host_label, path }),
            saving: false,
            save_req: None,
            save_snapshot: None,
        });
        self.active_tab = Some(id);
        self.find_query.clear();
        self.replace_query.clear();
        self.focus_editor_once = true;
        self.reset_cursor_once = true;
    }

    pub fn has_remote_tab(&self, session_id: u64, path: &str) -> Option<u64> {
        self.tabs
            .iter()
            .find(|t| t.remote.as_ref().map(|r| r.session_id == session_id && r.path == path).unwrap_or(false))
            .map(|t| t.id)
    }

    pub fn remote_tab_paths(&self, session_id: u64) -> Vec<String> {
        self.tabs
            .iter()
            .filter_map(|t| t.remote.as_ref().filter(|r| r.session_id == session_id).map(|r| r.path.clone()))
            .collect()
    }

    pub fn active_tab(&self) -> Option<&EditorTab> {
        let id = self.active_tab?;
        self.tabs.iter().find(|t| t.id == id)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut EditorTab> {
        let id = self.active_tab?;
        self.tabs.iter_mut().find(|t| t.id == id)
    }

    pub fn close_tab(&mut self, id: u64) {
        let Some(pos) = self.tabs.iter().position(|t| t.id == id) else { return };
        self.tabs.remove(pos);
        if self.active_tab == Some(id) {
            self.active_tab = if self.tabs.is_empty() {
                None
            } else {
                Some(self.tabs[pos.min(self.tabs.len() - 1)].id)
            };
        }
    }

    pub fn save_active(&mut self) -> Result<PathBuf, String> {
        let tab = self.active_tab_mut().ok_or_else(|| "当前没有打开的文件".to_string())?;
        let parent = tab.path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        if !parent.as_os_str().is_empty() && !parent.is_dir() {
            std::fs::create_dir_all(&parent).map_err(|e| format!("无法创建目录：{e}"))?;
        }
        std::fs::write(&tab.path, tab.content.as_bytes()).map_err(|e| format!("保存失败：{e}"))?;
        tab.saved = tab.content.clone();
        Ok(tab.path.clone())
    }

    pub fn save_active_as(&mut self, raw_path: &str) -> Result<PathBuf, String> {
        let raw = raw_path.trim();
        if raw.is_empty() {
            return Err("请填写保存路径".into());
        }
        let mut path = expand_home(raw);
        if path.is_dir() {
            return Err("目标路径是一个文件夹，请填写完整文件名".into());
        }
        if path.extension().is_none() {
            path.set_extension("txt");
        }
        let parent = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
        if !parent.as_os_str().is_empty() && !parent.is_dir() {
            std::fs::create_dir_all(&parent).map_err(|e| format!("无法创建目录：{e}"))?;
        }
        let tab = self.active_tab_mut().ok_or_else(|| "当前没有打开的文件".to_string())?;
        std::fs::write(&path, tab.content.as_bytes()).map_err(|e| format!("保存失败：{e}"))?;
        let canon = path.canonicalize().unwrap_or(path);
        tab.path = canon.clone();
        tab.name = canon.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "untitled".into());
        tab.saved = tab.content.clone();
        tab.language = Lang::from_path(&canon);
        if let Some(dir) = canon.parent() {
            if self.current_dir == dir {
                self.refresh_tree();
            }
        }
        Ok(canon)
    }

    pub fn create_file(&mut self, raw_path: &str) -> Result<PathBuf, String> {
        let raw = raw_path.trim();
        if raw.is_empty() {
            return Err("请填写文件名".into());
        }
        let mut path = expand_home(raw);
        if !path.is_absolute() {
            if self.current_dir.as_os_str().is_empty() {
                return Err("请先打开一个文件夹，或填写完整的绝对路径".into());
            }
            path = self.current_dir.join(path);
        }
        if path.is_dir() {
            return Err("目标路径是一个文件夹，请填写文件名".into());
        }
        if path.exists() {
            return Err("同名文件已存在，请直接打开或更换文件名".into());
        }
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() && !parent.is_dir() {
                std::fs::create_dir_all(parent).map_err(|e| format!("无法创建目录：{e}"))?;
            }
        }
        std::fs::write(&path, b"").map_err(|e| format!("创建文件失败：{e}"))?;
        let canon = path.canonicalize().unwrap_or(path);
        self.refresh_tree();
        self.open_file(&canon)?;
        Ok(canon)
    }

    pub fn count_matches(&self) -> usize {
        let Some(tab) = self.active_tab() else { return 0 };
        let q = self.find_query.as_str();
        if q.is_empty() {
            0
        } else {
            tab.content.matches(q).count()
        }
    }

    pub fn replace_all(&mut self) -> usize {
        let q = self.find_query.clone();
        if q.is_empty() {
            return 0;
        }
        let rep = self.replace_query.clone();
        let Some(tab) = self.active_tab_mut() else { return 0 };
        let count = tab.content.matches(&q).count();
        if count > 0 {
            tab.content = tab.content.replace(&q, &rep);
        }
        count
    }
}

pub fn format_time_short(t: Option<SystemTime>) -> String {
    let Some(t) = t else { return String::new() };
    let dt: chrono::DateTime<chrono::Local> = t.into();
    dt.format("%m-%d %H:%M").to_string()
}

// ------------------------- 语法高亮 -------------------------

fn fmt(font: &FontId, color: Color32) -> TextFormat {
    TextFormat {
        font_id: font.clone(),
        color,
        ..Default::default()
    }
}

pub fn highlight_job(text: &str, lang: Lang, font_size: f32, wrap: bool, wrap_width: f32) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = if wrap { wrap_width } else { f32::INFINITY };
    let font = FontId::monospace(font_size);
    let default_fmt = fmt(&font, Color32::from_rgb(30, 34, 40));
    if lang == Lang::Plain || text.len() > 400_000 {
        job.append(text, 0.0, default_fmt);
        return job;
    }
    if lang == Lang::Markdown {
        return highlight_markdown(text, &font, wrap_width, wrap);
    }
    let keyword_color = Color32::from_rgb(31, 95, 173);
    let type_color = Color32::from_rgb(98, 85, 116);
    let string_color = Color32::from_rgb(46, 125, 91);
    let number_color = Color32::from_rgb(172, 112, 24);
    let comment_color = Color32::from_rgb(116, 126, 136);
    let macro_color = Color32::from_rgb(148, 51, 43);
    let keyword_fmt = fmt(&font, keyword_color);
    let type_fmt = fmt(&font, type_color);
    let string_fmt = fmt(&font, string_color);
    let number_fmt = fmt(&font, number_color);
    let comment_fmt = fmt(&font, comment_color);
    let macro_fmt = fmt(&font, macro_color);

    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut plain_start = 0usize;
    let flush_plain = |job: &mut LayoutJob, from: usize, to: usize| {
        if to > from {
            job.append(&text[from..to], 0.0, default_fmt.clone());
        }
    };
    let line_comment: &[&str] = match lang {
        Lang::Rust | Lang::Js | Lang::Ts | Lang::C | Lang::Cpp | Lang::CSharp | Lang::Java | Lang::Go => &["//"],
        Lang::Python | Lang::Shell | Lang::Toml | Lang::Yaml | Lang::Config => &["#"],
        Lang::Sql => &["--"],
        Lang::Html | Lang::Css => &[],
        _ => &[],
    };
    let hash_rust_attr = matches!(lang, Lang::Rust);
    let block_comment = matches!(lang, Lang::Rust | Lang::Js | Lang::Ts | Lang::C | Lang::Cpp | Lang::CSharp | Lang::Java | Lang::Go | Lang::Css);
    let keywords = lang.keywords();
    let types = lang.types();
    while i < len {
        let c = bytes[i];
        // 块注释
        if block_comment && c == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            flush_plain(&mut job, plain_start, i);
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            job.append(&text[start..i], 0.0, comment_fmt.clone());
            plain_start = i;
            continue;
        }
        // 行注释
        let mut matched_comment = false;
        for marker in line_comment {
            if text[i..].starts_with(marker) {
                // Rust 的 // 行注释；# 在 Rust 中可能是属性，不作为注释
                if *marker == "#" && hash_rust_attr {
                    continue;
                }
                flush_plain(&mut job, plain_start, i);
                let start = i;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
                job.append(&text[start..i], 0.0, comment_fmt.clone());
                plain_start = i;
                matched_comment = true;
                break;
            }
        }
        if matched_comment {
            continue;
        }
        // 字符串
        if c == b'"' || c == b'\'' || (c == b'`' && matches!(lang, Lang::Js | Lang::Ts)) {
            let quote = c;
            let start = i;
            let mut j = i + 1;
            let mut closed = false;
            while j < len {
                let b = bytes[j];
                if b == b'\\' {
                    j += 2;
                    continue;
                }
                if b == quote {
                    j += 1;
                    closed = true;
                    break;
                }
                if b == b'\n' && quote != b'`' {
                    break;
                }
                j += 1;
            }
            // 单引号在 Rust 中可能是生命周期，找不到闭合就不当作字符串
            if closed {
                flush_plain(&mut job, plain_start, start);
                let end = j.min(len);
                job.append(&text[start..end], 0.0, string_fmt.clone());
                i = end;
                plain_start = i;
                continue;
            }
        }
        // 数字
        if c.is_ascii_digit() {
            let prev_ident = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
            if !prev_ident {
                flush_plain(&mut job, plain_start, i);
                let start = i;
                while i < len && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'.' | b'_' | b'x' | b'X')) {
                    i += 1;
                }
                job.append(&text[start..i], 0.0, number_fmt.clone());
                plain_start = i;
                continue;
            }
        }
        // 标识符
        if c.is_ascii_alphabetic() || c == b'_' || c >= 0x80 {
            flush_plain(&mut job, plain_start, i);
            let start = i;
            while i < len {
                let b = bytes[i];
                if b.is_ascii_alphanumeric() || b == b'_' || b >= 0x80 {
                    i += 1;
                } else {
                    break;
                }
            }
            let word = &text[start..i];
            let fmt = if keywords.contains(&word) {
                Some(&keyword_fmt)
            } else if types.contains(&word) {
                Some(&type_fmt)
            } else if i < len && bytes[i] == b'!' {
                Some(&macro_fmt)
            } else if word.chars().next().map(|ch| ch.is_ascii_uppercase()).unwrap_or(false) && lang != Lang::Shell {
                Some(&type_fmt)
            } else {
                None
            };
            match fmt {
                Some(f) => job.append(word, 0.0, f.clone()),
                None => job.append(word, 0.0, default_fmt.clone()),
            }
            plain_start = i;
            continue;
        }
        i += 1;
    }
    flush_plain(&mut job, plain_start, len);
    job
}

fn highlight_markdown(text: &str, font: &FontId, wrap_width: f32, wrap: bool) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = if wrap { wrap_width } else { f32::INFINITY };
    let default_fmt = fmt(font, Color32::from_rgb(30, 34, 40));
    let heading_fmt = fmt(font, Color32::from_rgb(31, 95, 173));
    let code_fmt = fmt(font, Color32::from_rgb(46, 125, 91));
    let quote_fmt = fmt(font, Color32::from_rgb(116, 126, 136));
    let mut in_code = false;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let f = if trimmed.starts_with("```") {
            in_code = !in_code;
            &code_fmt
        } else if in_code {
            &code_fmt
        } else if trimmed.starts_with('#') {
            &heading_fmt
        } else if trimmed.starts_with('>') {
            &quote_fmt
        } else {
            &default_fmt
        };
        job.append(line, 0.0, f.clone());
    }
    job
}