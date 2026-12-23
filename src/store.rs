use crate::models::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// 本机配置存储。首次启动时会在数据目录创建以下文件 / 目录：
/// - data.json          主配置（主机、隧道、片段、设置、真实操作记录）
/// - known_hosts.json   首次连接时记录的 SSH 主机指纹（TOFU）
/// - keys/              应用密钥库
/// - downloads/         SFTP 下载目录
/// - backups/           配置导出目录
pub struct Store {
    pub dir: PathBuf,
    pub data_file: PathBuf,
    pub known_hosts_file: PathBuf,
    pub keys_dir: PathBuf,
    pub downloads_dir: PathBuf,
    pub backups_dir: PathBuf,
}

impl Store {
    pub fn new(dir: PathBuf) -> Self {
        let data_file = dir.join("data.json");
        let known_hosts_file = dir.join("known_hosts.json");
        let keys_dir = dir.join("keys");
        let downloads_dir = dir.join("downloads");
        let backups_dir = dir.join("backups");
        let _ = fs::create_dir_all(&dir);
        let _ = fs::create_dir_all(&keys_dir);
        let _ = fs::create_dir_all(&downloads_dir);
        let _ = fs::create_dir_all(&backups_dir);
        Self {
            dir,
            data_file,
            known_hosts_file,
            keys_dir,
            downloads_dir,
            backups_dir,
        }
    }

    /// 读取已有配置；不存在或损坏时创建一份空白但结构完整的 data.json。
    pub fn load_or_initialize(&self) -> AppData {
        let mut data: Option<AppData> = None;
        if self.data_file.exists() {
            match fs::read_to_string(&self.data_file)
                .ok()
                .and_then(|s| serde_json::from_str::<AppData>(&s).ok())
            {
                Some(parsed) => data = Some(parsed),
                None => {
                    let backup = self.dir.join(format!("data.corrupt.{}.json", now_ts()));
                    let _ = fs::rename(&self.data_file, backup);
                }
            }
        }
        let data = data.unwrap_or_else(|| {
            let fresh = empty_data();
            let _ = self.save_data(&fresh);
            fresh
        });
        // 保证 known_hosts.json 在首次启动时即存在，用户可直接查看或备份。
        if !self.known_hosts_file.exists() {
            self.save_known_hosts(&BTreeMap::new());
        }
        data
    }

    pub fn save_data(&self, data: &AppData) -> Result<(), String> {
        let _ = fs::create_dir_all(&self.dir);
        let json = serde_json::to_string_pretty(data).map_err(|e| e.to_string())?;
        let tmp = self.data_file.with_extension("json.tmp");
        fs::write(&tmp, json).map_err(|e| e.to_string())?;
        restrict_permissions(&tmp);
        if fs::rename(&tmp, &self.data_file).is_err() {
            let _ = fs::remove_file(&self.data_file);
            fs::rename(&tmp, &self.data_file).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn known_hosts(&self) -> BTreeMap<String, String> {
        fs::read_to_string(&self.known_hosts_file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_known_hosts(&self, map: &BTreeMap<String, String>) {
        if let Ok(json) = serde_json::to_string_pretty(map) {
            let _ = fs::write(&self.known_hosts_file, json);
            restrict_permissions(&self.known_hosts_file);
        }
    }

    /// 导出不包含密码与口令的配置备份，返回写入的文件路径。
    pub fn export_config(&self, data: &AppData) -> Result<PathBuf, String> {
        fs::create_dir_all(&self.backups_dir).map_err(|e| e.to_string())?;
        let mut safe = data.clone();
        for host in &mut safe.hosts {
            host.password = None;
            host.passphrase = None;
            host.remember_secret = false;
        }
        let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
        let path = self.backups_dir.join(format!("nimbus-config-{stamp}.json"));
        let json = serde_json::to_string_pretty(&safe).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| e.to_string())?;
        restrict_permissions(&path);
        Ok(path)
    }
}

/// 首次启动使用的空白配置结构（不包含任何演示或占位数据）。
pub fn empty_data() -> AppData {
    AppData {
        version: 2,
        hosts: Vec::new(),
        tunnels: Vec::new(),
        snippets: Vec::new(),
        settings: Settings::default(),
        activities: Vec::new(),
    }
}

pub fn restrict_permissions(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
}

pub fn data_dir_from_args(data_dir: Option<String>) -> PathBuf {
    if let Some(d) = data_dir {
        return PathBuf::from(shellexpand_home(&d));
    }
    if let Ok(d) = std::env::var("NIMBUS_DATA_DIR") {
        if !d.trim().is_empty() {
            return PathBuf::from(shellexpand_home(&d));
        }
    }
    if let Some(base) = dirs::config_dir() {
        base.join("nimbus-ssh")
    } else {
        PathBuf::from(".nimbus-ssh")
    }
}

pub fn shellexpand_home(input: &str) -> String {
    let trimmed = input.trim();
    if trimmed == "~" {
        return dirs::home_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|| trimmed.to_string());
    }
    if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest).to_string_lossy().to_string();
        }
    }
    trimmed.to_string()
}