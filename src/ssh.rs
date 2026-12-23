use crate::events::{AppEvent, NoticeKind};
use eframe::egui;
use crate::models::*;
use crate::remote_ops::{parse_docker_containers, parse_git_status, parse_services, parse_timers, DockerContainer, DockerResource, ServiceInfo};
use russh::client::{self, Handle};
use russh::keys::{load_secret_key, PrivateKeyWithHashAlg};
use russh::{ChannelMsg, Disconnect};
use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{FileAttributes, OpenFlags};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::{mpsc, watch};

#[derive(Clone, Debug)]
pub struct ForwardTarget {
    pub bind_addr: String,
    pub remote_port: u32,
    pub local_host: String,
    pub local_port: u16,
}

pub struct ForwardHub {
    pub targets: Mutex<Vec<ForwardTarget>>,
    pub active: AtomicU32,
    pub total: AtomicU64,
    pub connected: std::sync::atomic::AtomicBool,
}

impl ForwardHub {
    pub fn new() -> Self {
        Self {
            targets: Mutex::new(Vec::new()),
            active: AtomicU32::new(0),
            total: AtomicU64::new(0),
            connected: std::sync::atomic::AtomicBool::new(true),
        }
    }
}

impl Drop for ForwardHub {
    fn drop(&mut self) {}
}

pub struct ClientHandler {
    endpoint: String,
    known_hosts_file: PathBuf,
    observed: Arc<Mutex<Option<HostKeyObservation>>>,
    forward_hub: Option<Arc<ForwardHub>>,
}

impl Drop for ClientHandler {
    fn drop(&mut self) {
        if let Some(hub) = &self.forward_hub {
            hub.connected.store(false, Ordering::Relaxed);
        }
    }
}

impl client::Handler for ClientHandler {
    type Error = russh::Error;

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: russh::Channel<russh::client::Msg>,
        _connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        _session: &mut russh::client::Session,
    ) -> Result<(), Self::Error> {
        if let Some(hub) = &self.forward_hub {
            let target = hub
                .targets
                .lock()
                .unwrap()
                .iter()
                .find(|t| t.remote_port == connected_port)
                .cloned();
            if let Some(t) = target {
                let hub = hub.clone();
                tokio::spawn(async move {
                    hub.total.fetch_add(1, Ordering::Relaxed);
                    hub.active.fetch_add(1, Ordering::Relaxed);
                    if let Ok(mut tcp) = tokio::net::TcpStream::connect((t.local_host.as_str(), t.local_port)).await {
                        let mut ssh_stream = channel.into_stream();
                        let _ = tokio::io::copy_bidirectional(&mut ssh_stream, &mut tcp).await;
                    }
                    hub.active.fetch_sub(1, Ordering::Relaxed);
                });
            }
        }
        Ok(())
    }

    async fn check_server_key(
        &mut self,
        server_public_key: &russh::keys::PublicKey,
    ) -> Result<bool, Self::Error> {
        let fingerprint = server_public_key
            .fingerprint(russh::keys::HashAlg::Sha256)
            .to_string();
        let algorithm = server_public_key.algorithm().as_str().to_string();
        let mut map: BTreeMap<String, String> = std::fs::read_to_string(&self.known_hosts_file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let (status, known_fingerprint) = if let Some(known) = map.get(&self.endpoint) {
            if known == &fingerprint {
                (HostKeyStatus::Known, Some(known.clone()))
            } else {
                (HostKeyStatus::Mismatch, Some(known.clone()))
            }
        } else {
            map.insert(self.endpoint.clone(), fingerprint.clone());
            // 同时保存服务端公钥，便于导出为 OpenSSH known_hosts 格式
            if let Ok(pub_line) = server_public_key.to_openssh() {
                let keys_file = self.known_hosts_file.with_file_name("known_hosts_keys.json");
                let mut kmap: BTreeMap<String, String> = std::fs::read_to_string(&keys_file)
                    .ok()
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default();
                kmap.insert(self.endpoint.clone(), pub_line);
                if let Ok(json) = serde_json::to_string_pretty(&kmap) {
                    let _ = std::fs::write(&keys_file, json);
                }
            }
            if let Ok(json) = serde_json::to_string_pretty(&map) {
                let _ = std::fs::write(&self.known_hosts_file, json);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    let _ = std::fs::set_permissions(
                        &self.known_hosts_file,
                        std::fs::Permissions::from_mode(0o600),
                    );
                }
            }
            (HostKeyStatus::NewTrusted, None)
        };
        let allow = status != HostKeyStatus::Mismatch;
        *self.observed.lock().unwrap() = Some(HostKeyObservation {
            endpoint: self.endpoint.clone(),
            fingerprint,
            algorithm,
            status,
            known_fingerprint,
        });
        Ok(allow)
    }
}

#[derive(Clone)]
pub struct SshHandle(pub Arc<Handle<ClientHandler>>);

pub struct SshShared {
    pub handle: Mutex<Option<SshHandle>>,
    pub sftp_tx: Mutex<Option<mpsc::UnboundedSender<SftpCmd>>>,
}

impl SshShared {
    fn new() -> Self {
        Self {
            handle: Mutex::new(None),
            sftp_tx: Mutex::new(None),
        }
    }
    pub fn handle(&self) -> Option<SshHandle> {
        self.handle.lock().unwrap().clone()
    }
    pub fn sftp_sender(&self) -> Option<mpsc::UnboundedSender<SftpCmd>> {
        self.sftp_tx.lock().unwrap().clone()
    }
}

pub enum SshCmd {
    Input(Vec<u8>),
    Resize(u32, u32),
    Disconnect,
}

#[derive(Debug)]
pub enum SftpCmd {
    List(String),
    Mkdir(String),
    Delete { path: String, is_dir: bool },
    Rename { old: String, new: String },
    Download {
        transfer_id: u64,
        remote: String,
        local: String,
        name: String,
        size_hint: u64,
    },
    Upload {
        transfer_id: u64,
        local: String,
        remote_dir: String,
        name: String,
    },
    /// 编辑器专用：读取远端目录（带请求编号，避免与文件管理页互相干扰）
    ListRemote {
        request_id: u64,
        path: String,
    },
    /// 编辑器专用：读取远端文本文件
    ReadTextFile {
        request_id: u64,
        path: String,
    },
    /// 编辑器专用：写回远端文本文件（create = true 时仅新建，不覆盖已有文件）
    WriteTextFile {
        request_id: u64,
        path: String,
        content: String,
        create: bool,
    },
    /// 文件管理批量删除
    DeleteMany {
        items: Vec<(String, bool)>,
    },
    /// 文件管理递归文件名搜索
    Search {
        request_id: u64,
        root: String,
        query: String,
    },
    /// 批量修改权限（八进制 mod，如 0o644）
    Chmod {
        paths: Vec<String>,
        mode: u32,
        recursive: bool,
    },
    /// 递归上传本地目录
    UploadDir {
        transfer_id: u64,
        local_dir: String,
        remote_dir: String,
        name: String,
    },
    /// 递归下载远端目录
    DownloadDir {
        transfer_id: u64,
        remote: String,
        local: String,
        name: String,
    },
    /// 计算远端文件 SHA256
    Sha256 {
        request_id: u64,
        paths: Vec<String>,
    },
    /// 读取远端图片预览数据
    Preview {
        request_id: u64,
        path: String,
    },
}

fn emit(events: &std::sync::mpsc::Sender<AppEvent>, repaint: &egui::Context, ev: AppEvent) {
    let _ = events.send(ev);
    repaint.request_repaint();
}

fn friendly_error(err: &str, host: &str, port: u16) -> String {
    let lower = err.to_lowercase();
    if lower.contains("connection refused") || lower.contains("os error 111") {
        format!("无法连接到 {host}:{port}（连接被拒绝，请确认主机、端口与 SSH 服务状态）")
    } else if lower.contains("failed to lookup") || lower.contains("dns") || lower.contains("name or service not known") {
        format!("无法解析主机名 {host}，请检查地址是否正确")
    } else if lower.contains("timed out") || lower.contains("timeout") {
        format!("连接 {host}:{port} 超时，请检查网络或防火墙设置")
    } else if lower.contains("network is unreachable") || lower.contains("no route") {
        format!("无法到达 {host}:{port}，请检查本机网络连接")
    } else if lower.contains("connection reset") || lower.contains("closed by the remote") || lower.contains("eof") {
        format!("与 {host}:{port} 的连接被远端中断")
    } else {
        format!("SSH 连接失败：{err}")
    }
}

fn friendly_auth_error(err: &str) -> String {
    let lower = err.to_lowercase();
    if lower.contains("auth") || lower.contains("denied") || lower.contains("not authenticated") {
        "认证失败：用户名、密码或密钥不正确".to_string()
    } else {
        format!("认证过程出错：{err}")
    }
}

pub struct ConnectedSsh {
    pub handle: Handle<ClientHandler>,
    pub host_key: Option<HostKeyObservation>,
    pub jump_handles: Vec<Handle<ClientHandler>>,
}

fn make_handler(
    endpoint: String,
    known_hosts_file: PathBuf,
    observed: Arc<Mutex<Option<HostKeyObservation>>>,
    forward_hub: Option<Arc<ForwardHub>>,
) -> ClientHandler {
    ClientHandler { endpoint, known_hosts_file, observed, forward_hub }
}

fn ssh_config() -> Arc<client::Config> {
    Arc::new(client::Config {
        inactivity_timeout: None,
        keepalive_interval: Some(Duration::from_secs(25)),
        keepalive_max: 4,
        ..Default::default()
    })
}

fn check_obs(obs: &Arc<Mutex<Option<HostKeyObservation>>>, what: &str) -> Result<Option<HostKeyObservation>, String> {
    let o = obs.lock().unwrap().clone();
    if let Some(o) = &o {
        if o.status == HostKeyStatus::Mismatch {
            return Err(format!(
                "{what}主机密钥指纹不一致，已中止连接（可能存在中间人攻击）。\n本地记录：{}\n本次收到：{}",
                o.known_fingerprint.clone().unwrap_or_default(),
                o.fingerprint
            ));
        }
    }
    Ok(o)
}

async fn authenticate_handle(
    handle: &mut Handle<ClientHandler>,
    profile: &HostProfile,
    secret: Option<String>,
) -> Result<(), String> {
    match profile.auth {
        AuthMethod::Password => {
            let password = secret.or_else(|| profile.password.clone()).unwrap_or_default();
            let res = handle
                .authenticate_password(&profile.username, password)
                .await
                .map_err(|e| friendly_auth_error(&e.to_string()))?;
            if !res.success() {
                return Err("认证失败：用户名或密码不正确".to_string());
            }
        }
        AuthMethod::PrivateKey => {
            let path_raw = profile
                .key_path
                .clone()
                .filter(|p| !p.trim().is_empty())
                .ok_or_else(|| "尚未配置私钥文件路径".to_string())?;
            let path = crate::store::shellexpand_home(&path_raw);
            let pass = secret.or_else(|| profile.passphrase.clone());
            let key = load_secret_key(Path::new(&path), pass.as_deref()).map_err(|e| {
                let msg = e.to_string();
                if msg.to_lowercase().contains("encrypted") || msg.to_lowercase().contains("password") || msg.to_lowercase().contains("decrypt") {
                    "无法读取私钥：私钥已加密，请提供正确的私钥口令".to_string()
                } else if msg.to_lowercase().contains("no such file") {
                    format!("找不到私钥文件：{path}")
                } else {
                    format!("读取私钥失败：{msg}")
                }
            })?;
            let hash_alg = handle.best_supported_rsa_hash().await.ok().flatten().flatten();
            let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg);
            let res = handle
                .authenticate_publickey(&profile.username, key)
                .await
                .map_err(|e| friendly_auth_error(&e.to_string()))?;
            if !res.success() {
                return Err("认证失败：服务器拒绝了该公钥，请确认公钥已加入远端 authorized_keys".to_string());
            }
        }
    }
    Ok(())
}

fn saved_jump_secret(host: &HostProfile) -> Option<String> {
    match host.auth {
        AuthMethod::Password => host.password.clone().filter(|v| !v.is_empty()),
        AuthMethod::PrivateKey => host.passphrase.clone().filter(|v| !v.is_empty()),
    }
}

