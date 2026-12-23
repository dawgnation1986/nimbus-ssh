#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![allow(dead_code)]

mod app;
mod config_ops;
mod editor;
mod events;
mod keys;
mod modals;
mod models;
mod pages;
mod pty;
mod remote_ops;
mod shell;
mod ssh;
mod store;
mod terminal;
mod theme;
mod widgets;

use app::{App, LaunchConfig, Page};
use eframe::egui;
use std::sync::Arc;

/// 运行时应用图标：白蓝品牌色的圆角方块 + 终端提示符，供窗口与任务栏使用。
fn app_icon() -> egui::IconData {
    const OUT: usize = 64;
    const SS: usize = 3;
    let n = OUT * SS;
    let s = n as f32;

    fn rounded_box_sdf(x: f32, y: f32, x0: f32, y0: f32, w: f32, h: f32, r: f32) -> f32 {
        let px = x - (x0 + w * 0.5);
        let py = y - (y0 + h * 0.5);
        let qx = px.abs() - (w * 0.5 - r);
        let qy = py.abs() - (h * 0.5 - r);
        let ax = qx.max(0.0);
        let ay = qy.max(0.0);
        (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
    }

    fn seg_dist(x: f32, y: f32, a: (f32, f32), b: (f32, f32)) -> f32 {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let len2 = dx * dx + dy * dy;
        let t = (((x - a.0) * dx + (y - a.1) * dy) / len2).clamp(0.0, 1.0);
        let (cx, cy) = (a.0 + dx * t, a.1 + dy * t);
        ((x - cx).powi(2) + (y - cy).powi(2)).sqrt()
    }

    let mut rgba = vec![0u8; OUT * OUT * 4];
    for oy in 0..OUT {
        for ox in 0..OUT {
            let mut acc = [0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let x = (ox * SS + sx) as f32 + 0.5;
                    let y = (oy * SS + sy) as f32 + 0.5;
                    let pad = 0.045 * s;
                    let d = rounded_box_sdf(x, y, pad, pad, s - 2.0 * pad, s - 2.0 * pad, 0.22 * s);
                    if d <= 0.0 {
                        // 左上浅蓝向右下主蓝过渡
                        let t = ((x + y) / (2.0 * s)).clamp(0.0, 1.0);
                        let lerp = |a: f32, b: f32| a + (b - a) * t;
                        acc[0] += lerp(59.0, 37.0) / 255.0;
                        acc[1] += lerp(130.0, 99.0) / 255.0;
                        acc[2] += lerp(246.0, 235.0) / 255.0;
                        acc[3] += 1.0;
                    }
                    // 白色终端提示符 >_
                    let stroke = 0.070 * s;
                    let chev = seg_dist(x, y, (0.30 * s, 0.31 * s), (0.47 * s, 0.50 * s)).min(seg_dist(
                        x,
                        y,
                        (0.47 * s, 0.50 * s),
                        (0.30 * s, 0.69 * s),
                    ));
                    let under = seg_dist(x, y, (0.53 * s, 0.69 * s), (0.73 * s, 0.69 * s));
                    if chev <= stroke || under <= stroke {
                        let a = acc[3] * 0.92;
                        acc[0] = acc[0] * 0.15 + a;
                        acc[1] = acc[1] * 0.15 + a;
                        acc[2] = acc[2] * 0.15 + a;
                        acc[3] = a;
                    }
                }
            }
            let cnt = (SS * SS) as f32;
            let i = (oy * OUT + ox) * 4;
            for k in 0..3 {
                rgba[i + k] = ((acc[k] / cnt).clamp(0.0, 1.0) * 255.0).round() as u8;
            }
            rgba[i + 3] = ((acc[3] / cnt).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    }
    egui::IconData { rgba, width: OUT as u32, height: OUT as u32 }
}

/// Windows GUI 子系统下若从终端启动（如 --help），尝试附着到父控制台以显示文本输出。
#[cfg(windows)]
fn attach_parent_console() {
    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(dw_process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

#[cfg(not(windows))]
fn attach_parent_console() {}

fn print_help() {
    println!("Nimbus SSH - Rust 原生 SSH 桌面工作台");
    println!();
    println!("用法：nimbus-ssh [选项]");
    println!();
    println!("选项：");
    println!("  --data-dir <目录>    指定本地数据目录（默认使用系统配置目录 nimbus-ssh）");
    println!("  --page <页面>        dashboard | terminal | hosts | sftp | tunnels | snippets | keys | monitor | settings");
    println!("  --connect <主机ID>   启动后自动连接指定的主机资产");
    println!("  --local              启动后立即打开本地终端会话");
    println!("  --demo-shell         与 --local 搭配，在本地终端中展示 Nimbus 欢迎画面");
    println!("  -h, --help           显示本帮助信息");
}

fn main() -> eframe::Result<()> {
    attach_parent_console();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut cfg = LaunchConfig {
        data_dir: None,
        initial_page: None,
        auto_connect: None,
        local: false,
        demo_shell: false,
    };
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--data-dir" => {
                if let Some(v) = args.get(i + 1) {
                    cfg.data_dir = Some(v.clone());
                    i += 1;
                } else {
                    eprintln!("--data-dir 需要一个目录参数");
                }
            }
            "--demo-data" => eprintln!("提示：Nimbus SSH 不再内置演示数据，--demo-data 已移除；请在界面中自行配置主机资产"),
            "--page" => {
                if let Some(v) = args.get(i + 1) {
                    match Page::from_slug(v) {
                        Some(p) => cfg.initial_page = Some(p),
                        None => eprintln!("未知页面：{v}"),
                    }
                    i += 1;
                } else {
                    eprintln!("--page 需要一个页面名称");
                }
            }
            "--connect" => {
                if let Some(v) = args.get(i + 1) {
                    cfg.auto_connect = Some(v.clone());
                    i += 1;
                } else {
                    eprintln!("--connect 需要一个主机 ID");
                }
            }
            "--local" => cfg.local = true,
            "--demo-shell" => cfg.demo_shell = true,
            "--help" | "-h" => {
                print_help();
                return Ok(());
            }
            other => eprintln!("忽略未知参数：{other}（使用 --help 查看用法）"),
        }
        i += 1;
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1440.0, 900.0])
            .with_min_inner_size([1080.0, 680.0])
            .with_resizable(true)
            .with_decorations(false)
            .with_title("Nimbus SSH")
            .with_app_id("nimbus-ssh")
            .with_icon(Arc::new(app_icon())),
        ..Default::default()
    };
    eframe::run_native(
        "Nimbus SSH",
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, cfg)))),
    )
}