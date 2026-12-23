//! 仅用于本地联调与演示的轻量 SSH 服务端：
//! - 账号 nimbus / nimbus-demo（也接受任意公钥）
//! - 行模式的交互式 Shell（支持常见命令、清屏、退格、Ctrl+C）
//! - exec 通道：在本地执行命令（供系统监控采集真实 Linux 指标）
//! - SFTP 子系统：映射到 --root 指定的本地目录
//! - direct-tcpip：用于端口转发联调

use russh::keys::ssh_key::rand_core::OsRng;
use russh::keys::{Algorithm, PrivateKey};
use russh::server::{Auth, Msg, Server as _, Session};
use russh::{Channel, ChannelId, CryptoVec};
use russh_sftp::protocol::{
    Attrs, Data, File, FileAttributes, Handle, Name, OpenFlags, Status, StatusCode, Version,
};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Component, Path, PathBuf};
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::TcpStream;

fn usage() -> ! {
    eprintln!("用法：cargo run --example mock_sshd -- [--port 2222] [--root /tmp/nimbus-sftp-root]");
    std::process::exit(2);
}

#[tokio::main]
async fn main() {
    let mut port: u16 = 2222;
    let mut root = PathBuf::from("/tmp/nimbus-sftp-root");
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--port" => port = args.next().and_then(|v| v.parse().ok()).unwrap_or_else(|| usage()),
            "--root" => root = PathBuf::from(args.next().unwrap_or_else(|| usage())),
            "-h" | "--help" => usage(),
            _ => {}
        }
    }
    std::fs::create_dir_all(&root).expect("创建 SFTP 根目录失败");
    let root = std::fs::canonicalize(&root).unwrap_or(root);

    let config = russh::server::Config {
        inactivity_timeout: Some(Duration::from_secs(3600)),
        auth_rejection_time: Duration::from_millis(150),
        auth_rejection_time_initial: Some(Duration::from_millis(0)),
        keys: vec![PrivateKey::random(&mut OsRng, Algorithm::Ed25519).unwrap()],
        ..Default::default()
    };
    let mut server = MockServer { root };
    eprintln!("[mock-sshd] 监听 127.0.0.1:{port}，SFTP 根目录：{}", server.root.display());
    server
        .run_on_address(Arc::new(config), ("127.0.0.1", port))
        .await
        .expect("mock sshd 运行失败");
}

#[derive(Clone)]
struct MockServer {
    root: PathBuf,
}

impl russh::server::Server for MockServer {
    type Handler = SshSession;
    fn new_client(&mut self, _: Option<SocketAddr>) -> Self::Handler {
        SshSession {
            root: self.root.clone(),
            clients: Arc::new(tokio::sync::Mutex::new(HashMap::new())),
            lines: HashMap::new(),
            pwd: HashMap::new(),
        }
    }
}

struct SshSession {
    root: PathBuf,
    clients: Arc<tokio::sync::Mutex<HashMap<ChannelId, Channel<Msg>>>>,
    lines: HashMap<ChannelId, Vec<u8>>,
    pwd: HashMap<ChannelId, String>,
}

const PROMPT: &str = "\x1b[38;2;16;185;129mnimbus\x1b[0m@\x1b[38;2;37;99;235mmock-web-01\x1b[0m:\x1b[38;2;37;99;235m~\x1b[0m$ ";

fn map_io_err(e: &std::io::Error) -> StatusCode {
    match e.kind() {
        std::io::ErrorKind::NotFound => StatusCode::NoSuchFile,
        std::io::ErrorKind::PermissionDenied => StatusCode::PermissionDenied,
        std::io::ErrorKind::AlreadyExists => StatusCode::Failure,
        _ => StatusCode::Failure,
    }
}

fn status_ok(id: u32) -> Status {
    Status {
        id,
        status_code: StatusCode::Ok,
        error_message: "Ok".to_string(),
        language_tag: "zh-CN".to_string(),
    }
}