async fn connect_authenticated(
    profile: &HostProfile,
    secret: Option<String>,
    jump_chain: &[HostProfile],
    known_hosts_file: PathBuf,
    initial_size: (u32, u32),
    forward_hub: Option<Arc<ForwardHub>>,
) -> Result<ConnectedSsh, String> {
    let cfg = ssh_config();
    let _ = initial_size;
    if jump_chain.is_empty() {
        let endpoint = format!("{}:{}", profile.host, profile.port);
        let observed: Arc<Mutex<Option<HostKeyObservation>>> = Arc::new(Mutex::new(None));
        let handler = make_handler(endpoint, known_hosts_file.clone(), observed.clone(), forward_hub);
        let mut handle = client::connect(cfg, (profile.host.as_str(), profile.port), handler)
            .await
            .map_err(|e| friendly_error(&e.to_string(), &profile.host, profile.port))?;
        let obs = match check_obs(&observed, "") {
            Ok(o) => o,
            Err(e) => {
                let _ = handle.disconnect(Disconnect::KeyExchangeFailed, "host key mismatch", "zh-CN").await;
                return Err(e);
            }
        };
        authenticate_handle(&mut handle, profile, secret).await?;
        return Ok(ConnectedSsh { handle, host_key: obs, jump_handles: Vec::new() });
    }

    // 多级跳板：逐跳建立 direct-tcpip 隧道，并把前一跳的 Handle 保留在 jump_handles 中维持连接
    let mut jump_handles: Vec<Handle<ClientHandler>> = Vec::new();
    let first = &jump_chain[0];
    let ep0 = format!("{}:{}", first.host, first.port);
    let obs0: Arc<Mutex<Option<HostKeyObservation>>> = Arc::new(Mutex::new(None));
    let mut prev = client::connect(
        cfg.clone(),
        (first.host.as_str(), first.port),
        make_handler(ep0, known_hosts_file.clone(), obs0.clone(), None),
    )
    .await
    .map_err(|e| format!("连接跳板机「{}」失败：{}", first.name, friendly_error(&e.to_string(), &first.host, first.port)))?;
    if let Err(e) = check_obs(&obs0, &format!("跳板机「{}」", first.name)) {
        let _ = prev.disconnect(Disconnect::KeyExchangeFailed, "host key mismatch", "zh-CN").await;
        return Err(e);
    }
    authenticate_handle(&mut prev, first, saved_jump_secret(first))
        .await
        .map_err(|e| format!("跳板机「{}」登录失败：{e}", first.name))?;

    for hop in &jump_chain[1..] {
        let channel = prev
            .channel_open_direct_tcpip(hop.host.clone(), hop.port as u32, "127.0.0.1".to_string(), 0)
            .await
            .map_err(|e| format!("通过上一级跳板连接「{}」失败：{e}", hop.name))?;
        let stream = channel.into_stream();
        let ep = format!("{}:{}", hop.host, hop.port);
        let obs: Arc<Mutex<Option<HostKeyObservation>>> = Arc::new(Mutex::new(None));
        let mut next = client::connect_stream(
            cfg.clone(),
            stream,
            make_handler(ep, known_hosts_file.clone(), obs.clone(), None),
        )
        .await
        .map_err(|e| format!("连接跳板机「{}」失败：{e}", hop.name))?;
        if let Err(e) = check_obs(&obs, &format!("跳板机「{}」", hop.name)) {
            let _ = next.disconnect(Disconnect::KeyExchangeFailed, "host key mismatch", "zh-CN").await;
            return Err(e);
        }
        authenticate_handle(&mut next, hop, saved_jump_secret(hop))
            .await
            .map_err(|e| format!("跳板机「{}」登录失败：{e}", hop.name))?;
        jump_handles.push(prev);
        prev = next;
    }

    let last = jump_chain.last().unwrap();
    let channel = prev
        .channel_open_direct_tcpip(profile.host.clone(), profile.port as u32, "127.0.0.1".to_string(), 0)
        .await
        .map_err(|e| format!("通过跳板机「{}」连接目标主机 {}:{} 失败：{e}", last.name, profile.host, profile.port))?;
    let stream = channel.into_stream();
    let ep = format!("{}:{}", profile.host, profile.port);
    let obs: Arc<Mutex<Option<HostKeyObservation>>> = Arc::new(Mutex::new(None));
    let mut target = client::connect_stream(
        cfg,
        stream,
        make_handler(ep, known_hosts_file.clone(), obs.clone(), forward_hub),
    )
    .await
    .map_err(|e| format!("通过跳板机连接目标主机失败：{e}"))?;
    let target_obs = match check_obs(&obs, "") {
        Ok(o) => o,
        Err(e) => {
            let _ = target.disconnect(Disconnect::KeyExchangeFailed, "host key mismatch", "zh-CN").await;
            return Err(e);
        }
    };
    authenticate_handle(&mut target, profile, secret).await?;
    jump_handles.push(prev);
    Ok(ConnectedSsh { handle: target, host_key: target_obs, jump_handles })
}

pub fn spawn_ssh_session(
    rt: &tokio::runtime::Handle,
    session_id: u64,
    profile: HostProfile,
    jump_chain: Vec<HostProfile>,
    secret: Option<String>,
    known_hosts_file: PathBuf,
    initial_cols: u32,
    initial_rows: u32,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) -> (mpsc::UnboundedSender<SshCmd>, Arc<SshShared>) {
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<SshCmd>();
    let shared = Arc::new(SshShared::new());
    let shared_task = shared.clone();

    rt.spawn(async move {
        let started = Instant::now();
        let connected = match connect_authenticated(
            &profile,
            secret,
            &jump_chain,
            known_hosts_file,
            (initial_cols, initial_rows),
            None,
        )
        .await
        {
            Ok(v) => v,
            Err(e) => {
                emit(&events, &repaint, AppEvent::SessionError { session_id, message: e });
                return;
            }
        };
        let host_key = connected.host_key.clone();
        let handle = connected.handle;
        let _jump_handles = connected.jump_handles;
        let latency_ms = started.elapsed().as_millis();
        let handle = Arc::new(handle);
        *shared_task.handle.lock().unwrap() = Some(SshHandle(handle.clone()));

        let channel = match handle.channel_open_session().await {
            Ok(c) => c,
            Err(e) => {
                emit(&events, &repaint, AppEvent::SessionError {
                    session_id,
                    message: format!("无法打开 SSH 会话通道：{e}"),
                });
                return;
            }
        };
        if let Err(e) = channel
            .request_pty(false, "xterm-256color", initial_cols, initial_rows, 0, 0, &[])
            .await
        {
            emit(&events, &repaint, AppEvent::SessionError {
                session_id,
                message: format!("申请伪终端失败：{e}"),
            });
            return;
        }
        if let Err(e) = channel.request_shell(false).await {
            emit(&events, &repaint, AppEvent::SessionError {
                session_id,
                message: format!("启动远程 Shell 失败：{e}"),
            });
            return;
        }
        emit(&events, &repaint, AppEvent::SessionConnected {
            session_id,
            latency_ms,
            host_key,
        });

        // 在独立通道上启动 SFTP 子系统
        {
            let handle_sftp = handle.clone();
            let events_sftp = events.clone();
            let repaint_sftp = repaint.clone();
            let shared_sftp = shared_task.clone();
            tokio::spawn(async move {
                let result: Result<SftpSession, String> = async {
                    let ch = handle_sftp
                        .channel_open_session()
                        .await
                        .map_err(|e| format!("打开 SFTP 通道失败：{e}"))?;
                    ch.request_subsystem(true, "sftp")
                        .await
                        .map_err(|e| format!("请求 SFTP 子系统失败：{e}"))?;
                    SftpSession::new(ch.into_stream())
                        .await
                        .map_err(|e| format!("初始化 SFTP 会话失败：{e}"))
                }
                .await;
                match result {
                    Ok(sftp) => {
                        let (tx, rx) = mpsc::unbounded_channel::<SftpCmd>();
                        *shared_sftp.sftp_tx.lock().unwrap() = Some(tx);
                        emit(&events_sftp, &repaint_sftp, AppEvent::SftpReady {
                            session_id,
                            ok: true,
                            error: None,
                        });
                        sftp_worker(session_id, sftp, rx, events_sftp, repaint_sftp).await;
                    }
                    Err(e) => {
                        emit(&events_sftp, &repaint_sftp, AppEvent::SftpReady {
                            session_id,
                            ok: false,
                            error: Some(e),
                        });
                    }
                }
            });
        }

        let (mut read_half, write_half) = channel.split();
        let mut exit_code: Option<u32> = None;

        loop {
            tokio::select! {
                msg = read_half.wait() => {
                    match msg {
                        Some(ChannelMsg::Data { data }) => {
                            emit(&events, &repaint, AppEvent::SessionData { session_id, data: data.to_vec() });
                        }
                        Some(ChannelMsg::ExtendedData { data, .. }) => {
                            emit(&events, &repaint, AppEvent::SessionData { session_id, data: data.to_vec() });
                        }
                        Some(ChannelMsg::ExitStatus { exit_status }) => {
                            exit_code = Some(exit_status);
                        }
                        Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => {
                            break;
                        }
                        _ => {}
                    }
                }
                cmd = cmd_rx.recv() => {
                    match cmd {
                        Some(SshCmd::Input(bytes)) => {
                            if !bytes.is_empty() {
                                let _ = write_half.data(&bytes[..]).await;
                            }
                        }
                        Some(SshCmd::Resize(cols, rows)) => {
                            let _ = write_half.window_change(cols as u32, rows as u32, 0, 0).await;
                        }
                        Some(SshCmd::Disconnect) | None => {
                            let _ = handle.disconnect(Disconnect::ByApplication, "closed by user", "zh-CN").await;
                            break;
                        }
                    }
                }
            }
        }
        *shared_task.handle.lock().unwrap() = None;
        *shared_task.sftp_tx.lock().unwrap() = None;
        emit(&events, &repaint, AppEvent::SessionClosed { session_id, exit_code });
    });

    (cmd_tx, shared)
}

fn join_remote(dir: &str, name: &str) -> String {
    if dir == "/" {
        format!("/{name}")
    } else {
        format!("{}/{}", dir.trim_end_matches('/'), name)
    }
}

fn normalize_remote(path: &str, home: &str) -> String {
    let raw = if path.is_empty() || path == "~" {
        home.to_string()
    } else if let Some(rest) = path.strip_prefix("~/") {
        join_remote(home, rest)
    } else {
        path.to_string()
    };
    let absolute = raw.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for seg in raw.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    let mut out = if absolute { "/".to_string() } else { String::new() };
    out.push_str(&parts.join("/"));
    if out.is_empty() {
        "/".to_string()
    } else {
        out
    }
}

fn parent_remote(path: &str) -> String {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) => "/".to_string(),
        Some(i) => trimmed[..i].to_string(),
        None => "/".to_string(),
    }
}

