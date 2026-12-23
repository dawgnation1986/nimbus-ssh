use crate::events::AppEvent;
use eframe::egui;
use portable_pty::{native_pty_system, CommandBuilder, PtySize};
use std::io::{Read, Write};
use std::sync::mpsc::Sender;
use std::time::Duration;

pub enum LocalCmd {
    Input(Vec<u8>),
    Resize(u32, u32),
    Disconnect,
}

fn emit(events: &Sender<AppEvent>, repaint: &egui::Context, ev: AppEvent) {
    let _ = events.send(ev);
    repaint.request_repaint();
}

pub fn spawn_local_pty(
    session_id: u64,
    rows: u16,
    cols: u16,
    events: Sender<AppEvent>,
    repaint: egui::Context,
) -> Result<Sender<LocalCmd>, String> {
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows: rows.max(4),
            cols: cols.max(20),
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| format!("创建本地伪终端失败：{e}"))?;

    let mut cmd = if cfg!(windows) {
        // Windows 10/11 默认使用 PowerShell（可设置 NIMBUS_SHELL 覆盖，例如 pwsh.exe 或 cmd.exe）
        let shell = std::env::var("NIMBUS_SHELL").unwrap_or_else(|_| "powershell.exe".to_string());
        let mut c = CommandBuilder::new(&shell);
        let lower = shell.to_ascii_lowercase();
        if lower.contains("powershell") || lower.contains("pwsh") {
            c.arg("-NoLogo");
        }
        c
    } else {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        let mut c = CommandBuilder::new(shell);
        c.arg("-l");
        c
    };
    if let Some(home) = dirs::home_dir() {
        cmd.cwd(home);
    }
    cmd.env("TERM", "xterm-256color");
    cmd.env("COLORTERM", "truecolor");
    #[cfg(unix)]
    cmd.env("LANG", "C.UTF-8");

    let mut child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| format!("启动本机 Shell 失败：{e}"))?;
    drop(pair.slave);

    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|e| format!("读取本地终端失败：{e}"))?;
    let mut writer = pair
        .master
        .take_writer()
        .map_err(|e| format!("写入本地终端失败：{e}"))?;
    let master = pair.master;
    let (cmd_tx, cmd_rx) = std::sync::mpsc::channel::<LocalCmd>();

    // 读取线程
    {
        let events = events.clone();
        let repaint = repaint.clone();
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => emit(&events, &repaint, AppEvent::SessionData {
                        session_id,
                        data: buf[..n].to_vec(),
                    }),
                    Err(_) => break,
                }
            }
            emit(&events, &repaint, AppEvent::SessionClosed { session_id, exit_code: None });
        });
    }

    // 命令线程：持有 master、writer 与子进程
    std::thread::spawn(move || {
        while let Ok(cmd) = cmd_rx.recv() {
            match cmd {
                LocalCmd::Input(bytes) => {
                    if !bytes.is_empty() {
                        let _ = writer.write_all(&bytes);
                        let _ = writer.flush();
                    }
                }
                LocalCmd::Resize(cols, rows) => {
                    let _ = master.resize(PtySize {
                        rows: rows.max(4) as u16,
                        cols: cols.max(20) as u16,
                        pixel_width: 0,
                        pixel_height: 0,
                    });
                }
                LocalCmd::Disconnect => {
                    let _ = child.kill();
                    break;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(10));
        let _ = child.kill();
        let _ = child.wait();
    });

    Ok(cmd_tx)
}