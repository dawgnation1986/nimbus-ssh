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
}