async fn collect_remote_dir(sftp: &SftpSession, target: &str) -> Result<Vec<RemoteEntry>, String> {
    let iter = sftp.read_dir(target).await.map_err(|e| format!("读取目录失败：{e}"))?;
    let mut entries: Vec<RemoteEntry> = Vec::new();
    for entry in iter {
        let name = entry.file_name();
        let meta = entry.metadata();
        let ft = entry.file_type();
        let is_dir = ft.is_dir();
        let is_symlink = ft.is_symlink();
        let modified = meta.modified().ok().map(|st| {
            let dt: chrono::DateTime<chrono::Local> = st.into();
            dt
        });
        let (modified_ts, modified_text) = match modified {
            Some(dt) => (Some(dt.timestamp()), dt.format("%Y-%m-%d %H:%M").to_string()),
            None => (None, "—".to_string()),
        };
        let perms = meta.permissions();
        let prefix = if is_dir { 'd' } else if is_symlink { 'l' } else { '-' };
        let permissions = format!("{prefix}{perms}");
        entries.push(RemoteEntry {
            path: join_remote(target, &name),
            name,
            is_dir,
            is_symlink,
            size: meta.len(),
            permissions,
            modified: modified_ts,
            modified_text,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

async fn sftp_worker(
    session_id: u64,
    sftp: SftpSession,
    mut rx: mpsc::UnboundedReceiver<SftpCmd>,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    let home = sftp
        .canonicalize(".")
        .await
        .unwrap_or_else(|_| "/".to_string());
    while let Some(cmd) = rx.recv().await {
        match cmd {
            SftpCmd::List(path) => {
                if path == "__PARENT__" {
                    continue;
                }
                let target = normalize_remote(&path, &home);
                match collect_remote_dir(&sftp, &target).await {
                    Ok(entries) => {
                        emit(&events, &repaint, AppEvent::SftpListing {
                            session_id,
                            path: target,
                            entries,
                            error: None,
                        });
                    }
                    Err(e) => {
                        emit(&events, &repaint, AppEvent::SftpListing {
                            session_id,
                            path: target,
                            entries: Vec::new(),
                            error: Some(e),
                        });
                    }
                }
            }
            SftpCmd::Mkdir(path) => {
                let target = normalize_remote(&path, &home);
                match sftp.create_dir(target.as_str()).await {
                    Ok(_) => emit(&events, &repaint, AppEvent::SftpOpDone {
                        session_id,
                        message: Some(format!("已创建文件夹 {}", target)),
                        error: None,
                    }),
                    Err(e) => emit(&events, &repaint, AppEvent::SftpOpDone {
                        session_id,
                        message: None,
                        error: Some(format!("创建文件夹失败：{e}")),
                    }),
                }
            }
            SftpCmd::Delete { path, is_dir } => {
                let target = normalize_remote(&path, &home);
                let res = if is_dir {
                    sftp.remove_dir(target.as_str()).await
                } else {
                    sftp.remove_file(target.as_str()).await
                };
                match res {
                    Ok(_) => emit(&events, &repaint, AppEvent::SftpOpDone {
                        session_id,
                        message: Some(format!("已删除 {}", target)),
                        error: None,
                    }),
                    Err(e) => emit(&events, &repaint, AppEvent::SftpOpDone {
                        session_id,
                        message: None,
                        error: Some(format!("删除失败：{e}")),
                    }),
                }
            }
            SftpCmd::Rename { old, new } => {
                let from = normalize_remote(&old, &home);
                let to = normalize_remote(&new, &home);
                match sftp.rename(from.as_str(), to.as_str()).await {
                    Ok(_) => emit(&events, &repaint, AppEvent::SftpOpDone {
                        session_id,
                        message: Some(format!("已重命名为 {}", to)),
                        error: None,
                    }),
                    Err(e) => emit(&events, &repaint, AppEvent::SftpOpDone {
                        session_id,
                        message: None,
                        error: Some(format!("重命名失败：{e}")),
                    }),
                }
            }
            SftpCmd::Download { transfer_id, remote, local, name, size_hint } => {
                let target = normalize_remote(&remote, &home);
                let res: Result<(u64, u64), String> = async {
                    let mut file = sftp
                        .open(target.as_str())
                        .await
                        .map_err(|e| format!("打开远端文件失败：{e}"))?;
                    let total = file
                        .metadata()
                        .await
                        .ok()
                        .map(|m| m.len())
                        .filter(|n| *n > 0)
                        .unwrap_or(size_hint);
                    if let Some(parent) = Path::new(&local).parent() {
                        let _ = tokio::fs::create_dir_all(parent).await;
                    }
                    // 断点续传：本地存在未完成的同名文件时，从已下载位置继续
                    let mut done: u64 = 0;
                    if let Ok(md) = tokio::fs::metadata(&local).await {
                        if md.is_file() && md.len() > 0 && md.len() < total {
                            done = md.len();
                            if file.seek(std::io::SeekFrom::Start(done)).await.is_err() {
                                done = 0;
                                let _ = file.seek(std::io::SeekFrom::Start(0)).await;
                            }
                        }
                    }
                    let mut out = if done > 0 {
                        tokio::fs::OpenOptions::new().append(true).open(&local).await
                            .map_err(|e| format!("打开本地文件失败：{e}"))?
                    } else {
                        tokio::fs::File::create(&local).await
                            .map_err(|e| format!("创建本地文件失败：{e}"))?
                    };
                    let mut buf = vec![0u8; 65536];
                    let mut last_emit = Instant::now();
                    let started = Instant::now();
                    loop {
                        let n = file
                            .read(&mut buf)
                            .await
                            .map_err(|e| format!("读取远端文件失败：{e}"))?;
                        if n == 0 {
                            break;
                        }
                        out.write_all(&buf[..n])
                            .await
                            .map_err(|e| format!("写入本地文件失败：{e}"))?;
                        done += n as u64;
                        if last_emit.elapsed() >= Duration::from_millis(80) {
                            let secs = started.elapsed().as_secs_f64().max(0.001);
                            emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                                id: transfer_id,
                                session_id,
                                name: name.clone(),
                                direction: "下载".into(),
                                local_path: local.clone(),
                                remote_path: target.clone(),
                                total,
                                done,
                                state: TransferState::Running,
                                speed_bps: done as f64 / secs,
                                message: String::new(),
                            }));
                            last_emit = Instant::now();
                        }
                    }
                    out.flush().await.ok();
                    Ok((total, done))
                }
                .await;
                match res {
                    Ok((total, done)) => emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                        id: transfer_id,
                        session_id,
                        name,
                        direction: "下载".into(),
                        local_path: local.clone(),
                        remote_path: target,
                        total: total.max(done),
                        done,
                        state: TransferState::Done,
                        speed_bps: 0.0,
                        message: format!("已保存到 {local}"),
                    })),
                    Err(e) => emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                        id: transfer_id,
                        session_id,
                        name,
                        direction: "下载".into(),
                        local_path: local,
                        remote_path: target,
                        total: size_hint,
                        done: 0,
                        state: TransferState::Failed(e.clone()),
                        speed_bps: 0.0,
                        message: e,
                    })),
                }
            }
            SftpCmd::Upload { transfer_id, local, remote_dir, name } => {
                let dir = normalize_remote(&remote_dir, &home);
                let target = join_remote(&dir, &name);
                let res: Result<(u64, u64), String> = async {
                    let mut input = tokio::fs::File::open(&local)
                        .await
                        .map_err(|e| format!("打开本地文件失败：{e}"))?;
                    let total = input.metadata().await.map(|m| m.len()).unwrap_or(0);
                    // 断点续传：远端已存在未完成文件时从已上传位置继续
                    let mut done: u64 = 0;
                    if let Ok(md) = sftp.metadata(target.as_str()).await {
                        let len = md.len();
                        if len > 0 && len < total {
                            done = len;
                        }
                    }
                    let mut file = if done > 0 {
                        let f = sftp.open_with_flags(target.as_str(), OpenFlags::WRITE).await
                            .map_err(|e| format!("打开远端文件失败：{e}"))?;
                        input.seek(std::io::SeekFrom::Start(done)).await
                            .map_err(|e| format!("定位本地文件失败：{e}"))?;
                        f
                    } else {
                        sftp.create(target.as_str()).await
                            .map_err(|e| format!("创建远端文件失败：{e}"))?
                    };
                    if done > 0 {
                        if file.seek(std::io::SeekFrom::Start(done)).await.is_err() {
                            done = 0;
                            file = sftp.create(target.as_str()).await.map_err(|e| format!("创建远端文件失败：{e}"))?;
                            input.seek(std::io::SeekFrom::Start(0)).await.ok();
                        }
                    }
                    let mut buf = vec![0u8; 65536];
                    let mut last_emit = Instant::now();
                    let started = Instant::now();
                    loop {
                        let n = input
                            .read(&mut buf)
                            .await
                            .map_err(|e| format!("读取本地文件失败：{e}"))?;
                        if n == 0 {
                            break;
                        }
                        file.write_all(&buf[..n])
                            .await
                            .map_err(|e| format!("写入远端文件失败：{e}"))?;
                        done += n as u64;
                        if last_emit.elapsed() >= Duration::from_millis(80) {
                            let secs = started.elapsed().as_secs_f64().max(0.001);
                            emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                                id: transfer_id,
                                session_id,
                                name: name.clone(),
                                direction: "上传".into(),
                                local_path: local.clone(),
                                remote_path: target.clone(),
                                total,
                                done,
                                state: TransferState::Running,
                                speed_bps: done as f64 / secs,
                                message: String::new(),
                            }));
                            last_emit = Instant::now();
                        }
                    }
                    file.flush().await.ok();
                    let _ = file.shutdown().await;
                    Ok((total, done))
                }
                .await;
                match res {
                    Ok((total, done)) => emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                        id: transfer_id,
                        session_id,
                        name,
                        direction: "上传".into(),
                        local_path: local,
                        remote_path: target.clone(),
                        total: total.max(done),
                        done,
                        state: TransferState::Done,
                        speed_bps: 0.0,
                        message: format!("已上传到 {target}"),
                    })),
                    Err(e) => emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                        id: transfer_id,
                        session_id,
                        name,
                        direction: "上传".into(),
                        local_path: local,
                        remote_path: target,
                        total: 0,
                        done: 0,
                        state: TransferState::Failed(e.clone()),
                        speed_bps: 0.0,
                        message: e,
                    })),
                }
            }
            SftpCmd::DeleteMany { items } => {
                let total = items.len();
                let mut ok = 0usize;
                let mut errors: Vec<String> = Vec::new();
                for (path, is_dir) in items {
                    let target = normalize_remote(&path, &home);
                    let res = if is_dir {
                        sftp.remove_dir(target.as_str()).await
                    } else {
                        sftp.remove_file(target.as_str()).await
                    };
                    match res {
                        Ok(_) => ok += 1,
                        Err(e) => {
                            if errors.len() < 3 {
                                errors.push(format!("{}：{e}", target.rsplit('/').next().unwrap_or(&target)));
                            }
                        }
                    }
                }
                if errors.is_empty() {
                    emit(&events, &repaint, AppEvent::SftpOpDone {
                        session_id,
                        message: Some(format!("已删除 {ok} 项")),
                        error: None,
                    });
                } else {
                    emit(&events, &repaint, AppEvent::SftpOpDone {
                        session_id,
                        message: None,
                        error: Some(format!("已删除 {ok}/{total} 项，{} 项失败（{}）", total - ok, errors.join("；"))),
                    });
                }
            }
            SftpCmd::Search { request_id, root, query } => {
                let base = normalize_remote(&root, &home);
                let q = query.trim().to_lowercase();
                let res: Result<(Vec<RemoteEntry>, bool), String> = async {
                    if q.is_empty() {
                        return Err("请输入要搜索的文件名关键字".to_string());
                    }
                    let fut = async {
                        let mut queue: VecDeque<(String, usize)> = VecDeque::new();
                        queue.push_back((base.clone(), 0usize));
                        let mut results: Vec<RemoteEntry> = Vec::new();
                        let mut visited = 0usize;
                        let mut truncated = false;
                        while let Some((dir, depth)) = queue.pop_front() {
                            if visited >= 2000 || results.len() >= 300 {
                                truncated = true;
                                break;
                            }
                            visited += 1;
                            let entries = match collect_remote_dir(&sftp, &dir).await {
                                Ok(e) => e,
                                Err(e) => {
                                    if dir == base {
                                        return Err(e);
                                    }
                                    continue;
                                }
                            };
                            for entry in entries {
                                if entry.name.to_lowercase().contains(&q) {
                                    if results.len() >= 300 {
                                        truncated = true;
                                        break;
                                    }
                                    results.push(entry.clone());
                                }
                                if entry.is_dir && !entry.is_symlink && depth < 10 {
                                    if queue.len() >= 2000 {
                                        truncated = true;
                                        continue;
                                    }
                                    queue.push_back((entry.path.clone(), depth + 1));
                                }
                            }
                        }
                        Ok((results, truncated))
                    };
                    match tokio::time::timeout(Duration::from_secs(25), fut).await {
                        Ok(r) => r,
                        Err(_) => Err("搜索超时（目录层级较多或目录数量过大）".to_string()),
                    }
                }
                .await;
                match res {
                    Ok((results, truncated)) => emit(&events, &repaint, AppEvent::SftpSearchDone {
                        request_id,
                        session_id,
                        root: base,
                        query,
                        results,
                        truncated,
                        error: None,
                    }),
                    Err(e) => emit(&events, &repaint, AppEvent::SftpSearchDone {
                        request_id,
                        session_id,
                        root: base,
                        query,
                        results: Vec::new(),
                        truncated: false,
                        error: Some(e),
                    }),
                }
            }
            SftpCmd::ListRemote { request_id, path } => {
                let target = normalize_remote(&path, &home);
                match collect_remote_dir(&sftp, &target).await {
                    Ok(entries) => emit(&events, &repaint, AppEvent::RemoteDirListing {
                        request_id,
                        session_id,
                        path: target,
                        entries,
                        error: None,
                    }),
                    Err(e) => emit(&events, &repaint, AppEvent::RemoteDirListing {
                        request_id,
                        session_id,
                        path: target,
                        entries: Vec::new(),
                        error: Some(e),
                    }),
                }
            }
            SftpCmd::ReadTextFile { request_id, path } => {
                let target = normalize_remote(&path, &home);
                let res: Result<String, String> = async {
                    let mut file = sftp
                        .open(target.as_str())
                        .await
                        .map_err(|e| format!("打开远端文件失败：{e}"))?;
                    let size = file.metadata().await.ok().map(|m| m.len()).unwrap_or(0);
                    if size > 4 * 1024 * 1024 {
                        return Err(format!("文件超过 4 MB（{}），内置编辑器暂不打开大文件", size));
                    }
                    let mut buf = Vec::with_capacity(size.min(1024 * 1024) as usize);
                    file.read_to_end(&mut buf)
                        .await
                        .map_err(|e| format!("读取远端文件失败：{e}"))?;
                    if buf.len() > 4 * 1024 * 1024 {
                        return Err("文件超过 4 MB，内置编辑器暂不打开大文件".into());
                    }
                    if buf.iter().take(8192).any(|b| *b == 0) {
                        return Err("检测到二进制内容，无法以文本方式打开".into());
                    }
                    Ok(String::from_utf8_lossy(&buf).to_string())
                }
                .await;
                match res {
                    Ok(content) => emit(&events, &repaint, AppEvent::RemoteFileLoaded {
                        request_id,
                        session_id,
                        path: target,
                        content: Some(content),
                        error: None,
                    }),
                    Err(e) => emit(&events, &repaint, AppEvent::RemoteFileLoaded {
                        request_id,
                        session_id,
                        path: target,
                        content: None,
                        error: Some(e),
                    }),
                }
            }
            SftpCmd::WriteTextFile { request_id, path, content, create } => {
                let target = normalize_remote(&path, &home);
                let res: Result<(), String> = async {
                    if create {
                        if sftp.metadata(target.as_str()).await.is_ok() {
                            return Err("同名文件已存在，请更换文件名".into());
                        }
                    }
                    let mut file = sftp
                        .create(target.as_str())
                        .await
                        .map_err(|e| format!("{}失败：{e}", if create { "创建远端文件" } else { "打开远端文件" }))?;
                    file.write_all(content.as_bytes())
                        .await
                        .map_err(|e| format!("写入远端文件失败：{e}"))?;
                    file.flush().await.ok();
                    let _ = file.shutdown().await;
                    Ok(())
                }
                .await;
                match res {
                    Ok(()) => emit(&events, &repaint, AppEvent::RemoteFileSaved {
                        request_id,
                        session_id,
                        path: target,
                        created: create,
                        error: None,
                    }),
                    Err(e) => emit(&events, &repaint, AppEvent::RemoteFileSaved {
                        request_id,
                        session_id,
                        path: target,
                        created: create,
                        error: Some(e),
                    }),
                }
            }
            SftpCmd::Chmod { paths, mode, recursive } => {
                let targets: Vec<String> = paths.iter().map(|p| normalize_remote(p, &home)).collect();
                let res: Result<(usize, Vec<String>), String> = async {
                    let mut ok = 0usize;
                    let mut errs: Vec<String> = Vec::new();
                    let mut queue: VecDeque<String> = VecDeque::new();
                    for t in targets { queue.push_back(t); }
                    let mut guard = 0usize;
                    while let Some(path) = queue.pop_front() {
                        guard += 1;
                        if guard > 5000 { break; }
                        match chmod_one(&sftp, &path, mode).await {
                            Ok(is_dir) => {
                                ok += 1;
                                if recursive && is_dir {
                                    if let Ok(entries) = collect_remote_dir(&sftp, &path).await {
                                        for e in entries {
                                            if e.is_dir && !e.is_symlink { queue.push_back(e.path); }
                                            else if !e.is_dir { queue.push_back(e.path); }
                                        }
                                    }
                                }
                            }
                            Err(e) => {
                                if errs.len() < 3 { errs.push(format!("{}：{e}", path.rsplit('/').next().unwrap_or(&path))); }
                            }
                        }
                    }
                    Ok((ok, errs))
                }.await;
                match res {
                    Ok((ok, errs)) => {
                        let mode_txt = format!("{:04o}", mode);
                        if errs.is_empty() {
                            emit(&events, &repaint, AppEvent::SftpOpDone { session_id, message: Some(format!("已将 {ok} 项权限修改为 {mode_txt}")), error: None });
                        } else {
                            emit(&events, &repaint, AppEvent::SftpOpDone { session_id, message: None, error: Some(format!("已修改 {ok} 项，失败 {} 项（{}）", errs.len(), errs.join("；"))) });
                        }
                    }
                    Err(e) => emit(&events, &repaint, AppEvent::SftpOpDone { session_id, message: None, error: Some(e) }),
                }
            }
            SftpCmd::UploadDir { transfer_id, local_dir, remote_dir, name } => {
                let dir = normalize_remote(&remote_dir, &home);
                let root_name = name.clone();
                let res: Result<(u64, u64), String> = async {
                    let base = PathBuf::from(&local_dir);
                    if !base.is_dir() {
                        return Err(format!("本地目录不存在或不是文件夹：{local_dir}"));
                    }
                    let mut files: Vec<(PathBuf, String, u64)> = Vec::new();
                    let mut stack: Vec<(PathBuf, String)> = vec![(base.clone(), String::new())];
                    let mut dirs: Vec<String> = Vec::new();
                    while let Some((d, rel)) = stack.pop() {
                        if files.len() > 5000 { break; }
                        let rd = std::fs::read_dir(&d).map_err(|e| format!("读取本地目录失败：{e}"))?;
                        for item in rd.flatten() {
                            let p = item.path();
                            let nm = item.file_name().to_string_lossy().to_string();
                            let r = if rel.is_empty() { nm.clone() } else { format!("{rel}/{nm}") };
                            if p.is_dir() {
                                dirs.push(r.clone());
                                stack.push((p, r));
                            } else if p.is_file() {
                                let sz = item.metadata().map(|m| m.len()).unwrap_or(0);
                                files.push((p, r, sz));
                            }
                        }
                    }
                    let root_remote = join_remote(&dir, &root_name);
                    sftp_ensure_dir(&sftp, &root_remote).await?;
                    for d in &dirs { let _ = sftp_ensure_dir(&sftp, &join_remote(&root_remote, d)).await; }
                    let total: u64 = files.iter().map(|f| f.2).sum();
                    let mut done: u64 = 0;
                    let started = Instant::now();
                    for (idx, (lp, rel, _sz)) in files.iter().enumerate() {
                        let target = join_remote(&root_remote, rel);
                        if let Some(parent) = parent_path_str(&target) { let _ = sftp_ensure_dir(&sftp, &parent).await; }
                        let n = sftp_upload_one(&sftp, lp, &target).await?;
                        done += n;
                        let secs = started.elapsed().as_secs_f64().max(0.001);
                        emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                            id: transfer_id, session_id, name: format!("{root_name}（{}/{} 文件）", idx + 1, files.len()),
                            direction: "上传".into(), local_path: local_dir.clone(), remote_path: target,
                            total: total.max(done), done, state: TransferState::Running, speed_bps: done as f64 / secs, message: String::new(),
                        }));
                    }
                    Ok((total, done))
                }.await;
                match res {
                    Ok((total, done)) => emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                        id: transfer_id, session_id, name: name.clone(), direction: "上传".into(),
                        local_path: local_dir, remote_path: join_remote(&dir, &root_name), total: total.max(done), done,
                        state: TransferState::Done, speed_bps: 0.0, message: format!("目录 {root_name} 已上传（{done} 字节）"),
                    })),
                    Err(e) => emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                        id: transfer_id, session_id, name: name.clone(), direction: "上传".into(),
                        local_path: local_dir, remote_path: dir, total: 0, done: 0, state: TransferState::Failed(e.clone()), speed_bps: 0.0, message: e,
                    })),
                }
            }
            SftpCmd::DownloadDir { transfer_id, remote, local, name } => {
                let root = normalize_remote(&remote, &home);
                let root_name = name.clone();
                let res: Result<(u64, u64), String> = async {
                    let mut queue: VecDeque<(String, String)> = VecDeque::new();
                    queue.push_back((root.clone(), local.clone()));
                    let mut files: Vec<(String, String, u64)> = Vec::new();
                    let mut visited = 0usize;
                    while let Some((rdir, ldir)) = queue.pop_front() {
                        visited += 1;
                        if visited > 2000 || files.len() > 5000 { break; }
                        let entries = collect_remote_dir(&sftp, &rdir).await?;
                        let _ = tokio::fs::create_dir_all(&ldir).await;
                        for e in entries {
                            let dst = Path::new(&ldir).join(&e.name);
                            if e.is_dir && !e.is_symlink {
                                queue.push_back((e.path.clone(), dst.to_string_lossy().to_string()));
                            } else if !e.is_dir {
                                files.push((e.path.clone(), dst.to_string_lossy().to_string(), e.size));
                            }
                        }
                    }
                    let total: u64 = files.iter().map(|f| f.2).sum();
                    let mut done: u64 = 0;
                    let started = Instant::now();
                    for (idx, (rp, lp, _sz)) in files.iter().enumerate() {
                        if let Some(parent) = Path::new(lp).parent() { let _ = tokio::fs::create_dir_all(parent).await; }
                        let n = sftp_download_one(&sftp, rp, lp).await?;
                        done += n;
                        let secs = started.elapsed().as_secs_f64().max(0.001);
                        emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                            id: transfer_id, session_id, name: format!("{root_name}（{}/{} 文件）", idx + 1, files.len()),
                            direction: "下载".into(), local_path: local.clone(), remote_path: rp.clone(),
                            total: total.max(done), done, state: TransferState::Running, speed_bps: done as f64 / secs, message: String::new(),
                        }));
                    }
                    Ok((total, done))
                }.await;
                match res {
                    Ok((total, done)) => emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                        id: transfer_id, session_id, name: name.clone(), direction: "下载".into(),
                        local_path: local.clone(), remote_path: root.clone(), total: total.max(done), done,
                        state: TransferState::Done, speed_bps: 0.0, message: format!("目录 {root_name} 已保存到 {local}"),
                    })),
                    Err(e) => emit(&events, &repaint, AppEvent::TransferUpdate(TransferItem {
                        id: transfer_id, session_id, name: name.clone(), direction: "下载".into(),
                        local_path: local, remote_path: root, total: 0, done: 0, state: TransferState::Failed(e.clone()), speed_bps: 0.0, message: e,
                    })),
                }
            }
            SftpCmd::Sha256 { request_id, paths } => {
                let targets: Vec<String> = paths.iter().map(|p| normalize_remote(p, &home)).collect();
                let res: Result<String, String> = async {
                    let mut lines: Vec<String> = Vec::new();
                    for t in &targets {
                        match sha256_remote(&sftp, t).await {
                            Ok((size, hex)) => lines.push(format!("{hex}  {t}  （{} 字节）", size)),
                            Err(e) => lines.push(format!("计算失败  {t}  （{e}）")),
                        }
                    }
                    Ok(lines.join("\n"))
                }.await;
                match res {
                    Ok(content) => emit(&events, &repaint, AppEvent::LogData { request_id, content: Some(content), error: None }),
                    Err(e) => emit(&events, &repaint, AppEvent::LogData { request_id, content: None, error: Some(e) }),
                }
            }
            SftpCmd::Preview { request_id, path } => {
                let target = normalize_remote(&path, &home);
                let name = target.rsplit('/').next().unwrap_or("preview").to_string();
                let res: Result<Vec<u8>, String> = async {
                    let mut file = sftp.open(target.as_str()).await.map_err(|e| format!("打开远端文件失败：{e}"))?;
                    let size = file.metadata().await.ok().map(|m| m.len()).unwrap_or(0);
                    if size > 30 * 1024 * 1024 { return Err("文件超过 30 MB，无法在线预览".into()); }
                    let mut buf = Vec::with_capacity(size.min(4 * 1024 * 1024) as usize);
                    file.read_to_end(&mut buf).await.map_err(|e| format!("读取远端文件失败：{e}"))?;
                    Ok(buf)
                }.await;
                match res {
                    Ok(data) => emit(&events, &repaint, AppEvent::SftpPreview { request_id, session_id, path: target, name, data: Some(data), error: None }),
                    Err(e) => emit(&events, &repaint, AppEvent::SftpPreview { request_id, session_id, path: target, name, data: None, error: Some(e) }),
                }
            }
        }
    }
}