fn attrs_from_meta(meta: &std::fs::Metadata) -> FileAttributes {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        FileAttributes {
            size: Some(meta.len()),
            uid: Some(meta.uid()),
            gid: Some(meta.gid()),
            permissions: Some(meta.mode()),
            atime: Some(meta.atime() as u32),
            mtime: Some(meta.mtime() as u32),
            ..Default::default()
        }
    }
    #[cfg(not(unix))]
    {
        let mut a = FileAttributes::default();
        a.size = Some(meta.len());
        a.mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as u32);
        a.set_dir(meta.is_dir());
        a
    }
}

fn mask_hostname(bytes: &[u8]) -> Vec<u8> {
    // 联调服务端使用固定的模拟主机名，避免把运行环境的真实主机名暴露给客户端。
    let real = std::fs::read_to_string("/etc/hostname").map(|s| s.trim().to_string()).unwrap_or_default();
    if real.is_empty() {
        return bytes.to_vec();
    }
    String::from_utf8_lossy(bytes).replace(&real, "mock-web-01").into_bytes()
}

impl russh::server::Handler for SshSession {
    type Error = russh::Error;

    async fn auth_password(&mut self, user: &str, password: &str) -> Result<Auth, Self::Error> {
        if user == "nimbus" && password == "nimbus-demo" {
            Ok(Auth::Accept)
        } else {
            Ok(Auth::reject())
        }
    }

    async fn auth_publickey(&mut self, _user: &str, _key: &russh::keys::PublicKey) -> Result<Auth, Self::Error> {
        Ok(Auth::Accept)
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        _session: &mut Session,
    ) -> Result<bool, Self::Error> {
        self.clients.lock().await.insert(channel.id(), channel);
        Ok(true)
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        _term: &str,
        _col_width: u32,
        _row_height: u32,
        _pix_width: u32,
        _pix_height: u32,
        _modes: &[(russh::Pty, u32)],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        Ok(())
    }

