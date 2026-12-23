// 远端运维页面的数据模型与命令输出解析（systemd 服务、Docker 容器）。

#[derive(Clone, Debug)]
pub struct ServiceInfo {
    pub unit: String,
    pub load: String,
    pub active: String,
    pub sub: String,
    pub description: String,
}

impl ServiceInfo {
    pub fn is_running(&self) -> bool {
        self.active == "active" && self.sub == "running"
    }
    pub fn is_failed(&self) -> bool {
        self.active == "failed" || self.load == "not-found" || self.load == "error"
    }
    pub fn is_active(&self) -> bool {
        self.active == "active" || self.active == "activating" || self.active == "reloading"
    }
    /// (状态文字, 前景色, 背景色)
    pub fn badge(&self) -> (&'static str, eframe::egui::Color32, eframe::egui::Color32) {
        use crate::theme::*;
        if self.is_running() {
            ("运行中", GREEN_DARK, GREEN_BG)
        } else if self.is_failed() {
            ("失败", RED_DARK, RED_BG)
        } else if self.active == "active" {
            ("已退出", AMBER_DARK, AMBER_BG)
        } else if self.active == "activating" {
            ("启动中", BLUE_DARK, BLUE_SOFT)
        } else if self.active == "deactivating" {
            ("停止中", AMBER_DARK, AMBER_BG)
        } else if self.active == "inactive" {
            ("已停止", TEXT_3, BG_MUTED_2)
        } else if self.active.is_empty() {
            ("未知", TEXT_3, BG_MUTED_2)
        } else {
            ("其他", TEXT_3, BG_MUTED_2)
        }
    }
}

pub fn parse_services(output: &str) -> Vec<ServiceInfo> {
    let mut out = Vec::new();
    for raw in output.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('●') {
            continue;
        }
        if line.starts_with("UNIT ") || line.starts_with("Failed to ") || line.starts_with("System has not") {
            continue;
        }
        let mut it = line.split_whitespace();
        let (Some(unit), Some(load), Some(active), Some(sub)) = (it.next(), it.next(), it.next(), it.next()) else {
            continue;
        };
        if !unit.ends_with(".service") && !unit.contains(".service") {
            continue;
        }
        let description = it.collect::<Vec<_>>().join(" ");
        out.push(ServiceInfo {
            unit: unit.to_string(),
            load: load.to_string(),
            active: active.to_string(),
            sub: sub.to_string(),
            description,
        });
        if out.len() >= 600 {
            break;
        }
    }
    out.sort_by(|a, b| a.unit.to_lowercase().cmp(&b.unit.to_lowercase()));
    out
}

#[derive(Clone, Debug)]
pub struct DockerContainer {
    pub id: String,
    pub name: String,
    pub image: String,
    pub status: String,
    pub state: String,
}

impl DockerContainer {
    pub fn short_id(&self) -> String {
        self.id.chars().take(12).collect()
    }
    pub fn is_running(&self) -> bool {
        self.state.eq_ignore_ascii_case("running")
    }
    pub fn badge(&self) -> (&'static str, eframe::egui::Color32, eframe::egui::Color32) {
        use crate::theme::*;
        let st = self.state.to_lowercase();
        match st.as_str() {
            "running" => ("运行中", GREEN_DARK, GREEN_BG),
            "paused" => ("已暂停", AMBER_DARK, AMBER_BG),
            "restarting" => ("重启中", BLUE_DARK, BLUE_SOFT),
            "exited" | "dead" => ("已停止", TEXT_3, BG_MUTED_2),
            "created" => ("已创建", TEXT_3, BG_MUTED_2),
            "removing" => ("删除中", AMBER_DARK, AMBER_BG),
            _ => ("未知", TEXT_3, BG_MUTED_2),
        }
    }
}