async fn chmod_one(sftp: &SftpSession, path: &str, mode: u32) -> Result<bool, String> {
    let md = sftp.metadata(path).await.map_err(|e| e.to_string())?;
    let type_bits = md.permissions.unwrap_or(0) & 0o170000;
    let is_dir = md.is_dir();
    let attrs = FileAttributes {
        size: None, uid: None, user: None, gid: None, group: None,
        permissions: Some(type_bits | (mode & 0o7777)),
        atime: None, mtime: None,
    };
    sftp.set_metadata(path, attrs).await.map_err(|e| e.to_string())?;
    Ok(is_dir)
}

fn parent_path_str(path: &str) -> Option<String> {
    if path == "/" { return None; }
    Some(parent_remote(path))
}

async fn sftp_ensure_dir(sftp: &SftpSession, path: &str) -> Result<(), String> {
    if path == "/" || path.is_empty() { return Ok(()); }
    if sftp.metadata(path).await.is_ok() { return Ok(()); }
    let mut cur = String::new();
    for seg in path.split('/') {
        if seg.is_empty() { continue; }
        cur.push('/');
        cur.push_str(seg);
        if sftp.metadata(cur.as_str()).await.is_err() {
            let _ = sftp.create_dir(cur.as_str()).await;
        }
    }
    Ok(())
}