    async fn shell_request(&mut self, channel: ChannelId, session: &mut Session) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        self.lines.insert(channel, Vec::new());
        self.pwd.insert(channel, self.root.to_string_lossy().to_string());
        let banner = "\x1b[2J\x1b[H\x1b[1;38;2;37;99;235m  Nimbus Mock SSH\x1b[0m  \x1b[38;2;100;116;139m· nimbus@mock-web-01 (本地联调服务)\x1b[0m\r\n\
          \x1b[38;2;100;116;139m  提示：输入 ls、cat README.md、uname -a 等命令查看响应；SFTP 与监控均可使用。\x1b[0m\r\n\r\n";
        session.data(channel, CryptoVec::from(banner.to_string()))?;
        session.data(channel, CryptoVec::from(PROMPT.to_string()))?;
        Ok(())
    }

    async fn data(&mut self, channel: ChannelId, data: &[u8], session: &mut Session) -> Result<(), Self::Error> {
        let Some(line) = self.lines.get_mut(&channel) else {
            return Ok(());
        };
        let cwd = self
            .pwd
            .get(&channel)
            .cloned()
            .unwrap_or_else(|| self.root.to_string_lossy().to_string());
        let mut echo: Vec<u8> = Vec::new();
        let mut run_line: Option<String> = None;
        let mut clear = false;
        let mut i = 0usize;
        while i < data.len() {
            let b = data[i];
            match b {
                b'\r' | b'\n' => {
                    echo.extend_from_slice(b"\r\n");
                    let s = String::from_utf8_lossy(line).trim().to_string();
                    line.clear();
                    if b == b'\r' && i + 1 < data.len() && data[i + 1] == b'\n' {
                        i += 1;
                    }
                    if !s.is_empty() {
                        run_line = Some(s);
                    }
                    break;
                }
                0x7f | 0x08 => {
                    if line.pop().is_some() {
                        echo.extend_from_slice(b"\x08 \x08");
                    }
                }
                0x03 => {
                    line.clear();
                    echo.extend_from_slice(b"^C\r\n");
                }
                0x0c => {
                    line.clear();
                    clear = true;
                }
                0x1b => {
                    // 忽略方向键等 ANSI 序列
                    i += 1;
                    while i < data.len() && !(0x40..=0x7e).contains(&data[i]) {
                        i += 1;
                    }
                }
                _ => {
                    line.push(b);
                    echo.push(b);
                }
            }
            i += 1;
        }
        if !echo.is_empty() {
            session.data(channel, CryptoVec::from(echo))?;
        }
        if clear {
            session.data(channel, CryptoVec::from(b"\x1b[2J\x1b[H".to_vec()))?;
        }
        if let Some(cmd) = run_line {
            if cmd == "clear" {
                session.data(channel, CryptoVec::from(b"\x1b[2J\x1b[H".to_vec()))?;
            } else if cmd == "exit" {
                session.eof(channel)?;
                session.close(channel)?;
                return Ok(());
            } else {
                let output = tokio::process::Command::new("sh")
                    .arg("-c")
                    .arg(&cmd)
                    .current_dir(&cwd)
                    .env("HOME", &cwd)
                    .env("USER", "nimbus")
                    .env("TERM", "xterm-256color")
                    .output()
                    .await;
                let mut text = String::new();
                if let Ok(o) = output {
                    let stdout = mask_hostname(&o.stdout);
                    text.push_str(&String::from_utf8_lossy(&stdout).replace('\n', "\r\n"));
                    let err_text = String::from_utf8_lossy(&o.stderr);
                    if !err_text.trim().is_empty() {
                        text.push_str(&format!("\x1b[31m{}\x1b[0m", err_text.replace('\n', "\r\n")));
                    }
                }
                if !text.is_empty() {
                    session.data(channel, CryptoVec::from(text.into_bytes()))?;
                }
            }
            session.data(channel, CryptoVec::from(PROMPT.to_string()))?;
        }
        Ok(())
    }

    async fn exec_request(
        &mut self,
        channel: ChannelId,
        data: &[u8],
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)?;
        let cmd = String::from_utf8_lossy(data).to_string();
        let root = self.root.clone();
        let output = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(&cmd)
            .current_dir(&root)
            .env("HOME", &root)
            .env("USER", "nimbus")
            .output()
            .await;
        let code = match output {
            Ok(o) => {
                let stdout = mask_hostname(&o.stdout);
                if !stdout.is_empty() {
                    session.data(channel, CryptoVec::from(stdout))?;
                }
                o.status.code().unwrap_or(0) as u32
            }
            Err(e) => {
                session.data(channel, CryptoVec::from(format!("执行失败：{e}\r\n").into_bytes()))?;
                127
            }
        };
        let _ = session.exit_status_request(channel, code);
        let _ = session.eof(channel);
        let _ = session.close(channel);
        Ok(())
    }

    async fn subsystem_request(
        &mut self,
        channel_id: ChannelId,
        name: &str,
        session: &mut Session,
    ) -> Result<(), Self::Error> {
        if name == "sftp" {
            let channel = self.clients.lock().await.remove(&channel_id);
            if let Some(ch) = channel {
                session.channel_success(channel_id)?;
                let sftp = MockSftp::new(self.root.clone());
                tokio::spawn(async move {
                    russh_sftp::server::run(ch.into_stream(), sftp).await;
                });
                Ok(())
            } else {
                session.channel_failure(channel_id)?;
                Ok(())
            }
        } else {
            session.channel_failure(channel_id)?;
            Ok(())
        }
    }

    async fn channel_open_direct_tcpip(
        &mut self,
        channel: Channel<Msg>,
        host_to_connect: &str,
        port_to_connect: u32,
        _originator_address: &str,
        _originator_port: u32,
        _session: &mut Session,
    ) -> Result<bool, Self::Error> {
        let target = format!("{host_to_connect}:{port_to_connect}");
        let tcp = match TcpStream::connect(&target).await {
            Ok(t) => t,
            Err(_) => return Ok(false),
        };
        let stream = channel.into_stream();
        tokio::spawn(async move {
            let mut tcp = tcp;
            let mut stream = stream;
            let _ = tokio::io::copy_bidirectional(&mut stream, &mut tcp).await;
        });
        Ok(true)
    }

    async fn channel_eof(&mut self, channel: ChannelId, session: &mut Session) -> Result<(), Self::Error> {
        let _ = session.close(channel);
        Ok(())
    }

    async fn channel_close(&mut self, channel: ChannelId, _session: &mut Session) -> Result<(), Self::Error> {
        self.lines.remove(&channel);
        self.pwd.remove(&channel);
        self.clients.lock().await.remove(&channel);
        Ok(())
    }
}

