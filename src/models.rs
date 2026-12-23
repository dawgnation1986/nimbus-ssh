use serde::{Deserialize, Serialize};

pub fn now_ts() -> i64 {
    chrono::Local::now().timestamp()
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AuthMethod {
    Password,
    PrivateKey,
}

impl AuthMethod {
    pub fn label(&self) -> &'static str {
        match self {
            AuthMethod::Password => "密码认证",
            AuthMethod::PrivateKey => "密钥认证",
        }
    }
    pub fn short(&self) -> &'static str {
        match self {
            AuthMethod::Password => "密码",
            AuthMethod::PrivateKey => "密钥",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HostProfile {
    pub id: String,
    pub name: String,
    #[serde(default = "default_group")]
    pub group: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    #[serde(default = "default_auth")]
    pub auth: AuthMethod,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub key_path: Option<String>,
    #[serde(default)]
    pub passphrase: Option<String>,
    #[serde(default)]
    pub remember_secret: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub note: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default)]
    pub last_used: Option<i64>,
    #[serde(default)]
    pub created_at: i64,
    /// 跳板机主机 ID（留空表示直连）。支持多级跳板：沿 jump_host_id 递归解析。
    #[serde(default)]
    pub jump_host_id: String,
}

fn default_group() -> String {
    "未分组".into()
}
fn default_auth() -> AuthMethod {
    AuthMethod::Password
}
fn default_color() -> String {
    "blue".into()
}

impl HostProfile {
    pub fn ssh_command(&self) -> String {
        let mut s = format!("ssh {}@{}", self.username, self.host);
        if self.port != 22 {
            s.push_str(&format!(" -p {}", self.port));
        }
        if self.auth == AuthMethod::PrivateKey {
            if let Some(p) = &self.key_path {
                if !p.is_empty() {
                    s.push_str(&format!(" -i {}", p));
                }
            }
        }
        s
    }