async fn sftp_upload_one(sftp: &SftpSession, local: &Path, target: &str) -> Result<u64, String> {
    let mut input = tokio::fs::File::open(local).await.map_err(|e| format!("打开本地文件失败：{e}"))?;
    let total = input.metadata().await.map(|m| m.len()).unwrap_or(0);
    let mut done = 0u64;
    if let Ok(md) = sftp.metadata(target).await {
        let len = md.len();
        if len > 0 && len < total { done = len; }
    }
    let mut file = if done > 0 {
        let f = sftp.open_with_flags(target, OpenFlags::WRITE).await.map_err(|e| format!("打开远端文件失败：{e}"))?;
        input.seek(std::io::SeekFrom::Start(done)).await.map_err(|e| e.to_string())?;
        f
    } else {
        sftp.create(target).await.map_err(|e| format!("创建远端文件失败：{e}"))?
    };
    if done > 0 && file.seek(std::io::SeekFrom::Start(done)).await.is_err() {
        done = 0;
        input.seek(std::io::SeekFrom::Start(0)).await.ok();
        file = sftp.create(target).await.map_err(|e| format!("创建远端文件失败：{e}"))?;
    }
    let mut buf = vec![0u8; 65536];
    loop {
        let n = input.read(&mut buf).await.map_err(|e| format!("读取本地文件失败：{e}"))?;
        if n == 0 { break; }
        file.write_all(&buf[..n]).await.map_err(|e| format!("写入远端文件失败：{e}"))?;
        done += n as u64;
    }
    file.flush().await.ok();
    let _ = file.shutdown().await;
    Ok(done)
}

async fn sftp_download_one(sftp: &SftpSession, remote: &str, local: &str) -> Result<u64, String> {
    let mut file = sftp.open(remote).await.map_err(|e| format!("打开远端文件失败：{e}"))?;
    let total = file.metadata().await.ok().map(|m| m.len()).unwrap_or(0);
    let mut done = 0u64;
    if let Ok(md) = tokio::fs::metadata(local).await {
        if md.is_file() && md.len() > 0 && md.len() < total { done = md.len(); }
    }
    if done > 0 && file.seek(std::io::SeekFrom::Start(done)).await.is_err() { done = 0; }
    let mut out = if done > 0 {
        tokio::fs::OpenOptions::new().append(true).open(local).await.map_err(|e| format!("打开本地文件失败：{e}"))?
    } else {
        tokio::fs::File::create(local).await.map_err(|e| format!("创建本地文件失败：{e}"))?
    };
    let mut buf = vec![0u8; 65536];
    loop {
        let n = file.read(&mut buf).await.map_err(|e| format!("读取远端文件失败：{e}"))?;
        if n == 0 { break; }
        out.write_all(&buf[..n]).await.map_err(|e| format!("写入本地文件失败：{e}"))?;
        done += n as u64;
    }
    out.flush().await.ok();
    Ok(done)
}

async fn sha256_remote(sftp: &SftpSession, path: &str) -> Result<(u64, String), String> {
    let mut file = sftp.open(path).await.map_err(|e| format!("打开文件失败：{e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 65536];
    let mut size = 0u64;
    loop {
        let n = file.read(&mut buf).await.map_err(|e| format!("读取文件失败：{e}"))?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
        size += n as u64;
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(64);
    for b in digest { hex.push_str(&format!("{b:02x}")); }
    Ok((size, hex))
}

pub fn parent_of_remote(path: &str) -> String {
    parent_remote(path)
}

// ------------------------- 监控采集 -------------------------

fn monitor_command() -> String {
    r#"sh -c '
. /etc/os-release 2>/dev/null
echo "OS=${PRETTY_NAME:-Unknown}"
echo "HOST=$(hostname 2>/dev/null)"
echo "KERNEL=$(uname -r 2>/dev/null)"
echo "CORES=$(nproc 2>/dev/null || grep -c ^processor /proc/cpuinfo 2>/dev/null)"
echo "UPTIME=$(cut -d. -f1 /proc/uptime 2>/dev/null)"
echo "LOAD=$(cut -d" " -f1-3 /proc/loadavg 2>/dev/null)"
echo "CPU1=$(grep "^cpu " /proc/stat 2>/dev/null)"
sleep 0.2
echo "CPU2=$(grep "^cpu " /proc/stat 2>/dev/null)"
echo "MEM=$(free -b 2>/dev/null | awk "/^Mem:/{print \$2, \$3, \$7}")"
echo "SWAP=$(free -b 2>/dev/null | awk "/^Swap:/{print \$2, \$3}")"
echo "DISK=$(df -P -B1 / 2>/dev/null | awk "NR==2{print \$2, \$3, \$5, \$6}")"
echo "NET=$(awk "NR>2{rx+=\$2; tx+=\$10} END{print rx+0, tx+0}" /proc/net/dev 2>/dev/null)"
echo "PROC=$(ls -d /proc/[0-9]* 2>/dev/null | wc -l)"
echo "DISKS=$(df -P -B1 2>/dev/null | awk "NR>1{printf \"%s|%s|%s|%s|%s|%s;\", \$1, \$2, \$3, \$4, \$5, \$6}")"
echo "NETS=$(awk "NR>2{printf \"%s|%s|%s;\", \$1, \$2, \$10}" /proc/net/dev 2>/dev/null)"
'"#.trim().to_string()
}

pub fn parse_monitor(output: &str) -> Result<MonitorStats, String> {
    let mut stats = MonitorStats {
        sampled_at: now_ts(),
        ..Default::default()
    };
    let mut cpu1: Vec<u64> = Vec::new();
    let mut cpu2: Vec<u64> = Vec::new();
    let mut got_disk = false;
    let mut got_mem = false;

    for line in output.lines() {
        let line = line.trim();
        let Some((key, val)) = line.split_once('=') else { continue };
        let val = val.trim();
        match key {
            "OS" => stats.os_name = val.to_string(),
            "HOST" => stats.hostname = val.to_string(),
            "KERNEL" => stats.kernel = val.to_string(),
            "CORES" => stats.cores = val.parse().unwrap_or(0),
            "UPTIME" => stats.uptime_secs = val.split('.').next().unwrap_or("0").parse().unwrap_or(0),
            "LOAD" => {
                let p: Vec<f32> = val.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if p.len() >= 3 {
                    stats.load1 = p[0];
                    stats.load5 = p[1];
                    stats.load15 = p[2];
                }
            }
            "CPU1" => {
                cpu1 = val
                    .split_whitespace()
                    .skip(1)
                    .filter_map(|x| x.parse::<u64>().ok())
                    .collect();
            }
            "CPU2" => {
                cpu2 = val
                    .split_whitespace()
                    .skip(1)
                    .filter_map(|x| x.parse::<u64>().ok())
                    .collect();
            }
            "MEM" => {
                let p: Vec<u64> = val.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if p.len() >= 3 {
                    stats.mem_total = p[0];
                    stats.mem_used = p[1];
                    stats.mem_available = p[2];
                    got_mem = true;
                }
            }
            "SWAP" => {
                let p: Vec<u64> = val.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if p.len() >= 2 {
                    stats.swap_total = p[0];
                    stats.swap_used = p[1];
                }
            }
            "DISK" => {
                let p: Vec<&str> = val.split_whitespace().collect();
                if p.len() >= 3 {
                    stats.disk_total = p[0].parse().unwrap_or(0);
                    stats.disk_used = p[1].parse().unwrap_or(0);
                    stats.disk_percent = p[2].trim_end_matches('%').parse().unwrap_or(0.0);
                    stats.disk_mount = p.get(3).copied().unwrap_or("/").to_string();
                    got_disk = true;
                }
            }
            "NET" => {
                let p: Vec<u64> = val.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                if p.len() >= 2 {
                    stats.net_rx = p[0];
                    stats.net_tx = p[1];
                }
            }
            "PROC" => stats.processes = val.parse().unwrap_or(0),
            "DISKS" => {
                for item in val.split(';') {
                    let p: Vec<&str> = item.split('|').collect();
                    if p.len() >= 6 {
                        if let (Ok(total), Ok(used)) = (p[1].parse::<u64>(), p[2].parse::<u64>()) {
                            if total == 0 { continue; }
                            stats.disks.push(DiskPart {
                                device: p[0].to_string(),
                                total,
                                used,
                                percent: p[4].trim_end_matches('%').parse().unwrap_or(0.0),
                                mount: p[5].to_string(),
                                fs_type: String::new(),
                            });
                        }
                    }
                }
            }
            "NETS" => {
                for item in val.split(';') {
                    let p: Vec<&str> = item.split('|').collect();
                    if p.len() >= 3 {
                        let name = p[0].trim_end_matches(':').to_string();
                        if name == "lo" || name.is_empty() { continue; }
                        let rx = p[1].trim().parse::<u64>().unwrap_or(0);
                        let tx = p[2].trim().parse::<u64>().unwrap_or(0);
                        stats.nets.push(NetIf { name, rx, tx, rx_rate: 0.0, tx_rate: 0.0 });
                    }
                }
            }
            _ => {}
        }
    }

    if !got_mem || !got_disk {
        return Err("主机未返回完整的 Linux 监控指标（系统监控目前支持 Linux 主机）".to_string());
    }
    if cpu1.len() >= 4 && cpu2.len() >= 4 {
        let sum = |v: &Vec<u64>| -> f64 {
            v.iter().take(8).sum::<u64>() as f64
        };
        let idle = |v: &Vec<u64>| -> f64 {
            *v.get(3).unwrap_or(&0) as f64 + *v.get(4).unwrap_or(&0) as f64
        };
        let dt = sum(&cpu2) - sum(&cpu1);
        let di = idle(&cpu2) - idle(&cpu1);
        if dt > 0.0 {
            stats.cpu_percent = (((dt - di) / dt) * 100.0).clamp(0.0, 100.0) as f32;
        }
    }
    if stats.disk_percent <= 0.0 && stats.disk_total > 0 {
        stats.disk_percent = (stats.disk_used as f64 / stats.disk_total as f64 * 100.0) as f32;
    }
    Ok(stats)
}

pub fn fetch_monitor(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let command = monitor_command();
        let result: Result<String, String> = async {
            let mut channel = handle
                .0
                .channel_open_session()
                .await
                .map_err(|e| format!("打开监控通道失败：{e}"))?;
            channel
                .exec(true, command.into_bytes())
                .await
                .map_err(|e| format!("执行监控命令失败：{e}"))?;
            let collect = async {
                let mut out = String::new();
                while let Some(msg) = channel.wait().await {
                    match msg {
                        ChannelMsg::Data { data } => out.push_str(&String::from_utf8_lossy(&data)),
                        ChannelMsg::ExtendedData { data, .. } => out.push_str(&String::from_utf8_lossy(&data)),
                        ChannelMsg::Eof | ChannelMsg::Close => break,
                        _ => {}
                    }
                }
                out
            };
            tokio::time::timeout(Duration::from_secs(8), collect)
                .await
                .map_err(|_| "采集监控指标超时".to_string())
        }
        .await;
        match result {
            Ok(out) => match parse_monitor(&out) {
                Ok(stats) => emit(&events, &repaint, AppEvent::MonitorData { session_id, stats }),
                Err(e) => emit(&events, &repaint, AppEvent::MonitorError { session_id, error: e }),
            },
            Err(e) => emit(&events, &repaint, AppEvent::MonitorError { session_id, error: e }),
        }
    });
}

pub fn parse_processes(output: &str) -> Vec<ProcessInfo> {
    let mut out = Vec::new();
    for line in output.lines() {
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let Ok(pid) = parts[0].parse::<u32>() else { continue };
        let cpu = parts[parts.len() - 2].parse::<f32>().unwrap_or(0.0);
        let mem = parts[parts.len() - 1].parse::<f32>().unwrap_or(0.0);
        let name = parts[1..parts.len() - 2].join(" ");
        if name.is_empty() {
            continue;
        }
        out.push(ProcessInfo { pid, name, cpu, mem });
        if out.len() >= 240 {
            break;
        }
    }
    out
}

/// 通过独立 exec 通道采集远端按 CPU 占用排序的进程快照（仅 Linux / procps）。
pub fn fetch_processes(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let command = "ps -eo pid=,comm=,%cpu=,%mem= --sort=-%cpu 2>/dev/null | head -n 240";
        let result: Result<String, String> = async {
            let mut channel = handle
                .0
                .channel_open_session()
                .await
                .map_err(|e| format!("打开进程通道失败：{e}"))?;
            channel
                .exec(true, command.as_bytes().to_vec())
                .await
                .map_err(|e| format!("执行进程命令失败：{e}"))?;
            let collect = async {
                let mut out = String::new();
                while let Some(msg) = channel.wait().await {
                    match msg {
                        ChannelMsg::Data { data } => out.push_str(&String::from_utf8_lossy(&data)),
                        ChannelMsg::Eof | ChannelMsg::Close => break,
                        _ => {}
                    }
                }
                out
            };
            tokio::time::timeout(Duration::from_secs(6), collect)
                .await
                .map_err(|_| "采集进程快照超时".to_string())
        }
        .await;
        let processes = result.map(|out| parse_processes(&out)).unwrap_or_default();
        emit(&events, &repaint, AppEvent::ProcessData { session_id, processes });
    });
}