// ------------------------- SFTP -------------------------

enum SftpEntry {
    File(std::fs::File),
    Dir { paths: Vec<PathBuf>, done: bool },
}

struct MockSftp {
    root: PathBuf,
    handles: HashMap<String, SftpEntry>,
}

impl MockSftp {
    fn new(root: PathBuf) -> Self {
        Self { root, handles: HashMap::new() }
    }

    fn resolve(&self, vpath: &str) -> PathBuf {
        let mut stack: Vec<std::ffi::OsString> = Vec::new();
        for comp in Path::new(vpath).components() {
            match comp {
                Component::Normal(c) => stack.push(c.to_os_string()),
                Component::ParentDir => {
                    stack.pop();
                }
                _ => {}
            }
        }
        let mut p = self.root.clone();
        for s in stack {
            p.push(s);
        }
        p
    }

    fn virtual_of(&self, real: &Path) -> String {
        match real.strip_prefix(&self.root) {
            Ok(rel) => {
                let s = rel.to_string_lossy().replace('\\', "/");
                if s.is_empty() {
                    "/".to_string()
                } else {
                    format!("/{s}")
                }
            }
            Err(_) => "/".to_string(),
        }
    }
}

impl russh_sftp::server::Handler for MockSftp {
    type Error = StatusCode;

    fn unimplemented(&self) -> Self::Error {
        StatusCode::OpUnsupported
    }

    async fn init(
        &mut self,
        _version: u32,
        _extensions: HashMap<String, String>,
    ) -> Result<Version, Self::Error> {
        Ok(Version::new())
    }

    async fn realpath(&mut self, id: u32, path: String) -> Result<Name, Self::Error> {
        let real = self.resolve(&path);
        Ok(Name {
            id,
            files: vec![File::dummy(self.virtual_of(&real))],
        })
    }

    async fn opendir(&mut self, id: u32, path: String) -> Result<Handle, Self::Error> {
        let real = self.resolve(&path);
        let rd = std::fs::read_dir(&real).map_err(|e| map_io_err(&e))?;
        let mut paths = Vec::new();
        for entry in rd.flatten() {
            paths.push(entry.path());
        }
        let handle = format!("d{id}");
        self.handles.insert(handle.clone(), SftpEntry::Dir { paths, done: false });
        Ok(Handle { id, handle })
    }

    async fn readdir(&mut self, id: u32, handle: String) -> Result<Name, Self::Error> {
        let Some(SftpEntry::Dir { paths, done }) = self.handles.get_mut(&handle) else {
            return Err(StatusCode::Failure);
        };
        if *done {
            return Err(StatusCode::Eof);
        }
        *done = true;
        let mut files = Vec::new();
        for p in paths.iter() {
            let Some(name) = p.file_name().map(|n| n.to_string_lossy().to_string()) else { continue };
            let meta = match std::fs::symlink_metadata(p) {
                Ok(m) => m,
                Err(_) => continue,
            };
            files.push(File::new(name, attrs_from_meta(&meta)));
        }
        Ok(Name { id, files })
    }

    async fn stat(&mut self, id: u32, path: String) -> Result<Attrs, Self::Error> {
        let real = self.resolve(&path);
        let meta = std::fs::metadata(&real).map_err(|e| map_io_err(&e))?;
        Ok(Attrs { id, attrs: attrs_from_meta(&meta) })
    }

    async fn lstat(&mut self, id: u32, path: String) -> Result<Attrs, Self::Error> {
        let real = self.resolve(&path);
        let meta = std::fs::symlink_metadata(&real).map_err(|e| map_io_err(&e))?;
        Ok(Attrs { id, attrs: attrs_from_meta(&meta) })
    }