pub fn parse_docker_containers(output: &str) -> Vec<DockerContainer> {
    let mut out = Vec::new();
    for raw in output.lines() {
        let line = raw.trim_end_matches(['\r', '\n']);
        if line.trim().is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split('\t').collect();
        if parts.len() < 5 {
            continue;
        }
        let id = parts[0].trim();
        if id.is_empty() {
            continue;
        }
        out.push(DockerContainer {
            id: id.to_string(),
            name: parts[1].trim().to_string(),
            image: parts[2].trim().to_string(),
            status: parts[3].trim().to_string(),
            state: parts[4].trim().to_string(),
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

pub fn friendly_systemd_error(raw: &str) -> String {
    let lower = raw.to_lowercase();
    let trimmed = raw.trim();
    if lower.contains("not been booted with systemd") || lower.contains("failed to connect to bus") {
        "远端主机未以 systemd 引导，或当前会话无法连接到系统总线（systemd 不可用）".into()
    } else if lower.contains("permission denied") || lower.contains("interactive authentication required") || lower.contains("access denied") {
        format!("当前 SSH 用户权限不足，无法操作系统服务（需要 root 或 polkit 授权）：{trimmed}")
    } else if lower.is_empty() {
        "远端未返回服务列表".into()
    } else {
        trimmed.chars().take(600).collect()
    }
}

pub fn friendly_docker_error(raw: &str) -> String {
    let lower = raw.to_lowercase();
    let trimmed = raw.trim();
    if lower.contains("not found") || lower.contains("no such file") || lower.contains("command not found") {
        "远端主机未安装 Docker，或 docker 命令不在 PATH 中".into()
    } else if lower.contains("permission denied") || lower.contains("got permission denied") {
        "当前 SSH 用户无权访问 Docker daemon（可使用 root，或把用户加入 docker 组）".into()
    } else if lower.contains("cannot connect to the docker daemon") || lower.contains("is the docker daemon running") {
        "无法连接到远端 Docker daemon，请确认 docker 服务正在运行".into()
    } else if lower.is_empty() {
        "远端未返回容器列表".into()
    } else {
        trimmed.chars().take(600).collect()
    }
}

#[derive(Clone, Debug)]
pub struct TimerInfo {
    pub unit: String,
    pub activates: String,
    pub next: String,
    pub left: String,
    pub last: String,
    pub passed: String,
}

impl TimerInfo {
    pub fn badge(&self) -> (&'static str, eframe::egui::Color32, eframe::egui::Color32) {
        use crate::theme::*;
        let active = self.activates.trim().is_empty() || self.left.contains("left") || self.left.contains("等待");
        if active { ("已排程", BLUE_DARK, BLUE_SOFT) } else { ("—", TEXT_3, BG_MUTED_2) }
    }
}

pub fn parse_timers(output: &str) -> Vec<TimerInfo> {
    let mut out = Vec::new();
    for raw in output.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with("NEXT") || line.starts_with("LIST") || line.starts_with("0 timers") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() < 4 {
            continue;
        }
        let unit = parts[parts.len() - 2].to_string();
        let activates = parts[parts.len() - 1].to_string();
        if !unit.contains(".timer") && !activates.contains(".service") {
            continue;
        }
        let mid = &parts[..parts.len() - 2];
        let left_idx = mid.iter().position(|p| *p == "left" || p.to_lowercase().contains("left"));
        let (next, left) = if let Some(i) = left_idx {
            let ltxt = if i > 0 { format!("{} {}", mid[i - 1], mid[i]) } else { mid[i].to_string() };
            (mid[..i.saturating_sub(1)].join(" "), ltxt)
        } else {
            (mid.join(" "), String::new())
        };
        out.push(TimerInfo { unit, activates, next, left, last: String::new(), passed: String::new() });
        if out.len() >= 200 { break; }
    }
    out.sort_by(|a, b| a.unit.cmp(&b.unit));
    out
}

#[derive(Default)]
pub struct ServicesState {
    pub session_id: Option<u64>,
    pub items: Vec<ServiceInfo>,
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub search: String,
    pub filter: String,
    /// 正在执行的操作（"start:unit.service" 等）
    pub pending: Option<String>,
    /// 0 = 服务，1 = 定时器
    pub tab: usize,
    pub timers: Vec<TimerInfo>,
    pub timers_loaded: bool,
    pub timers_loading: bool,
    pub timers_error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DockerResource {
    pub id: String,
    pub name: String,
    pub extra: String,
    pub size: String,
}

#[derive(Default)]
pub struct DockerState {
    pub session_id: Option<u64>,
    pub items: Vec<DockerContainer>,
    pub loaded: bool,
    pub loading: bool,
    pub error: Option<String>,
    pub search: String,
    pub filter: String,
    pub pending: Option<String>,
    /// 0 = 容器，1 = 镜像，2 = 卷，3 = 网络
    pub tab: usize,
    pub images: Vec<DockerResource>,
    pub volumes: Vec<DockerResource>,
    pub networks: Vec<DockerResource>,
    pub resources_loaded: bool,
    pub resources_loading: bool,
}

#[derive(Clone, Debug, Default)]
pub struct GitFile {
    pub status: String,
    pub path: String,
    pub staged: bool,
    pub untracked: bool,
}

#[derive(Clone, Debug, Default)]
pub struct GitCommit {
    pub hash: String,
    pub author: String,
    pub when: String,
    pub subject: String,
}

#[derive(Clone, Debug, Default)]
pub struct GitSnapshot {
    pub branch: String,
    pub ahead: String,
    pub behind: String,
    pub files: Vec<GitFile>,
    pub commits: Vec<GitCommit>,
    pub root: String,
}

pub fn parse_git_status(branch_line: &str, porcelain: &str, log: &str) -> GitSnapshot {
    let mut snap = GitSnapshot::default();
    let b = branch_line.trim();
    if let Some(rest) = b.strip_prefix("## ") {
        let mut parts = rest.split("...");
        snap.branch = parts.next().unwrap_or("HEAD").trim().to_string();
        let track = parts.next().unwrap_or("");
        for seg in track.split(|c: char| c == ' ' || c == ',') {
            if let Some(n) = seg.strip_prefix("ahead ") { snap.ahead = n.trim().to_string(); }
            if let Some(n) = seg.strip_prefix("behind ") { snap.behind = n.trim().to_string(); }
        }
    }
    for line in porcelain.lines() {
        if line.starts_with("## ") || line.trim().is_empty() { continue; }
        let bytes = line.as_bytes();
        if bytes.len() < 3 { continue; }
        let x = bytes[0] as char;
        let y = bytes[1] as char;
        let path = line[3..].trim().to_string();
        let path = if let Some((_, to)) = path.split_once(" -> ") { to.to_string() } else { path };
        let status = if x == '?' { "未跟踪".to_string() }
            else if x == 'A' { "新增".to_string() }
            else if x == 'D' || y == 'D' { "删除".to_string() }
            else if x == 'R' { "重命名".to_string() }
            else if x == 'M' || y == 'M' { "修改".to_string() }
            else { format!("{}{}", x, y).trim().to_string() };
        snap.files.push(GitFile {
            status,
            path,
            staged: x != ' ' && x != '?',
            untracked: x == '?',
        });
    }
    for line in log.lines() {
        let p: Vec<&str> = line.splitn(4, '\t').collect();
        if p.len() == 4 {
            snap.commits.push(GitCommit { hash: p[0].to_string(), author: p[1].to_string(), when: p[2].to_string(), subject: p[3].to_string() });
        }
    }
    snap
}