// ------------------------- 远端命令执行（服务 / Docker / 进程管理） -------------------------

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn repo_target(repo: &str) -> String {
    let t = repo.trim();
    if t.is_empty() || t == "~" {
        "\"$HOME\"".to_string()
    } else {
        shell_quote(t)
    }
}

fn command_error(output: &str, code: Option<u32>) -> String {
    let trimmed = output.trim();
    if !trimmed.is_empty() {
        let text: String = trimmed.chars().take(1400).collect();
        text
    } else if let Some(c) = code {
        if c == 127 {
            "远端命令不存在（退出码 127）".into()
        } else {
            format!("远端命令执行失败（退出码 {c}）")
        }
    } else {
        "远端命令未返回结果".into()
    }
}

/// 通过独立 exec 通道执行远端命令，收集 stdout/stderr 与退出码。
async fn exec_command(handle: &SshHandle, command: &str, timeout_secs: u64) -> Result<(String, Option<u32>), String> {
    let mut channel = handle
        .0
        .channel_open_session()
        .await
        .map_err(|e| format!("打开 SSH 通道失败：{e}"))?;
    channel
        .exec(true, command.as_bytes().to_vec())
        .await
        .map_err(|e| format!("执行远端命令失败：{e}"))?;
    let collect = async {
        let mut out = String::new();
        let mut exit: Option<u32> = None;
        while let Some(msg) = channel.wait().await {
            match msg {
                ChannelMsg::Data { data } => out.push_str(&String::from_utf8_lossy(&data)),
                ChannelMsg::ExtendedData { data, .. } => out.push_str(&String::from_utf8_lossy(&data)),
                ChannelMsg::ExitStatus { exit_status } => exit = Some(exit_status),
                ChannelMsg::Eof => {
                    if exit.is_some() {
                        break;
                    }
                }
                ChannelMsg::Close => break,
                _ => {}
            }
        }
        (out, exit)
    };
    tokio::time::timeout(Duration::from_secs(timeout_secs), collect)
        .await
        .map_err(|_| "执行远端命令超时".to_string())
}

fn tail_text(text: &str, max_chars: usize) -> String {
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    let skip = count - max_chars;
    let tail: String = text.chars().skip(skip).collect();
    format!("…（仅显示末尾 {max_chars} 个字符）\n{tail}")
}

pub fn fetch_services(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let command = "LC_ALL=C systemctl list-units --type=service --all --no-pager --no-legend --plain 2>&1";
        let result = exec_command(&handle, command, 15).await;
        match result {
            Ok((out, code)) => {
                if code.unwrap_or(0) != 0 {
                    let err = out.trim().to_string();
                    let err = if err.is_empty() { command_error("", code) } else { err };
                    emit(&events, &repaint, AppEvent::ServicesData { session_id, services: Vec::new(), error: Some(err) });
                } else {
                    let services: Vec<ServiceInfo> = parse_services(&out);
                    if services.is_empty() && !out.trim().is_empty() {
                        emit(&events, &repaint, AppEvent::ServicesData {
                            session_id,
                            services: Vec::new(),
                            error: Some(out.trim().chars().take(1400).collect()),
                        });
                    } else {
                        emit(&events, &repaint, AppEvent::ServicesData { session_id, services, error: None });
                    }
                }
            }
            Err(e) => emit(&events, &repaint, AppEvent::ServicesData { session_id, services: Vec::new(), error: Some(e) }),
        }
    });
}

pub fn service_action(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    unit: String,
    verb: String,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let action_label = match verb.as_str() {
            "start" => "启动",
            "stop" => "停止",
            "restart" => "重启",
            "enable" => "启用",
            "disable" => "禁用",
            _ => "操作",
        };
        let command = format!("LC_ALL=C systemctl --no-pager {} -- {} 2>&1", shell_quote(&verb), shell_quote(&unit));
        let result = exec_command(&handle, &command, 20).await;
        match result {
            Ok((out, code)) => {
                if code.unwrap_or(0) == 0 {
                    emit(&events, &repaint, AppEvent::RemoteActionDone {
                        session_id,
                        context: "service".into(),
                        message: Some(format!("已{action_label}服务 {unit}")),
                        error: None,
                    });
                } else {
                    let err = command_error(&out, code);
                    emit(&events, &repaint, AppEvent::RemoteActionDone {
                        session_id,
                        context: "service".into(),
                        message: None,
                        error: Some(format!("{action_label}服务 {unit} 失败：{err}")),
                    });
                }
            }
            Err(e) => emit(&events, &repaint, AppEvent::RemoteActionDone {
                session_id,
                context: "service".into(),
                message: None,
                error: Some(format!("{action_label}服务 {unit} 失败：{e}")),
            }),
        }
    });
}

pub fn fetch_service_logs(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    request_id: u64,
    unit: String,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let command = format!(
            "LC_ALL=C journalctl --no-pager -n 160 -o short-iso -u {} 2>&1",
            shell_quote(&unit)
        );
        match exec_command(&handle, &command, 15).await {
            Ok((out, code)) => {
                if code.unwrap_or(0) != 0 {
                    emit(&events, &repaint, AppEvent::LogData {
                        request_id,
                        content: None,
                        error: Some(command_error(&out, code)),
                    });
                } else {
                    emit(&events, &repaint, AppEvent::LogData {
                        request_id,
                        content: Some(tail_text(&out, 90_000)),
                        error: None,
                    });
                }
            }
            Err(e) => emit(&events, &repaint, AppEvent::LogData { request_id, content: None, error: Some(e) }),
        }
    });
}

pub fn fetch_docker(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let command = "docker ps -a --no-trunc --format '{{.ID}}\\t{{.Names}}\\t{{.Image}}\\t{{.Status}}\\t{{.State}}' 2>&1";
        match exec_command(&handle, command, 15).await {
            Ok((out, code)) => {
                if code.unwrap_or(0) != 0 {
                    let err = out.trim().to_string();
                    let err = if err.is_empty() { command_error("", code) } else { err };
                    emit(&events, &repaint, AppEvent::DockerData { session_id, containers: Vec::new(), error: Some(err) });
                } else {
                    let containers: Vec<DockerContainer> = parse_docker_containers(&out);
                    if containers.is_empty() && !out.trim().is_empty() {
                        emit(&events, &repaint, AppEvent::DockerData {
                            session_id,
                            containers: Vec::new(),
                            error: Some(out.trim().chars().take(1400).collect()),
                        });
                    } else {
                        emit(&events, &repaint, AppEvent::DockerData { session_id, containers, error: None });
                    }
                }
            }
            Err(e) => emit(&events, &repaint, AppEvent::DockerData { session_id, containers: Vec::new(), error: Some(e) }),
        }
    });
}

pub fn docker_action(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    container_id: String,
    container_name: String,
    verb: String,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let action_label = match verb.as_str() {
            "start" => "启动",
            "stop" => "停止",
            "restart" => "重启",
            _ => "操作",
        };
        let command = format!("docker {} {} 2>&1", shell_quote(&verb), shell_quote(&container_id));
        match exec_command(&handle, &command, 25).await {
            Ok((out, code)) => {
                if code.unwrap_or(0) == 0 {
                    emit(&events, &repaint, AppEvent::RemoteActionDone {
                        session_id,
                        context: "docker".into(),
                        message: Some(format!("已{action_label}容器 {container_name}")),
                        error: None,
                    });
                } else {
                    let err = command_error(&out, code);
                    emit(&events, &repaint, AppEvent::RemoteActionDone {
                        session_id,
                        context: "docker".into(),
                        message: None,
                        error: Some(format!("{action_label}容器 {container_name} 失败：{err}")),
                    });
                }
            }
            Err(e) => emit(&events, &repaint, AppEvent::RemoteActionDone {
                session_id,
                context: "docker".into(),
                message: None,
                error: Some(format!("{action_label}容器 {container_name} 失败：{e}")),
            }),
        }
    });
}

pub fn fetch_docker_logs(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    request_id: u64,
    container_id: String,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let command = format!("docker logs --tail 200 --timestamps {} 2>&1", shell_quote(&container_id));
        match exec_command(&handle, &command, 15).await {
            Ok((out, code)) => {
                if code.unwrap_or(0) != 0 {
                    emit(&events, &repaint, AppEvent::LogData {
                        request_id,
                        content: None,
                        error: Some(command_error(&out, code)),
                    });
                } else {
                    let content = if out.trim().is_empty() { "（该容器暂无日志输出）".to_string() } else { tail_text(&out, 90_000) };
                    emit(&events, &repaint, AppEvent::LogData {
                        request_id,
                        content: Some(content),
                        error: None,
                    });
                }
            }
            Err(e) => emit(&events, &repaint, AppEvent::LogData { request_id, content: None, error: Some(e) }),
        }
    });
}

pub fn kill_process(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    pid: u32,
    signal: String,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let sig = if signal == "KILL" { "KILL" } else { "TERM" };
        let command = format!("kill -s {} {} 2>&1", sig, pid);
        match exec_command(&handle, &command, 6).await {
            Ok((_out, code)) => {
                if code.unwrap_or(0) == 0 {
                    emit(&events, &repaint, AppEvent::RemoteActionDone {
                        session_id,
                        context: "process".into(),
                        message: Some(format!("已向 PID {pid} 发送 SIG{sig}")),
                        error: None,
                    });
                } else {
                    emit(&events, &repaint, AppEvent::RemoteActionDone {
                        session_id,
                        context: "process".into(),
                        message: None,
                        error: Some(format!("结束进程 PID {pid} 失败（可能进程已退出或权限不足）")),
                    });
                }
            }
            Err(e) => emit(&events, &repaint, AppEvent::RemoteActionDone {
                session_id,
                context: "process".into(),
                message: None,
                error: Some(format!("结束进程 PID {pid} 失败：{e}")),
            }),
        }
    });
}

// ------------------------- 1.6.0 增强：定时器 / Docker 资源 / Git / 密钥部署 / 打包 -------------------------

fn parse_docker_resources(images_out: &str, volumes_out: &str, networks_out: &str) -> (Vec<DockerResource>, Vec<DockerResource>, Vec<DockerResource>) {
    let mut images = Vec::new();
    for line in images_out.lines() {
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() >= 3 {
            images.push(DockerResource { id: p[0].to_string(), name: p[1].to_string(), extra: p[2].to_string(), size: p[2].to_string() });
        }
    }
    let mut volumes = Vec::new();
    for line in volumes_out.lines() {
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() >= 2 {
            volumes.push(DockerResource { id: p[0].to_string(), name: p[0].to_string(), extra: p.get(2).copied().unwrap_or("").to_string(), size: p[1].to_string() });
        }
    }
    let mut networks = Vec::new();
    for line in networks_out.lines() {
        let p: Vec<&str> = line.split('\t').collect();
        if p.len() >= 3 {
            networks.push(DockerResource { id: p[0].to_string(), name: p[1].to_string(), extra: format!("{} · {}", p[2], p.get(3).copied().unwrap_or("")), size: String::new() });
        }
    }
    (images, volumes, networks)
}