    async fn fstat(&mut self, id: u32, handle: String) -> Result<Attrs, Self::Error> {
        let Some(SftpEntry::File(f)) = self.handles.get(&handle) else {
            return Err(StatusCode::Failure);
        };
        let meta = f.metadata().map_err(|e| map_io_err(&e))?;
        Ok(Attrs { id, attrs: attrs_from_meta(&meta) })
    }

    async fn open(
        &mut self,
        id: u32,
        filename: String,
        pflags: OpenFlags,
        _attrs: FileAttributes,
    ) -> Result<Handle, Self::Error> {
        let real = self.resolve(&filename);
        let mut opts: std::fs::OpenOptions = pflags.into();
        let f = opts.open(&real).map_err(|e| map_io_err(&e))?;
        let handle = format!("f{id}");
        self.handles.insert(handle.clone(), SftpEntry::File(f));
        Ok(Handle { id, handle })
    }

    async fn read(&mut self, id: u32, handle: String, offset: u64, len: u32) -> Result<Data, Self::Error> {
        let Some(SftpEntry::File(f)) = self.handles.get(&handle) else {
            return Err(StatusCode::Failure);
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileExt;
            let mut buf = vec![0u8; len as usize];
            let n = f.read_at(&mut buf, offset).map_err(|e| map_io_err(&e))?;
            if n == 0 {
                return Err(StatusCode::Eof);
            }
            buf.truncate(n);
            Ok(Data { id, data: buf })
        }
        #[cfg(not(unix))]
        {
            let _ = (offset, len);
            Err(StatusCode::OpUnsupported)
        }
    }

    async fn write(&mut self, id: u32, handle: String, offset: u64, data: Vec<u8>) -> Result<Status, Self::Error> {
        let Some(SftpEntry::File(f)) = self.handles.get(&handle) else {
            return Err(StatusCode::Failure);
        };
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileExt;
            f.write_all_at(&data, offset).map_err(|e| map_io_err(&e))?;
            Ok(status_ok(id))
        }
        #[cfg(not(unix))]
        {
            let _ = (offset, data);
            Err(StatusCode::OpUnsupported)
        }
    }

    async fn close(&mut self, id: u32, handle: String) -> Result<Status, Self::Error> {
        self.handles.remove(&handle);
        Ok(status_ok(id))
    }

    async fn mkdir(&mut self, id: u32, path: String, _attrs: FileAttributes) -> Result<Status, Self::Error> {
        let real = self.resolve(&path);
        std::fs::create_dir(&real).map_err(|e| map_io_err(&e))?;
        Ok(status_ok(id))
    }

    async fn rmdir(&mut self, id: u32, path: String) -> Result<Status, Self::Error> {
        let real = self.resolve(&path);
        std::fs::remove_dir(&real).map_err(|e| map_io_err(&e))?;
        Ok(status_ok(id))
    }

    async fn remove(&mut self, id: u32, filename: String) -> Result<Status, Self::Error> {
        let real = self.resolve(&filename);
        std::fs::remove_file(&real).map_err(|e| map_io_err(&e))?;
        Ok(status_ok(id))
    }

    async fn rename(&mut self, id: u32, oldpath: String, newpath: String) -> Result<Status, Self::Error> {
        let from = self.resolve(&oldpath);
        let to = self.resolve(&newpath);
        std::fs::rename(&from, &to).map_err(|e| map_io_err(&e))?;
        Ok(status_ok(id))
    }
}

// 保留未使用的导入，避免不同平台编译告警
#[allow(dead_code)]
fn _assert_traits<T: AsyncRead + AsyncWrite + Unpin>() {
    let _ = |mut p: Pin<Box<T>>, cx: &mut Context<'_>| {
        let mut buf = [0u8; 1];
        let mut rb = ReadBuf::new(&mut buf);
        let _ = Pin::new(&mut p).poll_read(cx, &mut rb);
        let _ = Pin::new(&mut p).poll_write(cx, &buf);
    };
}

#[allow(dead_code)]
fn _unused(_: Mutex<()>) {}