use crate::events::{AppEvent, NoticeKind};
use crate::keys;
use crate::models::*;
use crate::pty::{spawn_local_pty, LocalCmd};
use crate::remote_ops::{DockerState, ServicesState};
use crate::ssh::{self, SftpCmd, SshCmd, SshShared};
use crate::store::{data_dir_from_args, shellexpand_home, Store};
use crate::terminal::TerminalState;
use crate::theme;
use eframe::egui;
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Dashboard,
    Terminal,
    Hosts,
    Sftp,
    Editor,
    Tunnels,
    Snippets,
    Keys,
    Monitor,
    Services,
    Docker,
    Git,
    Settings,
}

impl Page {
    pub const NAV_MAIN: [Page; 5] = [Page::Dashboard, Page::Terminal, Page::Hosts, Page::Sftp, Page::Editor];
    pub const NAV_TOOLS: [Page; 7] = [Page::Tunnels, Page::Snippets, Page::Keys, Page::Services, Page::Docker, Page::Monitor, Page::Git];

    pub fn title(self) -> &'static str {
        match self {
            Page::Dashboard => "工作台",
            Page::Terminal => "终端会话",
            Page::Hosts => "主机资产",
            Page::Sftp => "文件管理",
            Page::Editor => "代码编辑",
            Page::Tunnels => "端口转发",
            Page::Snippets => "代码片段",
            Page::Keys => "密钥管理",
            Page::Monitor => "系统监控",
            Page::Services => "服务管理",
            Page::Docker => "Docker 容器",
            Page::Git => "Git 面板",
            Page::Settings => "设置",
        }
    }
    pub fn subtitle(self) -> &'static str {
        match self {
            Page::Dashboard => "主机、会话与最近操作概览",
            Page::Terminal => "本地 Shell 与远程 SSH 会话",
            Page::Hosts => "多选批量管理、连通性检测与分组筛选",
            Page::Sftp => "浏览、搜索、批量传输与直接编辑远端文件",
            Page::Editor => "本地与远端服务器代码编辑，语法高亮、多标签与查找替换",
            Page::Tunnels => "本地端口转发与 SOCKS5 代理",
            Page::Snippets => "保存并复用常用命令",
            Page::Keys => "生成、导入与管理 SSH 密钥",
            Page::Monitor => "查看远端主机运行状态与进程管理",
            Page::Services => "查看并控制远端 systemd 服务",
            Page::Docker => "查看并控制远端 Docker 容器、镜像、卷与网络",
            Page::Git => "远端仓库状态、差异预览、提交、拉取与推送",
            Page::Settings => "外观、连接默认值与本地数据",
        }
    }
    pub fn icon(self) -> &'static str {
        use egui_phosphor::regular as ph;
        match self {
            Page::Dashboard => ph::SQUARES_FOUR,
            Page::Terminal => ph::TERMINAL_WINDOW,
            Page::Hosts => ph::HARD_DRIVES,
            Page::Sftp => ph::FOLDER_OPEN,
            Page::Editor => ph::CODE_SIMPLE,
            Page::Tunnels => ph::PLUGS_CONNECTED,
            Page::Snippets => ph::CODE,
            Page::Keys => ph::KEY,
            Page::Monitor => ph::ACTIVITY,
            Page::Services => ph::LIST_CHECKS,
            Page::Docker => ph::SHIPPING_CONTAINER,
            Page::Git => ph::GIT_BRANCH,
            Page::Settings => ph::GEAR,
        }
    }
    pub fn from_slug(s: &str) -> Option<Page> {
        match s.trim().to_lowercase().as_str() {
            "dashboard" | "home" => Some(Page::Dashboard),
            "terminal" | "term" => Some(Page::Terminal),
            "hosts" | "host" => Some(Page::Hosts),
            "sftp" | "files" => Some(Page::Sftp),
            "editor" | "code" | "edit" => Some(Page::Editor),
            "tunnels" | "tunnel" => Some(Page::Tunnels),
            "snippets" | "snippet" => Some(Page::Snippets),
            "keys" | "key" => Some(Page::Keys),
            "monitor" | "metrics" => Some(Page::Monitor),
            "services" | "systemd" => Some(Page::Services),
            "docker" | "containers" => Some(Page::Docker),
            "git" => Some(Page::Git),
            "settings" => Some(Page::Settings),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionKind {
    Local,
    Ssh,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SessionStatus {
    Connecting,
    Connected,
    Disconnected,
    Error,
}

pub struct SessionView {
    pub id: u64,
    pub title: String,
    pub subtitle: String,
    pub kind: SessionKind,
    pub status: SessionStatus,
    pub error: Option<String>,
    pub terminal: TerminalState,
    pub local_tx: Option<std::sync::mpsc::Sender<LocalCmd>>,
    pub ssh_tx: Option<tokio::sync::mpsc::UnboundedSender<SshCmd>>,
    pub shared: Option<Arc<SshShared>>,
    pub profile: Option<HostProfile>,
    pub host_name: String,
    pub remote_user: String,
    pub remote_host: String,
    pub remote_port: u16,
    pub latency_ms: Option<u128>,
    pub connected_at: Option<Instant>,
    pub last_size_sent: (u16, u16),
    pub sftp_available: bool,
    pub sftp_error: Option<String>,
    /// 会话原始输出（ANSI 文本），用于导出会话日志，最多保留约 2 MB。
    pub transcript: String,
    /// 本次连接是否曾成功建立（用于实现断线自动重连，避免失败后无限重试）。
    pub was_connected: bool,
    /// 计划自动重连的时间点（由主循环检查并执行）。
    pub auto_reconnect_at: Option<Instant>,
}

impl SessionView {
    pub fn is_ssh(&self) -> bool {
        self.kind == SessionKind::Ssh
    }
    pub fn is_connected(&self) -> bool {
        self.status == SessionStatus::Connected
    }
    pub fn endpoint(&self) -> String {
        if self.kind == SessionKind::Ssh {
            format!("{}@{}:{}", self.remote_user, self.remote_host, self.remote_port)
        } else {
            "本机 Shell".to_string()
        }
    }
    pub fn send_input(&mut self, bytes: &[u8]) {
        if bytes.is_empty() || self.status != SessionStatus::Connected {
            return;
        }
        if let Some(tx) = &self.local_tx {
            let _ = tx.send(LocalCmd::Input(bytes.to_vec()));
        } else if let Some(tx) = &self.ssh_tx {
            let _ = tx.send(SshCmd::Input(bytes.to_vec()));
        }
    }
    pub fn send_resize(&mut self, cols: u16, rows: u16) {
        if self.status != SessionStatus::Connected {
            return;
        }
        if self.last_size_sent == (cols, rows) {
            return;
        }
        self.last_size_sent = (cols, rows);
        if let Some(tx) = &self.local_tx {
            let _ = tx.send(LocalCmd::Resize(cols as u32, rows as u32));
        } else if let Some(tx) = &self.ssh_tx {
            let _ = tx.send(SshCmd::Resize(cols as u32, rows as u32));
        }
    }
    pub fn disconnect(&mut self) {
        if let Some(tx) = &self.local_tx {
            let _ = tx.send(LocalCmd::Disconnect);
        }
        if let Some(tx) = &self.ssh_tx {
            let _ = tx.send(SshCmd::Disconnect);
        }
        self.status = SessionStatus::Disconnected;
        self.sftp_available = false;
        self.was_connected = false;
        self.auto_reconnect_at = None;
    }
}

#[derive(Clone)]
pub struct QuickForm {
    pub host: String,
    pub port: String,
    pub user: String,
    pub auth: AuthMethod,
}

#[derive(Clone)]
pub struct HostFormState {
    pub editing_id: Option<String>,
    pub name: String,
    pub group: String,
    pub host: String,
    pub port: String,
    pub username: String,
    pub auth: AuthMethod,
    pub password: String,
    pub key_path: String,
    pub passphrase: String,
    pub remember_secret: bool,
    pub tags: String,
    pub note: String,
    pub color: String,
    pub jump_host_id: String,
    pub show_password: bool,
    pub show_passphrase: bool,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct TunnelFormState {
    pub editing_id: Option<String>,
    pub name: String,
    pub host_id: String,
    pub kind: TunnelKind,
    pub bind_addr: String,
    pub local_port: String,
    pub remote_host: String,
    pub remote_port: String,
    pub note: String,
    pub auto_start: bool,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct SnippetFormState {
    pub editing_id: Option<String>,
    pub title: String,
    pub category: String,
    pub description: String,
    pub command: String,
    pub builtin: bool,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct KeyGenState {
    pub name: String,
    pub comment: String,
    pub passphrase: String,
    pub algorithm: String,
    pub show_passphrase: bool,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct ImportKeyState {
    pub path: String,
    pub error: Option<String>,
}

#[derive(Clone)]
pub enum CredentialPurpose {
    Connect {
        host: HostProfile,
        is_new: bool,
        switch_page: bool,
    },
    Reconnect {
        session_id: u64,
        host: HostProfile,
    },
    Tunnel {
        tunnel_id: String,
    },
}

#[derive(Clone)]
pub struct CredentialState {
    pub purpose: CredentialPurpose,
    pub secret: String,
    pub show: bool,
    pub remember: bool,
    pub save_host: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    DeleteHost(String),
    DeleteHosts(Vec<String>),
    DeleteTunnel(String),
    DeleteSnippet(String),
    DeleteKey(String),
    ForgetKnownHost(String),
    SftpDelete { path: String, is_dir: bool },
    SftpDeleteMany { items: Vec<(String, bool)> },
    KillProcess { session_id: u64, pid: u32, name: String, signal: String },
    EditorCloseTab(u64),
}

#[derive(Clone)]
pub enum Modal {
    HostForm(HostFormState),
    HostDetail(HostProfile),
    HostBatchGroup {
        ids: Vec<String>,
        group: String,
        error: Option<String>,
    },
    HostBatchTag {
        ids: Vec<String>,
        tag: String,
        error: Option<String>,
    },
    Confirm {
        title: String,
        message: String,
        confirm_label: String,
        danger: bool,
        action: ConfirmAction,
    },
    TunnelForm(TunnelFormState),
    SnippetForm(SnippetFormState),
    GenerateKey(KeyGenState),
    ImportKey(ImportKeyState),
    KeyDetail(KeyInfo),
    Credential(CredentialState),
    SftpMkdir {
        dir: String,
        name: String,
        error: Option<String>,
    },
    SftpRename {
        old_path: String,
        new_name: String,
        error: Option<String>,
    },
    SftpUpload {
        remote_dir: String,
        local_path: String,
        error: Option<String>,
    },
    SftpGoto {
        path: String,
        error: Option<String>,
    },
    ExportSshConfig {
        path: String,
        error: Option<String>,
        ids: Vec<String>,
    },
    Broadcast {
        command: String,
        error: Option<String>,
    },
    EditorPath {
        mode: crate::editor::EditorDialogMode,
        path: String,
        error: Option<String>,
    },
    RemoteGoto {
        path: String,
        error: Option<String>,
    },
    RemoteNewFile {
        dir: String,
        name: String,
        error: Option<String>,
    },
    LogViewer {
        request_id: u64,
        title: String,
        subtitle: String,
        content: Option<String>,
        error: Option<String>,
    },
    ImportSshConfig {
        path: String,
        error: Option<String>,
    },
    ImportConfig {
        path: String,
        error: Option<String>,
    },
    ImportPpk {
        path: String,
        error: Option<String>,
    },
    DeployKey {
        key_name: String,
        public_key: String,
        session_id: Option<u64>,
        error: Option<String>,
    },
    KnownHostsImport {
        path: String,
        error: Option<String>,
    },
    KnownHostsExport {
        path: String,
        error: Option<String>,
    },
    SftpChmod {
        mode: String,
        recursive: bool,
        error: Option<String>,
    },
    SftpUploadDir {
        local_dir: String,
        error: Option<String>,
    },
    SftpArchive {
        name: String,
        error: Option<String>,
    },
    SftpPreview {
        name: String,
        path: String,
        texture: Option<egui::TextureHandle>,
        error: Option<String>,
    },
    DockerExec {
        container_id: String,
        container_name: String,
        command: String,
        error: Option<String>,
    },
    KillPid {
        pid: String,
        signal: String,
        error: Option<String>,
    },
}

#[derive(Default)]
pub struct SftpState {
    pub session_id: Option<u64>,
    pub path: String,
    pub entries: Vec<RemoteEntry>,
    pub selected: Option<String>,
    /// 批量操作勾选的远端路径
    pub checked: Vec<String>,
    pub loading: bool,
    pub loaded_once: bool,
    pub show_hidden: bool,
    pub error: Option<String>,
    pub op_pending: Option<String>,
    // 递归文件名搜索
    pub search_open: bool,
    pub search_query: String,
    pub search_last: String,
    pub search_submitted: bool,
    pub searching: bool,
    pub search_req: u64,
    pub search_results: Vec<RemoteEntry>,
    pub search_truncated: bool,
    pub search_root: String,
    pub search_error: Option<String>,
    pub focus_search_once: bool,
    /// 文件管理右侧是否显示内嵌远端编辑器（否则显示传输队列）
    pub editor_open: bool,
    pub pending_preview: Option<(String, String)>,
}

pub struct MonitorState {
    pub session_id: Option<u64>,
    pub stats: Option<MonitorStats>,
    pub processes: Vec<ProcessInfo>,
    pub processes_loaded: bool,
    pub cpu_history: VecDeque<f32>,
    pub rx_history: VecDeque<f64>,
    pub tx_history: VecDeque<f64>,
    pub prev_net: Option<(u64, u64, Instant)>,
    pub last_poll: Option<Instant>,
    pub inflight: bool,
    pub error: Option<String>,
    pub force_refresh: bool,
    pub prev_nets: HashMap<String, (u64, u64, Instant)>,
    pub proc_search: String,
    pub proc_sort: u8,
    pub alert_cpu: f32,
    pub alert_mem: f32,
    pub alert_disk: f32,
}

impl Default for MonitorState {
    fn default() -> Self {
        Self {
            session_id: None,
            stats: None,
            processes: Vec::new(),
            processes_loaded: false,
            cpu_history: VecDeque::new(),
            rx_history: VecDeque::new(),
            tx_history: VecDeque::new(),
            prev_net: None,
            last_poll: None,
            inflight: false,
            error: None,
            force_refresh: false,
            prev_nets: HashMap::new(),
            proc_search: String::new(),
            proc_sort: 0,
            alert_cpu: 85.0,
            alert_mem: 90.0,
            alert_disk: 90.0,
        }
    }
}

#[derive(Clone)]
pub struct Toast {
    pub id: u64,
    pub message: String,
    pub kind: NoticeKind,
    pub created: Instant,
}

#[derive(Clone, Debug)]
pub enum HostCheckState {
    Checking,
    Ok { latency_ms: u64, at: i64 },
    Failed { error: String, at: i64 },
}

pub struct PaletteState {
    pub open: bool,
    pub query: String,
    pub selected: usize,
    pub focus_requested: bool,
}

impl Default for PaletteState {
    fn default() -> Self {
        Self {
            open: false,
            query: String::new(),
            selected: 0,
            focus_requested: false,
        }
    }
}

pub struct LaunchConfig {
    pub data_dir: Option<String>,
    pub initial_page: Option<Page>,
    pub auto_connect: Option<String>,
    pub local: bool,
    pub demo_shell: bool,
}

pub const DEMO_SHELL: &str = r#"clear; printf '\033[38;2;37;99;235m\033[1m  Nimbus SSH\033[0m  \033[38;2;100;116;139m· 本地终端已就绪\033[0m\n  ────────────────────────────────────────────────────\n\n  \033[38;2;16;185;129m●\033[0m  \033[1mShell\033[0m      %s\n  \033[38;2;16;185;129m●\033[0m  \033[1mSystem\033[0m     %s\n  \033[38;2;16;185;129m●\033[0m  \033[1mTerminal\033[0m   xterm-256color · truecolor\n  \033[38;2;16;185;129m●\033[0m  \033[1mWorkspace\033[0m  %s\n\n  \033[38;2;37;99;235mTip\033[0m  使用 Ctrl+K 打开命令面板，或在左侧进入主机资产 / 文件管理 / 系统监控。\n\n' "$SHELL" "$(uname -sr)" "$HOME""#;

pub const DEMO_SHELL_WINDOWS: &str = r#"Clear-Host; Write-Host ""; Write-Host "  Nimbus SSH" -ForegroundColor Blue -NoNewline; Write-Host "  ·  本地终端已就绪" -ForegroundColor DarkGray; Write-Host "  ----------------------------------------------------" -ForegroundColor DarkGray; Write-Host ""; Write-Host "  Shell      " -ForegroundColor Cyan -NoNewline; Write-Host ("PowerShell " + $PSVersionTable.PSVersion.ToString()); Write-Host "  System     " -ForegroundColor Cyan -NoNewline; Write-Host ([System.Environment]::OSVersion.VersionString); Write-Host "  Terminal   ConPTY · PowerShell" -ForegroundColor Cyan; Write-Host "  Workspace  " -ForegroundColor Cyan -NoNewline; Write-Host (Get-Location).Path; Write-Host ""; Write-Host "  Tip  输入命令后回车执行；Ctrl+K 打开命令面板，或在左侧进入主机资产 / 文件管理 / 系统监控。" -ForegroundColor DarkGray; Write-Host """#;

pub struct App {
    pub ctx: egui::Context,
    pub store: Store,
    pub data: AppData,
    pub rt: tokio::runtime::Runtime,
    pub events_tx: std::sync::mpsc::Sender<AppEvent>,
    pub events_rx: std::sync::mpsc::Receiver<AppEvent>,
    pub page: Page,
    pub sessions: Vec<SessionView>,
    pub active_session: Option<u64>,
    pub next_session_id: u64,
    pub next_transfer_id: u64,
    pub next_toast_id: u64,
    pub sftp: SftpState,
    pub services: ServicesState,
    pub docker: DockerState,
    pub git: crate::pages::git::GitState,
    pub log_req_seq: u64,
    pub editor: crate::editor::EditorState,
    pub transfers: Vec<TransferItem>,
    pub monitor: MonitorState,
    pub tunnel_runtime: HashMap<String, TunnelRuntime>,
    pub tunnel_ctl: HashMap<String, ssh::TunnelCtl>,
    pub keys: Vec<KeyInfo>,
    pub toasts: Vec<Toast>,
    pub modal: Option<Modal>,
    pub palette: PaletteState,
    pub quick: QuickForm,
    pub host_search: String,
    pub host_group_filter: String,
    pub host_batch_mode: bool,
    pub host_selected: BTreeSet<String>,
    pub host_checks: HashMap<String, HostCheckState>,
    pub snippet_search: String,
    pub snippet_category: String,
    pub focus_terminal_once: bool,
    pub term_split: bool,
    pub term_split_dir: u8,
    pub term_secondary: Option<u64>,
    pub term_search_open: bool,
    pub term_search_query: String,
    pub term_search_idx: usize,
    pub demo_shell_once: bool,
    pub last_titlebar_click: Option<Instant>,
    pub known_hosts: BTreeMap<String, String>,
    pub last_seen_page: Option<Page>,
    pub page_enter: Instant,
    pub last_backup: Option<String>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, cfg: LaunchConfig) -> Self {
        let ctx = cc.egui_ctx.clone();
        theme::setup(&ctx);
        let dir = data_dir_from_args(cfg.data_dir.clone());
        let store = Store::new(dir);
        let data = store.load_or_initialize();
        let known_hosts = store.known_hosts();
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()
            .expect("创建 Tokio 运行时失败");
        let quick = QuickForm {
            host: String::new(),
            port: data.settings.default_port.to_string(),
            user: data.settings.default_user.clone(),
            auth: AuthMethod::Password,
        };
        let keys = keys::list_keys(&store.keys_dir);
        let editor = crate::editor::EditorState::new(&data.settings.editor_workspace);
        let mut app = Self {
            ctx,
            store,
            data,
            rt,
            events_tx,
            events_rx,
            page: Page::Dashboard,
            sessions: Vec::new(),
            active_session: None,
            next_session_id: 1,
            next_transfer_id: 1,
            next_toast_id: 1,
            sftp: SftpState::default(),
            services: ServicesState::default(),
            docker: DockerState::default(),
            git: Default::default(),
            log_req_seq: 1,
            editor,
            transfers: Vec::new(),
            monitor: MonitorState::default(),
            tunnel_runtime: HashMap::new(),
            tunnel_ctl: HashMap::new(),
            keys,
            toasts: Vec::new(),
            modal: None,
            palette: PaletteState::default(),
            quick,
            host_search: String::new(),
            host_group_filter: "全部".into(),
            host_batch_mode: false,
            host_selected: BTreeSet::new(),
            host_checks: HashMap::new(),
            snippet_search: String::new(),
            snippet_category: "全部".into(),
            focus_terminal_once: false,
            term_split: false,
            term_split_dir: 0,
            term_secondary: None,
            term_search_open: false,
            term_search_query: String::new(),
            term_search_idx: 0,
            demo_shell_once: false,
            last_titlebar_click: None,
            known_hosts,
            last_seen_page: None,
            page_enter: Instant::now(),
            last_backup: None,
        };

        if cfg.local {
            let script = if cfg.demo_shell { Some(if cfg!(windows) { DEMO_SHELL_WINDOWS } else { DEMO_SHELL }.to_string()) } else { None };
            app.start_local_session(script);
        }
        if let Some(host_id) = &cfg.auto_connect {
            let switch = cfg.initial_page.is_none();
            app.connect_host_by_id(host_id, switch);
        }
        if let Some(p) = cfg.initial_page {
            app.page = p;
            if p == Page::Terminal && app.active_session.is_none() {
                app.active_session = app.sessions.last().map(|s| s.id);
            }
        }
        app
    }

    // ------------------------- 基础工具 -------------------------

    pub fn save(&mut self) {
        if let Err(e) = self.store.save_data(&self.data) {
            self.toast(NoticeKind::Error, format!("保存配置失败：{e}"));
        }
    }

    pub fn toast(&mut self, kind: NoticeKind, msg: impl Into<String>) {
        let message = msg.into();
        self.next_toast_id += 1;
        let id = self.next_toast_id;
        self.toasts.push(Toast { id, message, kind, created: Instant::now() });
        if self.toasts.len() > 5 {
            let overflow = self.toasts.len() - 5;
            self.toasts.drain(0..overflow);
        }
    }

    pub fn copy(&mut self, text: &str, label: &str) {
        self.ctx.copy_text(text.to_string());
        self.toast(NoticeKind::Success, format!("已复制{label}"));
    }

    pub fn add_activity(&mut self, kind: &str, title: &str, detail: &str) {
        self.data.activities.insert(0, Activity {
            time: now_ts(),
            kind: kind.into(),
            title: title.into(),
            detail: detail.into(),
        });
        self.data.activities.truncate(40);
    }

    pub fn navigate(&mut self, page: Page) {
        self.page = page;
        match page {
            Page::Terminal => {
                if self.active_session.is_none() {
                    self.active_session = self.sessions.last().map(|s| s.id);
                }
                self.focus_terminal_once = true;
            }
            Page::Keys => self.refresh_keys(),
            Page::Editor => {
                if self.editor.scope == crate::editor::EditorScope::Remote {
                    self.editor.remote_need_load = true;
                } else {
                    self.editor.refresh_tree();
                }
            }
            Page::Services => {
                self.services.error = None;
                self.services.loaded = false;
                self.services.loading = false;
            }
            Page::Docker => {
                self.docker.error = None;
                self.docker.loaded = false;
                self.docker.loading = false;
            }
            _ => {}
        }
    }

    pub fn refresh_keys(&mut self) {
        self.keys = keys::list_keys(&self.store.keys_dir);
    }

    pub fn active_connected_ssh(&self) -> Option<u64> {
        self.sessions
            .iter()
            .find(|s| Some(s.id) == self.active_session && s.is_ssh() && s.is_connected())
            .or_else(|| self.sessions.iter().find(|s| s.is_ssh() && s.is_connected()))
            .map(|s| s.id)
    }

    pub fn connected_ssh_ids(&self) -> Vec<u64> {
        self.sessions
            .iter()
            .filter(|s| s.is_ssh() && s.is_connected())
            .map(|s| s.id)
            .collect()
    }

    // ------------------------- 本地终端 -------------------------

    pub fn start_local_session(&mut self, demo_script: Option<String>) {
        let id = self.next_session_id;
        self.next_session_id += 1;
        let os_label = if cfg!(windows) { "Windows Shell" } else { "本机 Shell" };
        let mut session = SessionView {
            id,
            title: "本地终端".into(),
            subtitle: format!("{} · 本地伪终端", os_label),
            kind: SessionKind::Local,
            status: SessionStatus::Connecting,
            error: None,
            terminal: TerminalState::new(28, 118),
            local_tx: None,
            ssh_tx: None,
            shared: None,
            profile: None,
            host_name: "本地终端".into(),
            remote_user: String::new(),
            remote_host: "localhost".into(),
            remote_port: 0,
            latency_ms: None,
            connected_at: None,
            last_size_sent: (118, 28),
            sftp_available: false,
            sftp_error: None,
            transcript: String::new(),
            was_connected: false,
            auto_reconnect_at: None,
        };
        match spawn_local_pty(id, 28, 118, self.events_tx.clone(), self.ctx.clone()) {
            Ok(tx) => {
                session.status = SessionStatus::Connected;
                session.connected_at = Some(Instant::now());
                session.local_tx = Some(tx);
                if let Some(script) = demo_script {
                    let mut bytes = script.into_bytes();
                    bytes.push(b'\n');
                    session.send_input(&bytes);
                }
            }
            Err(e) => {
                session.status = SessionStatus::Error;
                session.error = Some(e.clone());
                self.toast(NoticeKind::Error, e);
            }
        }
        self.sessions.push(session);
        self.active_session = Some(id);
        self.page = Page::Terminal;
        self.focus_terminal_once = true;
    }

    // ------------------------- SSH 连接 -------------------------

    pub fn secret_required(host: &HostProfile) -> bool {
        match host.auth {
            AuthMethod::Password => host.password.as_deref().unwrap_or("").is_empty(),
            AuthMethod::PrivateKey => {
                if !host.passphrase.as_deref().unwrap_or("").is_empty() {
                    return false;
                }
                let raw = host.key_path.as_deref().unwrap_or("");
                if raw.trim().is_empty() {
                    return false;
                }
                let path = shellexpand_home(raw);
                match std::fs::read_to_string(path) {
                    Ok(text) => {
                        text.contains("ENCRYPTED")
                            || matches!(ssh_key::PrivateKey::from_openssh(&text), Err(ssh_key::Error::Encrypted))
                    }
                    Err(_) => false,
                }
            }
        }
    }

    pub fn connect_host_by_id(&mut self, host_id: &str, switch_page: bool) {
        let Some(host) = self.data.host_by_id(host_id).cloned() else {
            self.toast(NoticeKind::Error, format!("找不到主机：{host_id}"));
            return;
        };
        self.connect_profile(host, None, false, switch_page);
    }

    /// 该主机是否已有连接中 / 已连接的会话。
    pub fn host_has_active_session(&self, host_id: &str) -> bool {
        self.sessions.iter().any(|s| {
            s.profile.as_ref().map(|p| p.id.as_str()) == Some(host_id)
                && matches!(s.status, SessionStatus::Connecting | SessionStatus::Connected)
        })
    }

    /// 对单台主机执行真实 TCP 连通性探测（后台线程，不阻塞界面）。
    pub fn check_host(&mut self, host_id: &str) {
        let Some(host) = self.data.host_by_id(host_id).cloned() else { return };
        self.host_checks.insert(host_id.to_string(), HostCheckState::Checking);
        let tx = self.events_tx.clone();
        let ctx = self.ctx.clone();
        let id = host_id.to_string();
        let addr = host.host.trim().to_string();
        let port = host.port;
        std::thread::spawn(move || {
            let result = probe_tcp(&addr, port, Duration::from_millis(2500));
            let _ = tx.send(AppEvent::HostCheckDone { host_id: id, result });
            ctx.request_repaint();
        });
    }

    pub fn batch_check_hosts(&mut self, ids: &[String]) {
        let mut started = 0usize;
        for id in ids {
            if !self.data.hosts.iter().any(|h| &h.id == id) {
                continue;
            }
            if matches!(self.host_checks.get(id), Some(HostCheckState::Checking)) {
                continue;
            }
            self.check_host(id);
            started += 1;
        }
        if started > 0 {
            self.toast(NoticeKind::Info, format!("正在检测 {started} 台主机的 TCP 连通性…"));
        } else if !ids.is_empty() {
            self.toast(NoticeKind::Info, "所选主机正在检测中，请稍候");
        }
    }

    /// 批量连接：仅对已保存可用凭据（密码或未加密私钥）且当前无活动会话的主机发起连接。
    pub fn batch_connect_hosts(&mut self, ids: &[String]) {
        if ids.is_empty() {
            return;
        }
        let mut started = 0usize;
        let mut skipped_cred = 0usize;
        let mut skipped_active = 0usize;
        for id in ids {
            let Some(host) = self.data.host_by_id(id).cloned() else { continue };
            if self.host_has_active_session(&host.id) {
                skipped_active += 1;
                continue;
            }
            let secret = match host.auth {
                AuthMethod::Password => match host.password.as_deref().filter(|p| !p.is_empty()) {
                    Some(p) => Some(p.to_string()),
                    None => {
                        skipped_cred += 1;
                        continue;
                    }
                },
                AuthMethod::PrivateKey => {
                    let has_key = host.key_path.as_deref().map(|p| !p.trim().is_empty()).unwrap_or(false);
                    if !has_key || Self::secret_required(&host) {
                        skipped_cred += 1;
                        continue;
                    }
                    host.passphrase.clone().filter(|p| !p.is_empty())
                }
            };
            self.start_ssh_session(host, secret, false);
            started += 1;
        }
        if started > 0 {
            self.page = Page::Terminal;
            self.focus_terminal_once = true;
            self.host_selected.clear();
            self.host_batch_mode = false;
            let mut extra = String::new();
            if skipped_active > 0 {
                extra.push_str(&format!("，{skipped_active} 台已有活动会话已跳过"));
            }
            if skipped_cred > 0 {
                extra.push_str(&format!("，{skipped_cred} 台缺少已保存凭据已跳过"));
            }
            self.toast(NoticeKind::Success, format!("已发起 {started} 台主机的连接{extra}"));
        } else {
            let mut why = Vec::new();
            if skipped_active > 0 {
                why.push(format!("{skipped_active} 台已有活动会话"));
            }
            if skipped_cred > 0 {
                why.push(format!("{skipped_cred} 台未保存可用凭据（密码或未加密私钥）"));
            }
            let detail = if why.is_empty() { "请检查所选主机是否仍然存在".to_string() } else { why.join("，") };
            self.toast(NoticeKind::Info, format!("未发起连接：{detail}。缺少凭据的主机请单独点击连接并保存凭据"));
        }
    }

    fn clone_host_record(&mut self, id: &str) -> Option<(String, String)> {
        let orig = self.data.host_by_id(id).cloned()?;
        let mut name = format!("{} 副本", orig.name);
        let mut n = 2usize;
        while self.data.hosts.iter().any(|h| h.name == name) {
            name = format!("{} 副本 {}", orig.name, n);
            n += 1;
        }
        let now = now_ts();
        let mut k = self.data.hosts.len() + 1;
        let mut new_id = format!("host-{now}-{k}");
        while self.data.hosts.iter().any(|h| h.id == new_id) {
            k += 1;
            new_id = format!("host-{now}-{k}");
        }
        let mut copy = orig.clone();
        copy.id = new_id;
        copy.name = name.clone();
        copy.created_at = now;
        copy.last_used = None;
        let orig_name = orig.name.clone();
        self.data.hosts.push(copy);
        Some((orig_name, name))
    }

    pub fn clone_host_by_id(&mut self, id: &str) -> Option<String> {
        let (orig, name) = self.clone_host_record(id)?;
        let ep = self.data.hosts.last().map(|h| h.endpoint()).unwrap_or_default();
        self.add_activity("host", "克隆主机", &format!("{orig} -> {name} · {ep}"));
        self.save();
        self.toast(NoticeKind::Success, format!("已克隆为「{name}」"));
        Some(name)
    }

    pub fn clone_hosts(&mut self, ids: &[String]) -> usize {
        let mut cloned = 0usize;
        let mut names = Vec::new();
        for id in ids {
            if let Some((_, name)) = self.clone_host_record(id) {
                cloned += 1;
                names.push(name);
            }
        }
        if cloned > 0 {
            let preview = names.iter().take(3).cloned().collect::<Vec<_>>().join("、");
            let suffix = if names.len() > 3 { " 等" } else { "" };
            self.add_activity("host", "批量克隆主机", &format!("{cloned} 台：{preview}{suffix}"));
            self.save();
            self.toast(NoticeKind::Success, format!("已克隆 {cloned} 台主机"));
        }
        cloned
    }

    pub fn connect_profile(
        &mut self,
        mut host: HostProfile,
        override_secret: Option<String>,
        is_new: bool,
        switch_page: bool,
    ) {
        if host.host.trim().is_empty() || host.username.trim().is_empty() {
            self.toast(NoticeKind::Error, "请填写完整的主机地址与用户名");
            return;
        }
        if override_secret.is_none() && Self::secret_required(&host) {
            let auth_label = match host.auth {
                AuthMethod::Password => "密码",
                AuthMethod::PrivateKey => "私钥口令",
            };
            self.modal = Some(Modal::Credential(CredentialState {
                purpose: CredentialPurpose::Connect { host, is_new, switch_page },
                secret: String::new(),
                show: false,
                remember: true,
                save_host: is_new,
                error: None,
            }));
            let _ = auth_label;
            return;
        }
        if is_new {
            if host.id.trim().is_empty() {
                host.id = format!("host-{}-{}", now_ts(), self.next_session_id);
            }
            host.created_at = now_ts();
            if !self.data.hosts.iter().any(|h| h.id == host.id) {
                self.data.hosts.push(host.clone());
                self.add_activity("host", "新增主机", &format!("{} · {}", host.name, host.endpoint()));
                self.save();
            }
        }
        let secret = override_secret.or_else(|| match host.auth {
            AuthMethod::Password => host.password.clone(),
            AuthMethod::PrivateKey => host.passphrase.clone(),
        });
        self.start_ssh_session(host, secret, switch_page);
    }

    /// 沿 jump_host_id 递归解析跳板链，返回从最近本机到最靠近目标主机的顺序。
    pub fn jump_chain_for(&self, host: &HostProfile) -> Result<Vec<HostProfile>, String> {
        let mut chain: Vec<HostProfile> = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        if !host.id.is_empty() {
            seen.insert(host.id.clone());
        }
        let mut cur = host.jump_host_id.trim().to_string();
        while !cur.is_empty() {
            if !seen.insert(cur.clone()) {
                return Err(format!("跳板机配置存在循环引用（{}），请检查主机「{}」的跳板设置", cur, host.name));
            }
            let Some(j) = self.data.host_by_id(&cur).cloned() else {
                return Err(format!("主机「{}」配置的跳板机已不存在，请重新编辑该主机的跳板设置", host.name));
            };
            if Self::secret_required(&j) {
                let saved = match j.auth {
                    AuthMethod::Password => j.password.as_ref().map(|v| !v.is_empty()).unwrap_or(false),
                    AuthMethod::PrivateKey => j.passphrase.as_ref().map(|v| !v.is_empty()).unwrap_or(false),
                };
                if !saved {
                    return Err(format!("跳板机「{}」的登录凭据未保存，无法自动通过它建立连接。请先连接一次并勾选保存凭据，或编辑跳板机保存密码/私钥口令。", j.name));
                }
            }
            chain.push(j.clone());
            cur = j.jump_host_id.trim().to_string();
        }
        chain.reverse();
        Ok(chain)
    }

    pub fn start_ssh_session(&mut self, host: HostProfile, secret: Option<String>, switch_page: bool) {
        let jump_chain = match self.jump_chain_for(&host) {
            Ok(c) => c,
            Err(e) => {
                self.toast(NoticeKind::Error, e);
                return;
            }
        };
        let id = self.next_session_id;
        self.next_session_id += 1;
        let profile = host.clone();
        let (cols, rows) = (118u32, 28u32);
        let (tx, shared) = ssh::spawn_ssh_session(
            self.rt.handle(),
            id,
            host.clone(),
            jump_chain,
            secret,
            self.store.known_hosts_file.clone(),
            cols,
            rows,
            self.events_tx.clone(),
            self.ctx.clone(),
        );
        let session = SessionView {
            id,
            title: host.name.clone(),
            subtitle: host.endpoint(),
            kind: SessionKind::Ssh,
            status: SessionStatus::Connecting,
            error: None,
            terminal: TerminalState::new(rows as u16, cols as u16),
            local_tx: None,
            ssh_tx: Some(tx),
            shared: Some(shared),
            profile: Some(profile),
            host_name: host.name.clone(),
            remote_user: host.username.clone(),
            remote_host: host.host.clone(),
            remote_port: host.port,
            latency_ms: None,
            connected_at: None,
            last_size_sent: (cols as u16, rows as u16),
            sftp_available: false,
            sftp_error: None,
            transcript: String::new(),
            was_connected: false,
            auto_reconnect_at: None,
        };
        self.sessions.push(session);
        self.active_session = Some(id);
        if switch_page {
            self.page = Page::Terminal;
        }
    }

    pub fn restart_ssh_session(&mut self, session_id: u64, host: HostProfile, secret: Option<String>) {
        let jump_chain = match self.jump_chain_for(&host) {
            Ok(c) => c,
            Err(e) => {
                if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session_id) {
                    s.status = SessionStatus::Error;
                    s.error = Some(e.clone());
                }
                self.toast(NoticeKind::Error, e);
                return;
            }
        };
        let (cols, rows) = (118u32, 28u32);
        let (tx, shared) = ssh::spawn_ssh_session(
            self.rt.handle(),
            session_id,
            host.clone(),
            jump_chain,
            secret,
            self.store.known_hosts_file.clone(),
            cols,
            rows,
            self.events_tx.clone(),
            self.ctx.clone(),
        );
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session_id) {
            s.title = host.name.clone();
            s.subtitle = host.endpoint();
            s.kind = SessionKind::Ssh;
            s.status = SessionStatus::Connecting;
            s.error = None;
            s.terminal = TerminalState::new(rows as u16, cols as u16);
            s.local_tx = None;
            s.ssh_tx = Some(tx);
            s.shared = Some(shared);
            s.profile = Some(host.clone());
            s.host_name = host.name.clone();
            s.remote_user = host.username.clone();
            s.remote_host = host.host.clone();
            s.remote_port = host.port;
            s.latency_ms = None;
            s.connected_at = None;
            s.last_size_sent = (cols as u16, rows as u16);
            s.sftp_available = false;
            s.sftp_error = None;
            s.transcript.clear();
            s.was_connected = false;
            s.auto_reconnect_at = None;
        } else {
            return;
        }
        self.active_session = Some(session_id);
        self.focus_terminal_once = true;
        if self.sftp.session_id == Some(session_id) {
            self.sftp.loaded_once = false;
            self.sftp.entries.clear();
            self.sftp.loading = false;
            self.sftp.error = None;
            self.sftp.op_pending = None;
        }
        if self.monitor.session_id == Some(session_id) {
            self.monitor.stats = None;
            self.monitor.inflight = false;
            self.monitor.error = None;
        }
    }

    pub fn reconnect_session(&mut self, session_id: u64) {
        let Some(session) = self.sessions.iter().find(|s| s.id == session_id) else { return };
        if session.kind == SessionKind::Local {
            let demo = self.demo_shell_once;
            // 关闭旧会话，重建本地终端
            if let Some(tx) = &session.local_tx {
                let _ = tx.send(LocalCmd::Disconnect);
            }
            let os_label = if cfg!(windows) { "Windows Shell" } else { "本机 Shell" };
            match spawn_local_pty(session_id, 28, 118, self.events_tx.clone(), self.ctx.clone()) {
                Ok(tx) => {
                    if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session_id) {
                        s.terminal = TerminalState::new(28, 118);
                        s.status = SessionStatus::Connected;
                        s.error = None;
                        s.local_tx = Some(tx);
                        s.connected_at = Some(Instant::now());
                        s.last_size_sent = (118, 28);
                        s.title = "本地终端".into();
                        s.subtitle = format!("{} · 本地伪终端", os_label);
                    }
                    self.active_session = Some(session_id);
                    self.focus_terminal_once = true;
                    let _ = demo;
                }
                Err(e) => self.toast(NoticeKind::Error, e),
            }
            return;
        }
        let Some(profile) = session.profile.clone() else {
            self.toast(NoticeKind::Error, "缺少该会话的主机配置，请重新从主机资产发起连接");
            return;
        };
        if Self::secret_required(&profile) {
            self.modal = Some(Modal::Credential(CredentialState {
                purpose: CredentialPurpose::Reconnect { session_id, host: profile },
                secret: String::new(),
                show: false,
                remember: true,
                save_host: false,
                error: None,
            }));
            return;
        }
        let secret = match profile.auth {
            AuthMethod::Password => profile.password.clone(),
            AuthMethod::PrivateKey => profile.passphrase.clone(),
        };
        self.restart_ssh_session(session_id, profile, secret);
    }

    pub fn close_session(&mut self, id: u64) {
        if let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) {
            s.disconnect();
        }
        if self.active_session == Some(id) {
            self.active_session = self
                .sessions
                .iter()
                .rev()
                .find(|s| s.id != id)
                .map(|s| s.id);
        }
        self.sessions.retain(|s| s.id != id);
        if self.sftp.session_id == Some(id) {
            self.sftp = SftpState::default();
        }
        if self.monitor.session_id == Some(id) {
            self.monitor = MonitorState::default();
        }
    }

    pub fn send_to_active_terminal(&mut self, text: &str) -> bool {
        let Some(id) = self.active_session else {
            self.toast(NoticeKind::Error, "当前没有可用的活动会话");
            return false;
        };
        let Some(session) = self.sessions.iter_mut().find(|s| s.id == id) else {
            self.toast(NoticeKind::Error, "当前没有可用的活动会话");
            return false;
        };
        if !session.is_connected() {
            self.toast(NoticeKind::Error, "当前会话未连接，无法发送命令");
            return false;
        }
        let mut payload = text.to_string();
        payload = payload
            .replace("{{host}}", &session.remote_host.clone())
            .replace("{{user}}", &session.remote_user.clone())
            .replace("{{port}}", &session.remote_port.to_string())
            .replace("{{name}}", &session.host_name.clone());
        if !payload.ends_with('\n') {
            payload.push('\n');
        }
        session.send_input(payload.replace('\n', "\r").as_bytes());
        self.focus_terminal_once = true;
        true
    }

    /// 广播命令到所有已连接的会话（SSH 与本地终端），返回成功发送的会话数。
    pub fn broadcast_command(&mut self, text: &str) -> Result<usize, String> {
        let raw = text.trim_end();
        if raw.trim().is_empty() {
            return Err("请输入要广播的命令".into());
        }
        let targets: Vec<u64> = self.sessions.iter().filter(|s| s.is_connected()).map(|s| s.id).collect();
        if targets.is_empty() {
            return Err("当前没有已连接的会话，请先连接主机或打开本地终端".into());
        }
        let mut sent = 0usize;
        for id in targets {
            let Some(session) = self.sessions.iter_mut().find(|s| s.id == id) else { continue };
            if !session.is_connected() {
                continue;
            }
            let mut payload = raw
                .to_string()
                .replace("{{host}}", &session.remote_host)
                .replace("{{user}}", &session.remote_user)
                .replace("{{port}}", &session.remote_port.to_string())
                .replace("{{name}}", &session.host_name);
            if !payload.ends_with('\n') {
                payload.push('\n');
            }
            session.send_input(payload.replace('\n', "\r").as_bytes());
            sent += 1;
        }
        if sent > 0 {
            self.focus_terminal_once = true;
            self.add_activity("terminal", "广播命令", &format!("已发送到 {sent} 个已连接会话"));
            self.save();
        }
        Ok(sent)
    }

    /// 当前活动会话的已连接会话总数。
    pub fn connected_session_count(&self) -> usize {
        self.sessions.iter().filter(|s| s.is_connected()).count()
    }

    /// 导出当前活动会话的输出日志（去除 ANSI 转义）到 downloads/ 目录。
    pub fn export_active_session_log(&mut self) -> bool {
        let Some(id) = self.active_session else {
            self.toast(NoticeKind::Info, "当前没有可导出的终端会话");
            return false;
        };
        let Some(session) = self.sessions.iter().find(|s| s.id == id) else {
            self.toast(NoticeKind::Info, "当前没有可导出的终端会话");
            return false;
        };
        let clean = crate::terminal::strip_ansi(&session.transcript);
        if clean.trim().is_empty() {
            self.toast(NoticeKind::Info, "当前会话还没有可导出的输出");
            return false;
        }
        let safe_name: String = session
            .title
            .chars()
            .map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
            .collect();
        let safe_name = if safe_name.is_empty() { "session".to_string() } else { safe_name };
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        if let Err(e) = std::fs::create_dir_all(&self.store.downloads_dir) {
            self.toast(NoticeKind::Error, format!("无法创建下载目录：{e}"));
            return false;
        }
        let path = self.store.downloads_dir.join(format!("session-{safe_name}-{stamp}.log"));
        let now_text = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let header = format!(
            "Nimbus SSH 会话日志\n会话：{}\n地址：{}\n导出时间：{}\n{}\n\n",
            session.title,
            session.endpoint(),
            now_text,
            "-".repeat(48)
        );
        match std::fs::write(&path, format!("{header}{clean}\n")) {
            Ok(()) => {
                let disp = path.to_string_lossy().to_string();
                self.add_activity("terminal", "导出会话日志", &disp);
                self.save();
                self.toast(NoticeKind::Success, format!("日志已导出：{disp}"));
                true
            }
            Err(e) => {
                self.toast(NoticeKind::Error, format!("导出日志失败：{e}"));
                false
            }
        }
    }

    /// 在系统文件管理器中打开 SFTP 下载目录。
    pub fn open_downloads_dir(&mut self) {
        let dir = self.store.downloads_dir.clone();
        if let Err(e) = std::fs::create_dir_all(&dir) {
            self.toast(NoticeKind::Error, format!("无法创建下载目录：{e}"));
            return;
        }
        let disp = dir.to_string_lossy().to_string();
        #[cfg(target_os = "windows")]
        let spawned = std::process::Command::new("explorer").arg(&dir).spawn();
        #[cfg(target_os = "macos")]
        let spawned = std::process::Command::new("open").arg(&dir).spawn();
        #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
        let spawned = std::process::Command::new("xdg-open").arg(&dir).spawn();
        match spawned {
            Ok(_) => self.toast(NoticeKind::Info, format!("已打开下载目录：{disp}")),
            Err(e) => self.toast(NoticeKind::Error, format!("无法调用系统文件管理器：{e}（下载目录：{disp}）")),
        }
    }

    /// 快捷键 Ctrl+Tab / Ctrl+Shift+Tab 在所有会话之间循环切换。
    pub fn cycle_session(&mut self, forward: bool) {
        if self.sessions.len() < 2 {
            return;
        }
        let current = self.active_session.and_then(|id| self.sessions.iter().position(|s| s.id == id)).unwrap_or(0);
        let n = self.sessions.len();
        let next = if forward { (current + 1) % n } else { (current + n - 1) % n };
        let id = self.sessions[next].id;
        self.active_session = Some(id);
        self.focus_terminal_once = true;
        if self.page != Page::Terminal {
            self.navigate(Page::Terminal);
        }
    }

    /// 快捷键调整终端字号（delta = 0 时重置为默认 14px）。
    pub fn adjust_term_font(&mut self, delta: f32) {
        let old = self.data.settings.term_font_size;
        let target = if delta == 0.0 { 14.0 } else { (old + delta).clamp(11.0, 24.0) };
        if (target - old).abs() > 0.01 {
            self.data.settings.term_font_size = target;
            self.save();
            self.toast(NoticeKind::Info, format!("终端字号：{:.0} px", target));
        } else if delta == 0.0 && (old - 14.0).abs() > 0.01 {
            self.data.settings.term_font_size = 14.0;
            self.save();
        }
    }

    /// 执行到期的自动重连计划。仅在会话曾成功连接且意外断开后触发一次。
    fn process_auto_reconnect(&mut self) {
        let now = Instant::now();
        let due: Vec<u64> = self
            .sessions
            .iter()
            .filter(|s| s.auto_reconnect_at.map(|t| t <= now).unwrap_or(false))
            .map(|s| s.id)
            .collect();
        for id in due {
            let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) else { continue };
            s.auto_reconnect_at = None;
            if !self.data.settings.auto_reconnect || s.is_connected() || s.status == SessionStatus::Connecting {
                continue;
            }
            let Some(profile) = s.profile.clone() else { continue };
            let title = s.title.clone();
            if Self::secret_required(&profile) {
                self.toast(NoticeKind::Info, format!("无法自动重连「{title}」：凭据未保存，请手动重连并输入凭据"));
                continue;
            }
            let secret = match profile.auth {
                AuthMethod::Password => profile.password.clone(),
                AuthMethod::PrivateKey => profile.passphrase.clone(),
            };
            self.toast(NoticeKind::Info, format!("正在自动重连「{title}」…"));
            self.add_activity("connect", "自动重连", &format!("{title} · {}", profile.endpoint()));
            self.restart_ssh_session(id, profile, secret);
        }
    }

    pub fn paste_to_active(&mut self) {
        match arboard::Clipboard::new().and_then(|mut c| c.get_text()) {
            Ok(text) => {
                let normalized = text.replace("\r\n", "\r").replace('\n', "\r");
                if let Some(id) = self.active_session {
                    if let Some(s) = self.sessions.iter_mut().find(|s| s.id == id) {
                        s.send_input(normalized.as_bytes());
                    }
                }
            }
            Err(e) => self.toast(NoticeKind::Error, format!("读取剪贴板失败：{e}")),
        }
    }

    // ------------------------- SFTP -------------------------

    pub fn sync_sftp(&mut self) {
        let current_valid = self.sftp.session_id.and_then(|id| {
            self.sessions
                .iter()
                .find(|s| s.id == id && s.is_ssh() && s.is_connected() && s.sftp_available)
        });
        if current_valid.is_none() {
            let candidate = self
                .active_session
                .and_then(|id| self.sessions.iter().find(|s| s.id == id && s.is_ssh() && s.is_connected() && s.sftp_available))
                .or_else(|| self.sessions.iter().rev().find(|s| s.is_ssh() && s.is_connected() && s.sftp_available));
            if let Some(s) = candidate {
                if self.sftp.session_id != Some(s.id) {
                    self.sftp = SftpState {
                        session_id: Some(s.id),
                        path: "~".into(),
                        ..Default::default()
                    };
                }
            } else {
                // 保持已选但未就绪的会话，若已断开则清除
                if let Some(id) = self.sftp.session_id {
                    let alive = self.sessions.iter().any(|s| s.id == id && s.is_ssh() && s.is_connected());
                    if !alive {
                        self.sftp.session_id = None;
                        self.sftp.entries.clear();
                        self.sftp.loaded_once = false;
                        self.sftp.loading = false;
                        self.sftp.op_pending = None;
                    }
                }
            }
        }
        if let Some(id) = self.sftp.session_id {
            let ready = self
                .sessions
                .iter()
                .find(|s| s.id == id)
                .map(|s| s.is_connected() && s.sftp_available)
                .unwrap_or(false);
            if ready && !self.sftp.loaded_once && !self.sftp.loading {
                self.sftp.loaded_once = true;
                self.sftp_list("~");
            }
        }
    }

    pub fn sftp_send(&self, session_id: u64, cmd: SftpCmd) -> bool {
        let Some(session) = self.sessions.iter().find(|s| s.id == session_id) else { return false };
        let Some(shared) = &session.shared else { return false };
        let Some(tx) = shared.sftp_sender() else { return false };
        tx.send(cmd).is_ok()
    }

    pub fn sftp_list(&mut self, path: &str) {
        let Some(id) = self.sftp.session_id else { return };
        let target = if path == "__PARENT__" {
            ssh::parent_of_remote(&self.sftp.path)
        } else {
            path.to_string()
        };
        let path_changed = target != self.sftp.path;
        if path_changed && self.sftp.search_submitted {
            self.sftp_close_search();
        }
        if self.sftp.search_submitted && path != "__PARENT__" && path_changed {
            self.sftp_close_search();
        }
        self.sftp.loading = true;
        self.sftp.error = None;
        if !self.sftp_send(id, SftpCmd::List(target.clone())) {
            self.sftp.loading = false;
            self.sftp.error = Some("SFTP 通道尚未就绪，请稍后重试".into());
        }
    }

    pub fn sftp_refresh_current(&mut self) {
        let path = if self.sftp.path.is_empty() { "~".to_string() } else { self.sftp.path.clone() };
        self.sftp_list(&path);
    }

    pub fn sftp_close_search(&mut self) {
        self.sftp.search_open = false;
        self.sftp.search_submitted = false;
        self.sftp.searching = false;
        self.sftp.search_results.clear();
        self.sftp.search_error = None;
        self.sftp.search_truncated = false;
        self.sftp.focus_search_once = false;
        self.sftp.search_req = self.sftp.search_req.wrapping_add(1);
    }

    pub fn sftp_start_search(&mut self) {
        let Some(id) = self.sftp.session_id else { return };
        let q = self.sftp.search_query.trim().to_string();
        if q.is_empty() {
            self.sftp.search_open = true;
            self.sftp.search_submitted = true;
            self.sftp.searching = false;
            self.sftp.search_results.clear();
            self.sftp.search_error = Some("请输入要搜索的文件名关键字".into());
            return;
        }
        self.sftp.search_req = self.sftp.search_req.wrapping_add(1);
        let req = self.sftp.search_req;
        self.sftp.search_submitted = true;
        self.sftp.searching = true;
        self.sftp.search_error = None;
        self.sftp.search_results.clear();
        self.sftp.search_truncated = false;
        self.sftp.search_root = self.sftp.path.clone();
        self.sftp.search_last = q.clone();
        let root = self.sftp.path.clone();
        if !self.sftp_send(id, SftpCmd::Search { request_id: req, root, query: q }) {
            self.sftp.searching = false;
            self.sftp.search_error = Some("SFTP 通道尚未就绪，请稍后重试".into());
        }
    }

    // ------------------------- 端口转发 -------------------------

    pub fn tunnel_runtime(&self, id: &str) -> TunnelRuntime {
        self.tunnel_runtime.get(id).cloned().unwrap_or_default()
    }

    pub fn toggle_tunnel(&mut self, tunnel_id: &str) {
        let Some(rule) = self.data.tunnels.iter().find(|t| t.id == tunnel_id).cloned() else { return };
        let rt = self.tunnel_runtime(tunnel_id);
        if matches!(rt.state, TunnelState::Running | TunnelState::Connecting) || self.tunnel_ctl.contains_key(tunnel_id) {
            self.stop_tunnel(tunnel_id);
            return;
        }
        let Some(host) = self.data.host_by_id(&rule.host_id).cloned() else {
            self.toast(NoticeKind::Error, "该隧道关联的主机已不存在，请先编辑隧道");
            return;
        };
        let secret = match host.auth {
            AuthMethod::Password => host.password.clone(),
            AuthMethod::PrivateKey => host.passphrase.clone(),
        };
        if secret.is_none() && Self::secret_required(&host) {
            self.modal = Some(Modal::Credential(CredentialState {
                purpose: CredentialPurpose::Tunnel { tunnel_id: tunnel_id.to_string() },
                secret: String::new(),
                show: false,
                remember: true,
                save_host: false,
                error: None,
            }));
            return;
        }
        self.launch_tunnel(rule, host, secret);
    }

    pub fn launch_tunnel(&mut self, rule: TunnelRule, host: HostProfile, secret: Option<String>) {
        let jump_chain = match self.jump_chain_for(&host) {
            Ok(c) => c,
            Err(e) => {
                self.tunnel_runtime.insert(rule.id.clone(), TunnelRuntime {
                    state: TunnelState::Error,
                    error: Some(e.clone()),
                    ..Default::default()
                });
                self.toast(NoticeKind::Error, e);
                return;
            }
        };
        if let Some(old) = self.tunnel_ctl.remove(&rule.id) {
            let _ = old.stop_tx.send(true);
        }
        let tid = rule.id.clone();
        self.tunnel_runtime.insert(tid.clone(), TunnelRuntime {
            state: TunnelState::Connecting,
            ..Default::default()
        });
        let ctl = ssh::start_tunnel(
            self.rt.handle(),
            rule,
            host,
            jump_chain,
            secret,
            self.store.known_hosts_file.clone(),
            self.events_tx.clone(),
            self.ctx.clone(),
        );
        self.tunnel_ctl.insert(tid, ctl);
    }

    pub fn stop_tunnel(&mut self, tunnel_id: &str) {
        if let Some(ctl) = self.tunnel_ctl.remove(tunnel_id) {
            let _ = ctl.stop_tx.send(true);
        }
        if let Some(rt) = self.tunnel_runtime.get_mut(tunnel_id) {
            rt.state = TunnelState::Stopped;
            rt.active_conns = 0;
            rt.error = None;
        }
    }

    // ------------------------- 监控 -------------------------

    pub fn sync_monitor(&mut self) {
        let interval = Duration::from_secs(self.data.settings.monitor_interval.clamp(1, 30));
        let chosen = self
            .monitor
            .session_id
            .filter(|id| self.sessions.iter().any(|s| s.id == *id && s.is_ssh() && s.is_connected()))
            .or_else(|| self.active_connected_ssh());
        if chosen != self.monitor.session_id {
            self.monitor = MonitorState { session_id: chosen, ..Default::default() };
        }
        let Some(id) = self.monitor.session_id else { return };
        let Some(handle) = self
            .sessions
            .iter()
            .find(|s| s.id == id)
            .and_then(|s| s.shared.as_ref())
            .and_then(|sh| sh.handle())
        else {
            return;
        };
        let now = Instant::now();
        if self.monitor.inflight {
            if let Some(t) = self.monitor.last_poll {
                if now.duration_since(t) > Duration::from_secs(12) {
                    self.monitor.inflight = false;
                }
            }
        }
        let due = match self.monitor.last_poll {
            None => true,
            Some(t) => now.duration_since(t) >= interval || self.monitor.force_refresh,
        };
        if due && !self.monitor.inflight {
            self.monitor.force_refresh = false;
            self.monitor.inflight = true;
            self.monitor.last_poll = Some(now);
            ssh::fetch_monitor(
                self.rt.handle(),
                handle.clone(),
                id,
                self.events_tx.clone(),
                self.ctx.clone(),
            );
            ssh::fetch_processes(
                self.rt.handle(),
                handle,
                id,
                self.events_tx.clone(),
                self.ctx.clone(),
            );
        }
    }

    /// SSH 连接成功后，自动启动该主机下标记了「自动启动」的隧道。
    fn auto_start_tunnels_for_host(&mut self, host_id: &str) {
        let candidates: Vec<TunnelRule> = self
            .data
            .tunnels
            .iter()
            .filter(|t| t.host_id == host_id && t.auto_start)
            .cloned()
            .collect();
        if candidates.is_empty() {
            return;
        }
        let Some(host) = self.data.host_by_id(host_id).cloned() else { return };
        for rule in candidates {
            if self.tunnel_ctl.contains_key(&rule.id) || matches!(self.tunnel_runtime(&rule.id).state, TunnelState::Running | TunnelState::Connecting) {
                continue;
            }
            if Self::secret_required(&host) {
                self.toast(NoticeKind::Info, format!("隧道「{}」已设为自动启动，但主机凭据未保存，未能自动启动", rule.name));
                continue;
            }
            let secret = match host.auth {
                AuthMethod::Password => host.password.clone(),
                AuthMethod::PrivateKey => host.passphrase.clone(),
            };
            self.launch_tunnel(rule.clone(), host.clone(), secret);
            self.toast(NoticeKind::Info, format!("已自动启动隧道「{}」", rule.name));
        }
    }

    // ------------------------- 事件处理 -------------------------

    fn session_mut(&mut self, id: u64) -> Option<&mut SessionView> {
        self.sessions.iter_mut().find(|s| s.id == id)
    }

    pub fn process_events(&mut self) {
        while let Ok(ev) = self.events_rx.try_recv() {
            self.handle_event(ev);
        }
        // 清理过期 Toast（精确生命周期与淡出由 render_toasts 处理，这里只做兜底）
        let now = Instant::now();
        self.toasts.retain(|t| now.duration_since(t.created) < Duration::from_secs(8));
    }

    fn handle_event(&mut self, ev: AppEvent) {
        match ev {
            AppEvent::SessionConnected { session_id, latency_ms, host_key } => {
                let mut info: Option<(String, String, u16, String, Option<String>, bool)> = None;
                if let Some(s) = self.session_mut(session_id) {
                    s.status = SessionStatus::Connected;
                    s.error = None;
                    s.was_connected = true;
                    s.auto_reconnect_at = None;
                    s.latency_ms = Some(latency_ms);
                    s.connected_at = Some(Instant::now());
                    info = Some((
                        s.host_name.clone(),
                        s.remote_user.clone(),
                        s.remote_port,
                        s.remote_host.clone(),
                        s.profile.as_ref().map(|p| p.id.clone()),
                        s.id == self.active_session.unwrap_or(0),
                    ));
                }
                if let Some((name, user, port, host, profile_id, _active)) = info {
                    self.add_activity("connect", "建立 SSH 会话", &format!("{name} · {user}@{host}:{port}"));
                    if let Some(pid) = &profile_id {
                        if let Some(h) = self.data.hosts.iter_mut().find(|h| &h.id == pid) {
                            h.last_used = Some(now_ts());
                        }
                    }
                    self.save();
                    if let Some(hk) = host_key {
                        if hk.status == HostKeyStatus::NewTrusted {
                            self.toast(
                                NoticeKind::Info,
                                format!("首次连接 {}，已记录主机指纹 {}", name, hk.fingerprint),
                            );
                        }
                    }
                    self.refresh_known_hosts();
                    if let Some(pid) = profile_id {
                        self.auto_start_tunnels_for_host(&pid);
                    }
                }
                self.focus_terminal_once = self.active_session == Some(session_id);
                if self.page == Page::Sftp && self.sftp.session_id.is_none() {
                    self.sftp.loaded_once = false;
                }
            }
            AppEvent::SessionData { session_id, data } => {
                if let Some(s) = self.session_mut(session_id) {
                    s.terminal.process(&data);
                    s.transcript.push_str(&String::from_utf8_lossy(&data));
                    if s.transcript.len() > 2_000_000 {
                        let mut cut = s.transcript.len() - 1_200_000;
                        while cut < s.transcript.len() && !s.transcript.is_char_boundary(cut) {
                            cut += 1;
                        }
                        s.transcript.drain(..cut);
                    }
                }
            }
            AppEvent::SessionError { session_id, message } => {
                if let Some(s) = self.session_mut(session_id) {
                    s.status = SessionStatus::Error;
                    s.error = Some(message.clone());
                    s.sftp_available = false;
                }
                self.toast(NoticeKind::Error, message);
            }
            AppEvent::SessionClosed { session_id, exit_code } => {
                let was_connecting = self
                    .sessions
                    .iter()
                    .find(|s| s.id == session_id)
                    .map(|s| s.status == SessionStatus::Connecting)
                    .unwrap_or(false);
                let removed = self.sessions.iter().all(|s| s.id != session_id);
                if removed {
                    return;
                }
                if was_connecting {
                    // 连接尚未建立即关闭
                }
                if let Some(s) = self.session_mut(session_id) {
                    if s.status != SessionStatus::Error {
                        s.status = SessionStatus::Disconnected;
                    }
                    s.sftp_available = false;
                    s.local_tx = None;
                    s.ssh_tx = None;
                    let _ = exit_code;
                }
                if self.sftp.session_id == Some(session_id) {
                    self.sftp.loaded_once = false;
                    self.sftp.loading = false;
                    self.sftp.op_pending = None;
                }
                if self.monitor.session_id == Some(session_id) {
                    self.monitor.inflight = false;
                }
                if self.services.session_id == Some(session_id) {
                    self.services = ServicesState::default();
                }
                if self.docker.session_id == Some(session_id) {
                    self.docker = DockerState::default();
                }
                if self.editor.remote_session == Some(session_id) {
                    self.editor.remote_loading = false;
                    self.editor.remote_loaded = false;
                    self.editor.remote_need_load = false;
                    self.editor.remote_opening = None;
                    self.editor.pending_open = None;
                    self.editor.remote_error = Some("SSH 会话已断开，请重新连接主机后再继续远程编辑".into());
                    for tab in self.editor.tabs.iter_mut() {
                        if tab.remote.as_ref().map(|r| r.session_id == session_id).unwrap_or(false) && tab.saving {
                            tab.saving = false;
                            tab.save_req = None;
                            tab.save_snapshot = None;
                        }
                    }
                }
                // 断线自动重连：仅对曾成功建立的 SSH 会话调度一次重连，避免认证失败时循环重试
                let plan: Option<(bool, Option<HostProfile>, String)> = self
                    .sessions
                    .iter()
                    .find(|s| s.id == session_id)
                    .map(|s| (s.was_connected, s.profile.clone(), s.title.clone()));
                if let Some((was_connected, profile, title)) = plan {
                    if was_connected && self.data.settings.auto_reconnect {
                        if let Some(profile) = profile {
                            if Self::secret_required(&profile) {
                                self.toast(NoticeKind::Info, format!("「{title}」已断开，凭据未保存，无法自动重连"));
                            } else {
                                let scheduled = if let Some(s) = self.sessions.iter_mut().find(|s| s.id == session_id) {
                                    s.was_connected = false;
                                    s.auto_reconnect_at = Some(Instant::now() + Duration::from_secs(2));
                                    true
                                } else {
                                    false
                                };
                                if scheduled {
                                    self.toast(NoticeKind::Info, format!("「{title}」已断开，2 秒后自动重连…"));
                                }
                            }
                        }
                    }
                }
            }
            AppEvent::SftpReady { session_id, ok, error } => {
                if let Some(s) = self.session_mut(session_id) {
                    s.sftp_available = ok;
                    s.sftp_error = error.clone();
                }
                if ok {
                    if self.sftp.session_id == Some(session_id) {
                        self.sftp.loaded_once = false;
                        self.sftp.loading = false;
                        self.sftp.op_pending = None;
                    }
                    if self.editor.remote_session == Some(session_id) {
                        self.editor.remote_need_load = true;
                        self.editor.remote_error = None;
                        self.sync_editor_remote();
                    }
                } else if let Some(e) = error {
                    if self.page == Page::Sftp {
                        self.toast(NoticeKind::Info, format!("SFTP 不可用：{e}"));
                    }
                }
            }
            AppEvent::SftpListing { session_id, path, entries, error } => {
                if self.sftp.session_id == Some(session_id) {
                    self.sftp.loading = false;
                    self.sftp.op_pending = None;
                    if let Some(e) = error {
                        self.sftp.error = Some(e.clone());
                        self.toast(NoticeKind::Error, e);
                    } else {
                        self.sftp.error = None;
                        self.sftp.path = path;
                        self.sftp.entries = entries;
                        self.sftp.selected = None;
                        self.sftp.checked.clear();
                    }
                }
            }
            AppEvent::SftpOpDone { session_id, message, error } => {
                if self.sftp.session_id == Some(session_id) {
                    self.sftp.op_pending = None;
                }
                let had_result = error.is_some() || message.is_some();
                if let Some(e) = error {
                    self.toast(NoticeKind::Error, e);
                } else if let Some(m) = message {
                    self.toast(NoticeKind::Success, m);
                }
                if self.sftp.session_id == Some(session_id) && had_result {
                    self.sftp_refresh_current();
                }
            }
            AppEvent::TransferUpdate(item) => {
                if let Some(existing) = self.transfers.iter_mut().find(|t| t.id == item.id) {
                    *existing = item.clone();
                } else {
                    self.transfers.insert(0, item.clone());
                    if self.transfers.len() > 30 {
                        self.transfers.truncate(30);
                    }
                }
                match &item.state {
                    TransferState::Done => {
                        let mut opened_preview = false;
                        if let Some((pname, ppath)) = self.sftp.pending_preview.clone() {
                            if item.direction == "下载" && item.name == pname {
                                crate::pages::git::open_local_with_default_app(&ppath);
                                self.sftp.pending_preview = None;
                                opened_preview = true;
                                self.toast(NoticeKind::Success, format!("已用系统默认程序打开预览：{pname}"));
                            }
                        }
                        if !opened_preview {
                            self.toast(NoticeKind::Success, format!("{}完成：{}", item.direction, item.name));
                        }
                        if self.sftp.session_id == Some(item.session_id) {
                            self.sftp_refresh_current();
                        }
                    }
                    TransferState::Failed(e) => {
                        self.toast(NoticeKind::Error, format!("{}失败：{}", item.direction, e));
                    }
                    TransferState::Running => {}
                }
            }
            AppEvent::MonitorData { session_id, mut stats } => {
                if self.monitor.session_id != Some(session_id) {
                    return;
                }
                let now = Instant::now();
                if let Some((prx, ptx, ptime)) = self.monitor.prev_net {
                    let dt = now.duration_since(ptime).as_secs_f64().max(0.2);
                    let rx = stats.net_rx.saturating_sub(prx) as f64 / dt;
                    let tx = stats.net_tx.saturating_sub(ptx) as f64 / dt;
                    stats.rx_rate = rx.max(0.0);
                    stats.tx_rate = tx.max(0.0);
                }
                self.monitor.prev_net = Some((stats.net_rx, stats.net_tx, now));
                // 每个网卡接口的即时速率
                for iface in &mut stats.nets {
                    if let Some((prx, ptx, ptime)) = self.monitor.prev_nets.get(&iface.name).copied() {
                        let dt = now.duration_since(ptime).as_secs_f64().max(0.2);
                        iface.rx_rate = iface.rx.saturating_sub(prx) as f64 / dt;
                        iface.tx_rate = iface.tx.saturating_sub(ptx) as f64 / dt;
                    }
                }
                let mut next_prev = HashMap::new();
                for iface in &stats.nets {
                    next_prev.insert(iface.name.clone(), (iface.rx, iface.tx, now));
                }
                self.monitor.prev_nets = next_prev;
                self.monitor.cpu_history.push_back(stats.cpu_percent);
                self.monitor.rx_history.push_back(stats.rx_rate);
                self.monitor.tx_history.push_back(stats.tx_rate);
                while self.monitor.cpu_history.len() > 64 {
                    self.monitor.cpu_history.pop_front();
                }
                while self.monitor.rx_history.len() > 64 {
                    self.monitor.rx_history.pop_front();
                    self.monitor.tx_history.pop_front();
                }
                self.monitor.stats = Some(stats);
                self.monitor.inflight = false;
                self.monitor.error = None;
            }
            AppEvent::MonitorError { session_id, error } => {
                if self.monitor.session_id == Some(session_id) {
                    self.monitor.inflight = false;
                    self.monitor.error = Some(error);
                }
            }
            AppEvent::ProcessData { session_id, processes } => {
                if self.monitor.session_id == Some(session_id) {
                    self.monitor.processes = processes;
                    self.monitor.processes_loaded = true;
                }
            }
            AppEvent::ServicesData { session_id, services, error } => {
                if self.services.session_id == Some(session_id) {
                    let failed = error.is_some();
                    self.services.loading = false;
                    self.services.loaded = !failed;
                    self.services.error = error;
                    self.services.items = if failed { Vec::new() } else { services };
                }
            }
            AppEvent::DockerData { session_id, containers, error } => {
                if self.docker.session_id == Some(session_id) {
                    let failed = error.is_some();
                    self.docker.loading = false;
                    self.docker.loaded = !failed;
                    self.docker.error = error;
                    self.docker.items = if failed { Vec::new() } else { containers };
                }
            }
            AppEvent::LogData { request_id, content, error } => {
                if let Some(Modal::LogViewer { request_id: rid, title, subtitle, content: c, error: e }) = self.modal.clone() {
                    if rid == request_id {
                        self.modal = Some(Modal::LogViewer {
                            request_id,
                            title,
                            subtitle,
                            content: content.or(c),
                            error,
                        });
                        let _ = e;
                    }
                }
            }
            AppEvent::RemoteActionDone { session_id, context, message, error } => {
                match context.as_str() {
                    "service" => {
                        self.services.pending = None;
                        if self.services.session_id == Some(session_id) {
                            self.services.loaded = false;
                            self.services.error = None;
                            self.services.loading = false;
                            self.services.timers_loaded = false;
                            self.services.timers_loading = false;
                        }
                    }
                    "docker" => {
                        self.docker.pending = None;
                        if self.docker.session_id == Some(session_id) {
                            self.docker.loaded = false;
                            self.docker.error = None;
                            self.docker.loading = false;
                            self.docker.resources_loaded = false;
                            self.docker.resources_loading = false;
                        }
                    }
                    "process" => {
                        if self.monitor.session_id == Some(session_id) {
                            self.monitor.force_refresh = true;
                        }
                    }
                    "sftp" => {
                        if self.sftp.session_id == Some(session_id) {
                            self.sftp.op_pending = None;
                            self.sftp_refresh_current();
                        }
                    }
                    "git" => {
                        if self.git.session_id == Some(session_id) {
                            self.git.pending = None;
                            self.git.snapshot = None;
                            self.git.loading = false;
                            self.git.force_refresh = true;
                            if self.page == Page::Git {
                                self.sync_git();
                            }
                        }
                    }
                    "key" => {}
                    _ => {}
                }
                if let Some(e) = error {
                    self.toast(NoticeKind::Error, e);
                } else if let Some(m) = message {
                    self.toast(NoticeKind::Success, m);
                }
            }
            AppEvent::RemoteDirListing { request_id, session_id, path, entries, error } => {
                self.handle_remote_dir_listing(request_id, session_id, path, entries, error);
            }
            AppEvent::RemoteFileLoaded { request_id, session_id, path, content, error } => {
                self.handle_remote_file_loaded(request_id, session_id, path, content, error);
            }
            AppEvent::RemoteFileSaved { request_id, session_id, path, created, error } => {
                self.handle_remote_file_saved(request_id, session_id, path, created, error);
            }
            AppEvent::SftpSearchDone { request_id, session_id, root, query, results, truncated, error } => {
                if self.sftp.session_id == Some(session_id)
                    && self.sftp.search_submitted
                    && self.sftp.search_req == request_id
                {
                    self.sftp.searching = false;
                    self.sftp.search_error = error;
                    self.sftp.search_results = results;
                    self.sftp.search_truncated = truncated;
                    self.sftp.search_root = root;
                    self.sftp.search_last = query;
                }
            }
            AppEvent::TunnelState { tunnel_id, state, error } => {
                // 忽略已停止旧任务的滞后 Stopped 事件
                if state == TunnelState::Stopped
                    && self.tunnel_runtime.get(&tunnel_id).map(|r| matches!(r.state, TunnelState::Connecting | TunnelState::Running)).unwrap_or(false)
                    && self.tunnel_ctl.contains_key(&tunnel_id)
                {
                    return;
                }
                let rt = self.tunnel_runtime.entry(tunnel_id.clone()).or_default();
                rt.state = state.clone();
                rt.error = error.clone();
                if state != TunnelState::Running {
                    rt.active_conns = 0;
                }
                match state {
                    TunnelState::Running => {
                        self.refresh_known_hosts();
                        let name = self
                            .data
                            .tunnels
                            .iter()
                            .find(|t| t.id == tunnel_id)
                            .map(|t| format!("{} · {}:{}", t.name, t.bind_addr, t.local_port))
                            .unwrap_or_else(|| tunnel_id.clone());
                        self.add_activity("tunnel", "启动端口转发", &name);
                        self.save();
                    }
                    TunnelState::Error => {
                        if let Some(e) = error {
                            self.toast(NoticeKind::Error, format!("隧道启动失败：{e}"));
                        }
                    }
                    _ => {}
                }
            }
            AppEvent::TunnelStats { tunnel_id, active_conns, total_conns, bytes_up, bytes_down } => {
                if let Some(rt) = self.tunnel_runtime.get_mut(&tunnel_id) {
                    rt.active_conns = active_conns;
                    rt.total_conns = total_conns;
                    rt.bytes_up = bytes_up;
                    rt.bytes_down = bytes_down;
                }
            }
            AppEvent::SftpPreview { request_id, session_id: _, path, name, data, error } => {
                let _ = request_id;
                if let Some(err) = error {
                    self.modal = Some(Modal::SftpPreview { name, path, texture: None, error: Some(err) });
                } else if let Some(bytes) = data {
                    match image::load_from_memory(&bytes) {
                        Ok(img) => {
                            let rgba = img.to_rgba8();
                            let size = [rgba.width() as usize, rgba.height() as usize];
                            let color_image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                            let tex = self.ctx.load_texture(format!("sftp_preview_{name}"), color_image, egui::TextureOptions::LINEAR);
                            self.modal = Some(Modal::SftpPreview { name, path, texture: Some(tex), error: None });
                        }
                        Err(e) => {
                            self.modal = Some(Modal::SftpPreview { name, path, texture: None, error: Some(format!("无法解码图片预览：{e}")) });
                        }
                    }
                }
            }
            AppEvent::TimersData { session_id, timers, error } => {
                if self.services.session_id == Some(session_id) {
                    self.services.timers_loading = false;
                    self.services.timers_loaded = error.is_none();
                    self.services.timers_error = error;
                    self.services.timers = timers;
                }
            }
            AppEvent::DockerResourcesData { session_id, images, volumes, networks, error } => {
                if self.docker.session_id == Some(session_id) {
                    self.docker.resources_loading = false;
                    self.docker.resources_loaded = true;
                    if let Some(e) = error {
                        self.docker.error = Some(e);
                    }
                    self.docker.images = images;
                    self.docker.volumes = volumes;
                    self.docker.networks = networks;
                }
            }
            AppEvent::GitData { session_id, data } => {
                if self.git.session_id == Some(session_id) {
                    self.git.loading = false;
                    match data {
                        Ok(snap) => {
                            if let Some(sel) = &self.git.selected_file {
                                let still = snap.files.iter().any(|f| &f.path == sel);
                                if !still {
                                    self.git.selected_file = None;
                                    self.git.diff_path = None;
                                    self.git.diff_content = None;
                                }
                            }
                            self.git.snapshot = Some(snap);
                            self.git.error = None;
                        }
                        Err(e) => {
                            self.git.snapshot = None;
                            self.git.error = Some(e);
                        }
                    }
                }
            }
            AppEvent::GitDiffData { request_id, session_id, path, content, error } => {
                if self.git.session_id == Some(session_id) && self.git.diff_req == Some(request_id) {
                    self.git.diff_loading = false;
                    self.git.diff_path = Some(path);
                    self.git.diff_content = content;
                    self.git.diff_error = error;
                }
            }
            AppEvent::HostCheckDone { host_id, result } => {
                let at = now_ts();
                let state = match result {
                    Ok(latency_ms) => HostCheckState::Ok { latency_ms, at },
                    Err(error) => HostCheckState::Failed { error, at },
                };
                self.host_checks.insert(host_id, state);
            }
            AppEvent::Notice { message, kind } => {
                self.toast(kind, message);
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_events();
        if self.last_seen_page != Some(self.page) {
            self.last_seen_page = Some(self.page);
            self.page_enter = Instant::now();
        }
        let page_t = (self.page_enter.elapsed().as_secs_f32() / 0.18).clamp(0.0, 1.0);
        let page_ease = 1.0 - (1.0 - page_t).powi(3);
        let modal_anim = ctx.animate_bool_with_time(egui::Id::new("nimbus_modal_anim"), self.modal.is_some(), 0.15);
        let palette_anim = ctx.animate_bool_with_time(egui::Id::new("nimbus_palette_anim"), self.palette.open, 0.14);

        // 全局命令面板快捷键
        let open_palette = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::K));
        if open_palette && self.modal.is_none() {
            self.palette.open = true;
            self.palette.query.clear();
            self.palette.selected = 0;
            self.palette.focus_requested = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.palette.open {
                self.palette.open = false;
            } else if self.modal.is_some() {
                self.modal = None;
            } else if self.page == Page::Editor && self.editor.find_open {
                self.editor.find_open = false;
            }
        }
        self.process_auto_reconnect();
        // 全局快捷键（弹窗或命令面板打开时不触发）
        if self.modal.is_none() && !self.palette.open {
            let pages = [
                Page::Dashboard,
                Page::Terminal,
                Page::Hosts,
                Page::Sftp,
                Page::Tunnels,
                Page::Snippets,
                Page::Keys,
                Page::Monitor,
                Page::Settings,
            ];
            let keys = [
                egui::Key::Num1,
                egui::Key::Num2,
                egui::Key::Num3,
                egui::Key::Num4,
                egui::Key::Num5,
                egui::Key::Num6,
                egui::Key::Num7,
                egui::Key::Num8,
                egui::Key::Num9,
            ];
            let mut jump: Option<Page> = None;
            for (p, k) in pages.iter().zip(keys.iter()) {
                if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, *k)) {
                    jump = Some(*p);
                }
            }
            if ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::E)) {
                jump = Some(Page::Editor);
            }
            if let Some(p) = jump {
                self.navigate(p);
            }
            let tab_prev = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Tab));
            let tab_next = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Tab));
            if tab_prev {
                self.cycle_session(false);
            } else if tab_next {
                self.cycle_session(true);
            }
            let zoom_in = ctx.input_mut(|i| {
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::Equals)
                    | i.consume_key(egui::Modifiers::COMMAND, egui::Key::Plus)
                    | i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Equals)
            });
            let zoom_out = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Minus));
            let zoom_reset = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Num0));
            if zoom_in {
                self.adjust_term_font(1.0);
            } else if zoom_out {
                self.adjust_term_font(-1.0);
            } else if zoom_reset {
                self.adjust_term_font(0.0);
            }
            // 文件管理内嵌编辑器：Ctrl+S 保存到远端、Ctrl+F 查找替换
            if self.page == Page::Sftp {
                let save = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
                let find = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F));
                let sftp_sid = self.sftp.session_id;
                let active_remote = sftp_sid.and_then(|sid| {
                    self.editor
                        .active_tab()
                        .filter(|t| t.remote.as_ref().map(|r| r.session_id == sid).unwrap_or(false))
                        .map(|t| t.id)
                });
                let reopen_tab = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::T));
                let goto = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::G));
                if self.sftp.editor_open && active_remote.is_some() {
                    if save {
                        self.save_active_editor_tab();
                    }
                    if find {
                        self.editor.find_open = true;
                        self.editor.focus_find_once = true;
                    }
                    if reopen_tab {
                        self.editor.reopen_closed_tab();
                    }
                    if goto {
                        self.editor.goto_open = true;
                        self.editor.focus_goto_once = true;
                    }
                }
            }
            // 代码编辑器快捷键：Ctrl+S 保存、Ctrl+F 查找替换、Ctrl+Shift+S 另存为
            if self.page == Page::Editor {
                let save = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::S));
                let save_as = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::S));
                let find = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::F));
                let goto = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::G));
                let reopen_tab = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::T));
                let project_search = ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::F));
                if reopen_tab {
                    if let Some(name) = self.editor.reopen_closed_tab() {
                        self.toast(NoticeKind::Info, format!("已重新打开标签「{name}」"));
                    }
                }
                if goto {
                    self.editor.goto_open = true;
                    self.editor.focus_goto_once = true;
                }
                if project_search {
                    self.editor.project_search_open = true;
                }
                if save_as {
                    if let Some(tab) = self.editor.active_tab() {
                        if tab.remote.is_some() {
                            self.toast(NoticeKind::Info, "远程文件直接写回远端主机，无需另存为");
                        } else {
                            let default_path = tab.path.to_string_lossy().to_string();
                            self.modal = Some(Modal::EditorPath { mode: crate::editor::EditorDialogMode::SaveAs, path: default_path, error: None });
                        }
                    }
                } else if save {
                    self.save_active_editor_tab();
                }
                if find {
                    self.editor.find_open = true;
                    self.editor.focus_find_once = true;
                }
            }
        }

        // 标题栏
        egui::TopBottomPanel::top("nimbus_titlebar")
            .exact_height(44.0)
            .frame(egui::Frame::NONE.fill(theme::BG_CARD))
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.titlebar(ui);
            });

        // 左侧导航
        egui::SidePanel::left("nimbus_sidebar")
            .exact_width(228.0)
            .resizable(false)
            .frame(egui::Frame::NONE.fill(theme::BG_SIDEBAR).inner_margin(egui::Margin::same(0)))
            .show_separator_line(false)
            .show(ctx, |ui| {
                self.sidebar(ui);
            });

        // 页面主体
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme::BG_APP).inner_margin(egui::Margin::same(0)))
            .show(ctx, |ui| {
                if self.page == Page::Terminal {
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(20, 16))
                        .show(ui, |ui| {
                            ui.multiply_opacity(page_ease.max(0.05));
                            if page_t < 1.0 {
                                ui.add_space((1.0 - page_ease) * 8.0);
                            }
                            self.page_terminal(ui);
                        });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt(("page_scroll", self.page as u8))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            egui::Frame::NONE
                                .inner_margin(egui::Margin::symmetric(24, 20))
                                .show(ui, |ui| {
                                    ui.multiply_opacity(page_ease.max(0.05));
                                    if page_t < 1.0 {
                                        ui.add_space((1.0 - page_ease) * 8.0);
                                    }
                                    match self.page {
                                        Page::Dashboard => self.page_dashboard(ui),
                                        Page::Terminal => {}
                                        Page::Hosts => self.page_hosts(ui),
                                        Page::Sftp => self.page_sftp(ui),
                                        Page::Editor => self.page_editor(ui),
                                        Page::Tunnels => self.page_tunnels(ui),
                                        Page::Snippets => self.page_snippets(ui),
                                        Page::Keys => self.page_keys(ui),
                                        Page::Monitor => self.page_monitor(ui),
                                        Page::Services => self.page_services(ui),
                                        Page::Docker => self.page_docker(ui),
                                        Page::Git => self.page_git(ui),
                                        Page::Settings => self.page_settings(ui),
                                    }
                                });
                        });
                }
            });

        // 非终端页面的全局连接中提示
        self.render_connecting_overlay(ctx);
        // 模态弹窗
        self.render_modal(ctx);
        // 命令面板
        self.render_palette(ctx);
        // Toast
        self.render_toasts(ctx);
        // 窗口边缘缩放热区
        self.render_resize_handles(ctx);

        // 持续动画：页面过渡、弹窗、命令面板、Toast、加载指示器
        if page_t < 1.0 || (self.modal.is_some() && modal_anim < 1.0) || (self.palette.open && palette_anim < 1.0) {
            ctx.request_repaint_after(Duration::from_millis(16));
        }
        if !self.toasts.is_empty() {
            let fading = self.toasts.iter().any(|t| t.created.elapsed() < Duration::from_millis(260));
            ctx.request_repaint_after(Duration::from_millis(if fading { 33 } else { 100 }));
        }
        let has_connecting = self.sessions.iter().any(|s| s.status == SessionStatus::Connecting);
        let has_tunnel_connecting = self.tunnel_runtime.values().any(|r| matches!(r.state, TunnelState::Connecting));
        let has_running_tunnel = self.tunnel_runtime.values().any(|r| matches!(r.state, TunnelState::Running));
        let editor_busy = (self.page == Page::Editor || self.page == Page::Sftp)
            && (self.editor.remote_loading
                || self.editor.remote_opening.is_some()
                || self.editor.tabs.iter().any(|t| t.saving));
        if has_connecting
            || has_tunnel_connecting
            || self.sftp.loading
            || self.sftp.op_pending.is_some()
            || self.sftp.searching
        {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if editor_busy {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if self.transfers.iter().any(|t| matches!(t.state, crate::models::TransferState::Running)) {
            ctx.request_repaint_after(Duration::from_millis(33));
        } else if has_running_tunnel {
            ctx.request_repaint_after(Duration::from_millis(180));
        }
        if self.page == Page::Terminal && self.data.settings.cursor_blink {
            ctx.request_repaint_after(Duration::from_millis(450));
        }
        if self.page == Page::Monitor {
            self.sync_monitor();
            if self.monitor.inflight || self.monitor.stats.is_none() {
                ctx.request_repaint_after(Duration::from_millis(33));
            } else {
                ctx.request_repaint_after(Duration::from_millis(500));
            }
        }
        if self.sessions.iter().any(|s| s.auto_reconnect_at.is_some()) {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if self.page == Page::Sftp {
            self.sync_sftp();
            if self.sftp.loading || self.sftp.op_pending.is_some() || self.sftp.searching {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
        }
        if self.page == Page::Editor {
            self.sync_editor_remote();
        }
        if self.page == Page::Services {
            self.sync_services();
            if self.services.loading || self.services.pending.is_some() {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
        }
        if self.page == Page::Docker {
            self.sync_docker();
            if self.docker.loading || self.docker.pending.is_some() {
                ctx.request_repaint_after(Duration::from_millis(33));
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        for (_, ctl) in self.tunnel_ctl.drain() {
            let _ = ctl.stop_tx.send(true);
        }
    }
}

/// 真实 TCP 连通性探测：解析域名并逐个地址尝试连接，返回握手耗时（毫秒）。
fn probe_tcp(host: &str, port: u16, timeout: Duration) -> Result<u64, String> {
    use std::net::{TcpStream, ToSocketAddrs};
    let host = host.trim();
    if host.is_empty() {
        return Err("主机地址为空".into());
    }
    let start = Instant::now();
    let addrs: Vec<_> = (host, port)
        .to_socket_addrs()
        .map_err(|e| format!("域名解析失败：{e}"))?
        .collect();
    if addrs.is_empty() {
        return Err("未解析到可用地址".into());
    }
    let mut last_err: Option<std::io::Error> = None;
    for addr in addrs {
        let elapsed = start.elapsed();
        if elapsed >= timeout {
            return Err("连接超时（2.5 秒）".into());
        }
        let remaining = timeout.saturating_sub(elapsed).max(Duration::from_millis(150));
        match TcpStream::connect_timeout(&addr, remaining) {
            Ok(_) => return Ok(start.elapsed().as_millis() as u64),
            Err(e) => last_err = Some(e),
        }
    }
    let e = last_err.unwrap();
    Err(match e.kind() {
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock => "连接超时（2.5 秒）".to_string(),
        std::io::ErrorKind::ConnectionRefused => "连接被拒绝".to_string(),
        _ => format!("连接失败：{e}"),
    })
}