pub fn fetch_docker_resources(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let img = exec_command(&handle, "docker images --format '{{.ID}}\t{{.Repository}}:{{.Tag}}\t{{.Size}}' 2>&1", 15).await;
        let vol = exec_command(&handle, "docker volume ls --format '{{.Name}}\t{{.Driver}}\t{{.Mountpoint}}' 2>&1", 15).await;
        let net = exec_command(&handle, "docker network ls --format '{{.ID}}\t{{.Name}}\t{{.Driver}}\t{{.Scope}}' 2>&1", 15).await;
        match (img, vol, net) {
            (Ok((io, ic)), Ok((vo, vc)), Ok((no, nc))) => {
                let bad = [ic, vc, nc].iter().any(|c| c.unwrap_or(0) != 0);
                let (images, volumes, networks) = if bad {
                    (Vec::new(), Vec::new(), Vec::new())
                } else {
                    parse_docker_resources(&io, &vo, &no)
                };
                let error = if bad {
                    let msg = [io, vo, no].into_iter().find(|x| x.to_lowercase().contains("error") || x.to_lowercase().contains("denied") || x.to_lowercase().contains("not found")).unwrap_or_else(|| "读取 Docker 资源失败".into());
                    Some(msg.trim().chars().take(800).collect())
                } else { None };
                emit(&events, &repaint, AppEvent::DockerResourcesData { session_id, images, volumes, networks, error });
            }
            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => {
                emit(&events, &repaint, AppEvent::DockerResourcesData { session_id, images: Vec::new(), volumes: Vec::new(), networks: Vec::new(), error: Some(e) });
            }
        }
    });
}

pub fn fetch_timers(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let command = "LC_ALL=C systemctl list-timers --all --no-pager --no-legend --plain 2>&1";
        match exec_command(&handle, command, 15).await {
            Ok((out, code)) => {
                if code.unwrap_or(0) != 0 {
                    emit(&events, &repaint, AppEvent::TimersData { session_id, timers: Vec::new(), error: Some(command_error(&out, code)) });
                } else {
                    emit(&events, &repaint, AppEvent::TimersData { session_id, timers: parse_timers(&out), error: None });
                }
            }
            Err(e) => emit(&events, &repaint, AppEvent::TimersData { session_id, timers: Vec::new(), error: Some(e) }),
        }
    });
}

pub fn fetch_command_log(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    request_id: u64,
    command: String,
    timeout_secs: u64,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        match exec_command(&handle, &command, timeout_secs).await {
            Ok((out, code)) => {
                if code.unwrap_or(0) != 0 {
                    let err = command_error(&out, code);
                    emit(&events, &repaint, AppEvent::LogData { request_id, content: None, error: Some(err) });
                } else {
                    let content = if out.trim().is_empty() { "（命令执行成功，没有输出）".to_string() } else { out };
                    emit(&events, &repaint, AppEvent::LogData { request_id, content: Some(content), error: None });
                }
            }
            Err(e) => emit(&events, &repaint, AppEvent::LogData { request_id, content: None, error: Some(e) }),
        }
    });
}

pub fn run_remote_action(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    context: &'static str,
    command: String,
    ok_msg: String,
    timeout_secs: u64,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        match exec_command(&handle, &command, timeout_secs).await {
            Ok((out, code)) => {
                if code.unwrap_or(0) == 0 {
                    emit(&events, &repaint, AppEvent::RemoteActionDone {
                        session_id, context: context.into(), message: Some(ok_msg), error: None,
                    });
                } else {
                    emit(&events, &repaint, AppEvent::RemoteActionDone {
                        session_id, context: context.into(), message: None, error: Some(command_error(&out, code)),
                    });
                }
            }
            Err(e) => emit(&events, &repaint, AppEvent::RemoteActionDone {
                session_id, context: context.into(), message: None, error: Some(e),
            }),
        }
    });
}

pub fn deploy_public_key(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    key_name: String,
    public_key: String,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    let key = public_key.trim().replace(['\r', '\n'], "");
    let cmd = format!(
        "mkdir -p ~/.ssh && chmod 700 ~/.ssh && touch ~/.ssh/authorized_keys && chmod 600 ~/.ssh/authorized_keys && (grep -qxF {k} ~/.ssh/authorized_keys || printf '%s\\n' {k} >> ~/.ssh/authorized_keys) && echo DEPLOYED",
        k = shell_quote(&key)
    );
    run_remote_action(rt, handle, session_id, "key", cmd, format!("已将公钥「{key_name}」部署到远端 authorized_keys"), 15, events, repaint);
}

pub fn fetch_git_status(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    repo: String,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let cmd = format!(
            "cd {r} 2>&1 && git rev-parse --show-toplevel 2>&1 && echo __NIMBUS_STATUS__ && git status --porcelain=v1 -b 2>&1 && echo __NIMBUS_LOG__ && git log -n 15 --pretty=format:'%h%x09%an%x09%ar%x09%s' 2>/dev/null",
            r = repo_target(&repo)
        );
        let res = match exec_command(&handle, &cmd, 15).await {
            Ok((out, code)) if code.unwrap_or(0) == 0 => {
                let mut parts = out.split("__NIMBUS_STATUS__");
                let root = parts.next().unwrap_or("").trim().lines().last().unwrap_or("").to_string();
                let rest = parts.next().unwrap_or("");
                let mut sl = rest.split("__NIMBUS_LOG__");
                let status_part = sl.next().unwrap_or("");
                let log_part = sl.next().unwrap_or("");
                let status_trimmed = status_part.trim_start_matches(['\r', '\n']);
                let mut lines = status_trimmed.lines();
                let branch_line = lines.next().unwrap_or("").trim().to_string();
                let porcelain = lines.collect::<Vec<_>>().join("\n");
                let mut snap = parse_git_status(&branch_line, &porcelain, log_part);
                snap.root = root;
                Ok(snap)
            }
            Ok((out, _)) => Err(format!("无法读取 Git 仓库：{}", out.trim().chars().take(500).collect::<String>())),
            Err(e) => Err(e),
        };
        emit(&events, &repaint, AppEvent::GitData { session_id, data: res });
    });
}

pub fn fetch_git_diff(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    request_id: u64,
    session_id: u64,
    repo: String,
    path: String,
    staged: bool,
    untracked: bool,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    rt.spawn(async move {
        let cmd = if untracked {
            format!("cd {r} && git diff --no-index -- /dev/null {p} 2>&1 | head -n 700", r = repo_target(&repo), p = shell_quote(&path))
        } else if staged {
            format!("cd {r} && git diff --cached -- {p} 2>&1 | head -n 700", r = repo_target(&repo), p = shell_quote(&path))
        } else {
            format!("cd {r} && git diff -- {p} 2>&1 | head -n 700", r = repo_target(&repo), p = shell_quote(&path))
        };
        match exec_command(&handle, &cmd, 15).await {
            Ok((out, _)) => emit(&events, &repaint, AppEvent::GitDiffData {
                request_id, session_id, path,
                content: Some(if out.trim().is_empty() { "（没有差异内容）".into() } else { out }),
                error: None,
            }),
            Err(e) => emit(&events, &repaint, AppEvent::GitDiffData { request_id, session_id, path, content: None, error: Some(e) }),
        }
    });
}

pub fn git_action(
    rt: &tokio::runtime::Handle,
    handle: SshHandle,
    session_id: u64,
    repo: String,
    verb: String,
    arg: String,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) {
    let (cmd, ok, label) = match verb.as_str() {
        "stage_all" => (format!("cd {r} && git add -A 2>&1", r = repo_target(&repo)), "已暂存全部更改".to_string(), "暂存全部"),
        "stage" => (format!("cd {r} && git add -- {p} 2>&1", r = repo_target(&repo), p = shell_quote(&arg)), format!("已暂存 {arg}"), "暂存文件"),
        "unstage" => (format!("cd {r} && git reset HEAD -- {p} 2>&1", r = repo_target(&repo), p = shell_quote(&arg)), format!("已取消暂存 {arg}"), "取消暂存"),
        "commit" => (format!("cd {r} && git commit -m {m} 2>&1", r = repo_target(&repo), m = shell_quote(&arg)), "已提交本地更改".to_string(), "提交"),
        "pull" => (format!("cd {r} && git pull --ff-only 2>&1", r = repo_target(&repo)), "拉取完成".to_string(), "拉取"),
        "push" => (format!("cd {r} && git push 2>&1", r = repo_target(&repo)), "推送完成".to_string(), "推送"),
        _ => (format!("cd {r} && git status 2>&1", r = repo_target(&repo)), "完成".to_string(), "Git 操作"),
    };
    run_remote_action(rt, handle, session_id, "git", cmd, format!("{label}：{ok}"), 60, events, repaint);
}

// ------------------------- 端口转发 -------------------------

pub struct TunnelCtl {
    pub stop_tx: watch::Sender<bool>,
}

async fn tunnel_wait_retry(stop_rx: &mut watch::Receiver<bool>) -> bool {
    if *stop_rx.borrow() {
        return true;
    }
    tokio::select! {
        _ = stop_rx.changed() => *stop_rx.borrow(),
        _ = tokio::time::sleep(Duration::from_secs(3)) => false,
    }
}