    pub fn endpoint(&self) -> String {
        format!("{}@{}:{}", self.username, self.host, self.port)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum TunnelKind {
    Local,
    Dynamic,
    Remote,
}

impl TunnelKind {
    pub fn label(&self) -> &'static str {
        match self {
            TunnelKind::Local => "本地转发",
            TunnelKind::Dynamic => "动态代理",
            TunnelKind::Remote => "远程转发",
        }
    }
    pub fn flag(&self) -> &'static str {
        match self {
            TunnelKind::Local => "-L",
            TunnelKind::Dynamic => "-D",
            TunnelKind::Remote => "-R",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TunnelRule {
    pub id: String,
    pub name: String,
    pub host_id: String,
    pub kind: TunnelKind,
    #[serde(default = "default_bind")]
    pub bind_addr: String,
    pub local_port: u16,
    #[serde(default)]
    pub remote_host: String,
    #[serde(default)]
    pub remote_port: u16,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub auto_start: bool,
}

fn default_bind() -> String {
    "127.0.0.1".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Snippet {
    pub id: String,
    pub title: String,
    pub category: String,
    #[serde(default)]
    pub description: String,
    pub command: String,
    #[serde(default)]
    pub builtin: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Activity {
    pub time: i64,
    pub kind: String,
    pub title: String,
    pub detail: String,
}

#[derive(Clone, Debug, Default)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub cpu: f32,
    pub mem: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    #[serde(default = "default_term_theme")]
    pub term_theme: String,
    #[serde(default = "default_term_font")]
    pub term_font_size: f32,
    #[serde(default = "default_true")]
    pub cursor_blink: bool,
    #[serde(default = "default_user")]
    pub default_user: String,
    #[serde(default = "default_port")]
    pub default_port: u16,
    #[serde(default)]
    pub auto_reconnect: bool,
    #[serde(default = "default_monitor_interval")]
    pub monitor_interval: u64,
    #[serde(default)]
    pub editor_workspace: String,
    #[serde(default = "default_host_sort")]
    pub host_sort: String,
}

fn default_term_theme() -> String {
    "light".into()
}
fn default_term_font() -> f32 {
    14.0
}
fn default_true() -> bool {
    true
}
fn default_user() -> String {
    String::new()
}
fn default_port() -> u16 {
    22
}
fn default_monitor_interval() -> u64 {
    2
}
fn default_host_sort() -> String {
    "recent".into()
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            term_theme: default_term_theme(),
            term_font_size: default_term_font(),
            cursor_blink: true,
            default_user: default_user(),
            default_port: default_port(),
            auto_reconnect: false,
            monitor_interval: default_monitor_interval(),
            editor_workspace: String::new(),
            host_sort: default_host_sort(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppData {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub hosts: Vec<HostProfile>,
    #[serde(default)]
    pub tunnels: Vec<TunnelRule>,
    #[serde(default)]
    pub snippets: Vec<Snippet>,
    #[serde(default)]
    pub settings: Settings,
    #[serde(default)]
    pub activities: Vec<Activity>,
}

fn default_version() -> u32 {
    1
}

impl AppData {
    pub fn host_by_id(&self, id: &str) -> Option<&HostProfile> {
        self.hosts.iter().find(|h| h.id == id)
    }
    pub fn groups(&self) -> Vec<String> {
        let mut groups: Vec<String> = Vec::new();
        for h in &self.hosts {
            if !h.group.is_empty() && !groups.contains(&h.group) {
                groups.push(h.group.clone());
            }
        }
        groups
    }
}

// ---------- 运行时数据 ----------

#[derive(Clone, Debug)]
pub struct RemoteEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub is_symlink: bool,
    pub size: u64,
    pub permissions: String,
    pub modified: Option<i64>,
    pub modified_text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TransferState {
    Running,
    Done,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct TransferItem {
    pub id: u64,
    pub session_id: u64,
    pub name: String,
    pub direction: String,
    pub local_path: String,
    pub remote_path: String,
    pub total: u64,
    pub done: u64,
    pub state: TransferState,
    pub speed_bps: f64,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct DiskPart {
    pub device: String,
    pub mount: String,
    pub fs_type: String,
    pub total: u64,
    pub used: u64,
    pub percent: f32,
}

#[derive(Clone, Debug, Default)]
pub struct NetIf {
    pub name: String,
    pub rx: u64,
    pub tx: u64,
    pub rx_rate: f64,
    pub tx_rate: f64,
}

#[derive(Clone, Debug, Default)]
pub struct MonitorStats {
    pub cpu_percent: f32,
    pub load1: f32,
    pub load5: f32,
    pub load15: f32,
    pub mem_total: u64,
    pub mem_used: u64,
    pub mem_available: u64,
    pub swap_total: u64,
    pub swap_used: u64,
    pub disk_total: u64,
    pub disk_used: u64,
    pub disk_percent: f32,
    pub disk_mount: String,
    pub net_rx: u64,
    pub net_tx: u64,
    pub rx_rate: f64,
    pub tx_rate: f64,
    pub processes: u32,
    pub uptime_secs: u64,
    pub os_name: String,
    pub hostname: String,
    pub kernel: String,
    pub cores: u32,
    pub sampled_at: i64,
    pub disks: Vec<DiskPart>,
    pub nets: Vec<NetIf>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HostKeyStatus {
    Known,
    NewTrusted,
    Mismatch,
}

#[derive(Clone, Debug)]
pub struct HostKeyObservation {
    pub endpoint: String,
    pub fingerprint: String,
    pub algorithm: String,
    pub status: HostKeyStatus,
    pub known_fingerprint: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TunnelState {
    Stopped,
    Connecting,
    Running,
    Error,
}

impl TunnelState {
    pub fn label(&self) -> &'static str {
        match self {
            TunnelState::Stopped => "已停止",
            TunnelState::Connecting => "连接中",
            TunnelState::Running => "运行中",
            TunnelState::Error => "异常",
        }
    }
}

#[derive(Clone, Debug)]
pub struct TunnelRuntime {
    pub state: TunnelState,
    pub active_conns: u32,
    pub total_conns: u64,
    pub bytes_up: u64,
    pub bytes_down: u64,
    pub error: Option<String>,
}

impl Default for TunnelRuntime {
    fn default() -> Self {
        Self {
            state: TunnelState::Stopped,
            active_conns: 0,
            total_conns: 0,
            bytes_up: 0,
            bytes_down: 0,
            error: None,
        }
    }
}

#[derive(Clone, Debug)]
pub enum KeySource {
    App,
    System,
}

#[derive(Clone, Debug)]
pub struct KeyInfo {
    pub name: String,
    pub path: std::path::PathBuf,
    pub algorithm: String,
    pub fingerprint: String,
    pub comment: String,
    pub public_key: Option<String>,
    pub encrypted: bool,
    pub source: KeySource,
    pub modified: Option<i64>,
    pub size: u64,
}