pub fn start_tunnel(
    rt: &tokio::runtime::Handle,
    rule: TunnelRule,
    host: HostProfile,
    jump_chain: Vec<HostProfile>,
    secret: Option<String>,
    known_hosts_file: PathBuf,
    events: std::sync::mpsc::Sender<AppEvent>,
    repaint: egui::Context,
) -> TunnelCtl {
    let (stop_tx, mut stop_rx) = watch::channel(false);
    let tid = rule.id.clone();
    rt.spawn(async move {
        loop {
            if *stop_rx.borrow() {
                emit(&events, &repaint, AppEvent::TunnelState { tunnel_id: tid, state: TunnelState::Stopped, error: None });
                return;
            }
            emit(&events, &repaint, AppEvent::TunnelState {
                tunnel_id: tid.clone(),
                state: TunnelState::Connecting,
                error: None,
            });
            let hub = Arc::new(ForwardHub::new());
            let use_hub = if rule.kind == TunnelKind::Remote { Some(hub.clone()) } else { None };
            let connected = match connect_authenticated(
                &host,
                secret.clone(),
                &jump_chain,
                known_hosts_file.clone(),
                (0, 0),
                use_hub,
            )
            .await
            {
                Ok(v) => v,
                Err(e) => {
                    emit(&events, &repaint, AppEvent::TunnelState {
                        tunnel_id: tid.clone(),
                        state: TunnelState::Error,
                        error: Some(e),
                    });
                    if tunnel_wait_retry(&mut stop_rx).await {
                        emit(&events, &repaint, AppEvent::TunnelState { tunnel_id: tid, state: TunnelState::Stopped, error: None });
                        return;
                    }
                    continue;
                }
            };
            let mut handle = connected.handle;
            let _jump_handles = connected.jump_handles;

            // ---------- 远程端口转发 -R ----------
            if rule.kind == TunnelKind::Remote {
                let bind_addr = if rule.bind_addr.trim().is_empty() { "127.0.0.1" } else { rule.bind_addr.trim() }.to_string();
                let local_host = if rule.remote_host.trim().is_empty() { "127.0.0.1" } else { rule.remote_host.trim() }.to_string();
                if rule.remote_port == 0 {
                    let _ = handle.disconnect(Disconnect::ByApplication, "invalid local target", "zh-CN").await;
                    emit(&events, &repaint, AppEvent::TunnelState {
                        tunnel_id: tid,
                        state: TunnelState::Error,
                        error: Some("远程转发需要填写本地目标端口".into()),
                    });
                    return;
                }
                hub.targets.lock().unwrap().push(ForwardTarget {
                    bind_addr: bind_addr.clone(),
                    remote_port: rule.local_port as u32,
                    local_host: local_host.clone(),
                    local_port: rule.remote_port,
                });
                let req_port = rule.local_port as u32;
                match handle.tcpip_forward(bind_addr.clone(), req_port).await {
                    Ok(_actual) => {}
                    Err(e) => {
                        let _ = handle.disconnect(Disconnect::ByApplication, "remote forward rejected", "zh-CN").await;
                        emit(&events, &repaint, AppEvent::TunnelState {
                            tunnel_id: tid.clone(),
                            state: TunnelState::Error,
                            error: Some(format!("远端服务器拒绝了 -R 转发请求（{bind_addr}:{req_port}）：{e}。请确认 sshd_config 允许 AllowTcpForwarding，且端口未被占用")),
                        });
                        if tunnel_wait_retry(&mut stop_rx).await {
                            emit(&events, &repaint, AppEvent::TunnelState { tunnel_id: tid, state: TunnelState::Stopped, error: None });
                            return;
                        }
                        continue;
                    }
                }
                let handle = Arc::new(handle);
                emit(&events, &repaint, AppEvent::TunnelState {
                    tunnel_id: tid.clone(),
                    state: TunnelState::Running,
                    error: None,
                });
                let mut ticker = tokio::time::interval(Duration::from_millis(1000));
                let mut stopped_by_user = false;
                loop {
                    tokio::select! {
                        _ = stop_rx.changed() => {
                            if *stop_rx.borrow() { stopped_by_user = true; break; }
                        }
                        _ = ticker.tick() => {
                            emit(&events, &repaint, AppEvent::TunnelStats {
                                tunnel_id: tid.clone(),
                                active_conns: hub.active.load(Ordering::Relaxed),
                                total_conns: hub.total.load(Ordering::Relaxed),
                                bytes_up: 0,
                                bytes_down: 0,
                            });
                            if !hub.connected.load(Ordering::Relaxed) {
                                break;
                            }
                        }
                    }
                }
                let _ = handle.cancel_tcpip_forward(bind_addr, req_port).await;
                let _ = handle.disconnect(Disconnect::ByApplication, "tunnel stopped", "zh-CN").await;
                emit(&events, &repaint, AppEvent::TunnelStats {
                    tunnel_id: tid.clone(),
                    active_conns: 0,
                    total_conns: hub.total.load(Ordering::Relaxed),
                    bytes_up: 0,
                    bytes_down: 0,
                });
                if stopped_by_user || *stop_rx.borrow() {
                    emit(&events, &repaint, AppEvent::TunnelState { tunnel_id: tid, state: TunnelState::Stopped, error: None });
                    return;
                }
                if tunnel_wait_retry(&mut stop_rx).await {
                    emit(&events, &repaint, AppEvent::TunnelState { tunnel_id: tid, state: TunnelState::Stopped, error: None });
                    return;
                }
                continue;
            }

            // ---------- 本地转发 -L / 动态代理 -D ----------
            let handle = Arc::new(handle);
            if *stop_rx.borrow() {
                let _ = handle.disconnect(Disconnect::ByApplication, "stopped", "zh-CN").await;
                emit(&events, &repaint, AppEvent::TunnelState { tunnel_id: tid, state: TunnelState::Stopped, error: None });
                return;
            }
            let bind_addr = if rule.bind_addr.trim().is_empty() { "127.0.0.1" } else { rule.bind_addr.trim() };
            let listen_addr = format!("{bind_addr}:{}", rule.local_port);
            let listener = match tokio::net::TcpListener::bind(&listen_addr).await {
                Ok(l) => l,
                Err(e) => {
                    let _ = handle.disconnect(Disconnect::ByApplication, "bind failed", "zh-CN").await;
                    let msg = if e.kind() == std::io::ErrorKind::AddrInUse {
                        format!("本地地址 {listen_addr} 已被占用，请更换端口")
                    } else {
                        format!("监听 {listen_addr} 失败：{e}")
                    };
                    emit(&events, &repaint, AppEvent::TunnelState {
                        tunnel_id: tid,
                        state: TunnelState::Error,
                        error: Some(msg),
                    });
                    return;
                }
            };
            emit(&events, &repaint, AppEvent::TunnelState {
                tunnel_id: tid.clone(),
                state: TunnelState::Running,
                error: None,
            });

            let active = Arc::new(AtomicU32::new(0));
            let total = Arc::new(AtomicU64::new(0));
            let bytes_up = Arc::new(AtomicU64::new(0));
            let bytes_down = Arc::new(AtomicU64::new(0));
            let mut ticker = tokio::time::interval(Duration::from_millis(1000));
            let mut last_total = 0u64;
            let mut stopped_by_user = false;

            loop {
                tokio::select! {
                    _ = stop_rx.changed() => {
                        if *stop_rx.borrow() { stopped_by_user = true; break; }
                    }
                    _ = ticker.tick() => {
                        let t = total.load(Ordering::Relaxed);
                        if t != last_total || active.load(Ordering::Relaxed) > 0 {
                            emit(&events, &repaint, AppEvent::TunnelStats {
                                tunnel_id: tid.clone(),
                                active_conns: active.load(Ordering::Relaxed),
                                total_conns: t,
                                bytes_up: bytes_up.load(Ordering::Relaxed),
                                bytes_down: bytes_down.load(Ordering::Relaxed),
                            });
                            last_total = t;
                        }
                    }
                    accepted = listener.accept() => {
                        match accepted {
                            Ok((stream, peer)) => {
                                total.fetch_add(1, Ordering::Relaxed);
                                active.fetch_add(1, Ordering::Relaxed);
                                let handle_c = handle.clone();
                                let rule_c = rule.clone();
                                let active_c = active.clone();
                                let up_c = bytes_up.clone();
                                let down_c = bytes_down.clone();
                                let events_c = events.clone();
                                let repaint_c = repaint.clone();
                                let tid_c = tid.clone();
                                tokio::spawn(async move {
                                    let res = if rule_c.kind == TunnelKind::Dynamic {
                                        handle_socks5(stream, handle_c, up_c.clone(), down_c.clone()).await
                                    } else {
                                        let remote_host = if rule_c.remote_host.trim().is_empty() { "127.0.0.1" } else { rule_c.remote_host.trim() };
                                        bridge_local(stream, handle_c, remote_host, rule_c.remote_port as u32, peer, up_c.clone(), down_c.clone()).await
                                    };
                                    if let Err(e) = res {
                                        emit(&events_c, &repaint_c, AppEvent::Notice {
                                            message: format!("隧道「{}」转发失败：{e}", rule_c.name),
                                            kind: NoticeKind::Error,
                                        });
                                        let _ = tid_c;
                                    }
                                    active_c.fetch_sub(1, Ordering::Relaxed);
                                });
                            }
                            Err(e) => {
                                emit(&events, &repaint, AppEvent::TunnelState {
                                    tunnel_id: tid.clone(),
                                    state: TunnelState::Error,
                                    error: Some(format!("接受本地连接失败：{e}")),
                                });
                                break;
                            }
                        }
                    }
                }
            }

            let _ = handle.disconnect(Disconnect::ByApplication, "tunnel stopped", "zh-CN").await;
            emit(&events, &repaint, AppEvent::TunnelStats {
                tunnel_id: tid.clone(),
                active_conns: 0,
                total_conns: total.load(Ordering::Relaxed),
                bytes_up: bytes_up.load(Ordering::Relaxed),
                bytes_down: bytes_down.load(Ordering::Relaxed),
            });
            if stopped_by_user || *stop_rx.borrow() {
                emit(&events, &repaint, AppEvent::TunnelState { tunnel_id: tid, state: TunnelState::Stopped, error: None });
                return;
            }
            if tunnel_wait_retry(&mut stop_rx).await {
                emit(&events, &repaint, AppEvent::TunnelState { tunnel_id: tid, state: TunnelState::Stopped, error: None });
                return;
            }
        }
    });
    TunnelCtl { stop_tx }
}

async fn bridge_local(
    stream: tokio::net::TcpStream,
    handle: Arc<Handle<ClientHandler>>,
    remote_host: &str,
    remote_port: u32,
    peer: std::net::SocketAddr,
    up: Arc<AtomicU64>,
    down: Arc<AtomicU64>,
) -> Result<(), String> {
    let mut channel = handle
        .channel_open_direct_tcpip(
            remote_host.to_string(),
            remote_port,
            peer.ip().to_string(),
            peer.port() as u32,
        )
        .await
        .map_err(|e| format!("无法打开远端通道：{e}"))?;
    pump_bridge(stream, &mut channel, up, down).await
}

async fn pump_bridge(
    stream: tokio::net::TcpStream,
    channel: &mut russh::Channel<russh::client::Msg>,
    up: Arc<AtomicU64>,
    down: Arc<AtomicU64>,
) -> Result<(), String> {
    let (mut tcp_read, mut tcp_write) = stream.into_split();
    let mut buf = vec![0u8; 32768];
    let mut tcp_open = true;
    loop {
        tokio::select! {
            r = tcp_read.read(&mut buf), if tcp_open => {
                match r {
                    Ok(0) => {
                        tcp_open = false;
                        let _ = channel.eof().await;
                    }
                    Ok(n) => {
                        channel.data(&buf[..n]).await.map_err(|e| format!("转发到远端失败：{e}"))?;
                        up.fetch_add(n as u64, Ordering::Relaxed);
                    }
                    Err(e) => return Err(format!("读取本地连接失败：{e}")),
                }
            }
            msg = channel.wait() => {
                match msg {
                    Some(ChannelMsg::Data { data }) => {
                        tcp_write.write_all(&data).await.map_err(|e| format!("写回本地连接失败：{e}"))?;
                        down.fetch_add(data.len() as u64, Ordering::Relaxed);
                    }
                    Some(ChannelMsg::ExtendedData { data, .. }) => {
                        tcp_write.write_all(&data).await.map_err(|e| format!("写回本地连接失败：{e}"))?;
                        down.fetch_add(data.len() as u64, Ordering::Relaxed);
                    }
                    Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => {
                        let _ = tcp_write.shutdown().await;
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

async fn handle_socks5(
    mut stream: tokio::net::TcpStream,
    handle: Arc<Handle<ClientHandler>>,
    up: Arc<AtomicU64>,
    down: Arc<AtomicU64>,
) -> Result<(), String> {
    let mut head = [0u8; 2];
    stream.read_exact(&mut head).await.map_err(|e| format!("读取 SOCKS5 握手失败：{e}"))?;
    if head[0] != 5 {
        return Err("仅支持 SOCKS5 协议".to_string());
    }
    let mut methods = vec![0u8; head[1] as usize];
    stream.read_exact(&mut methods).await.map_err(|e| format!("读取 SOCKS5 认证方式失败：{e}"))?;
    stream.write_all(&[5, 0]).await.map_err(|e| format!("回复 SOCKS5 握手失败：{e}"))?;

    let mut req = [0u8; 4];
    stream.read_exact(&mut req).await.map_err(|e| format!("读取 SOCKS5 请求失败：{e}"))?;
    if req[0] != 5 || req[1] != 1 {
        let _ = stream.write_all(&[5, 7, 0, 1, 0, 0, 0, 0, 0, 0]).await;
        return Err("仅支持 SOCKS5 CONNECT 命令".to_string());
    }
    let host = match req[3] {
        1 => {
            let mut ip = [0u8; 4];
            stream.read_exact(&mut ip).await.map_err(|e| format!("读取目标地址失败：{e}"))?;
            std::net::Ipv4Addr::from(ip).to_string()
        }
        3 => {
            let mut len = [0u8; 1];
            stream.read_exact(&mut len).await.map_err(|e| format!("读取域名长度失败：{e}"))?;
            let mut domain = vec![0u8; len[0] as usize];
            stream.read_exact(&mut domain).await.map_err(|e| format!("读取域名失败：{e}"))?;
            String::from_utf8_lossy(&domain).to_string()
        }
        4 => {
            let mut ip = [0u8; 16];
            stream.read_exact(&mut ip).await.map_err(|e| format!("读取 IPv6 地址失败：{e}"))?;
            std::net::Ipv6Addr::from(ip).to_string()
        }
        _ => {
            let _ = stream.write_all(&[5, 8, 0, 1, 0, 0, 0, 0, 0, 0]).await;
            return Err("不支持的 SOCKS5 地址类型".to_string());
        }
    };
    let mut port_b = [0u8; 2];
    stream.read_exact(&mut port_b).await.map_err(|e| format!("读取目标端口失败：{e}"))?;
    let port = u16::from_be_bytes(port_b);

    let mut channel = match handle
        .channel_open_direct_tcpip(host.clone(), port as u32, "127.0.0.1".to_string(), 0)
        .await
    {
        Ok(c) => c,
        Err(e) => {
            let _ = stream.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).await;
            return Err(format!("无法连接 {host}:{port}：{e}"));
        }
    };
    stream
        .write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0])
        .await
        .map_err(|e| format!("回复 SOCKS5 请求失败：{e}"))?;
    pump_bridge(stream, &mut channel, up, down).await
}