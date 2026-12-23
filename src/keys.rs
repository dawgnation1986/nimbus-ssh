use crate::models::{KeyInfo, KeySource};
use eframe::egui;
use ssh_key::{HashAlg, LineEnding, PrivateKey, PublicKey};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

fn algo_label(pk: &PublicKey) -> String {
    match pk.algorithm().as_str() {
        "ssh-ed25519" => "Ed25519".into(),
        s if s.starts_with("ssh-rsa") => "RSA".into(),
        s if s.starts_with("ecdsa") => "ECDSA".into(),
        other => other.to_string(),
    }
}

fn read_public_for(private_path: &Path) -> Option<PublicKey> {
    if let Ok(text) = fs::read_to_string(private_path) {
        if let Ok(pk) = PrivateKey::from_openssh(&text) {
            return Some(pk.public_key().clone());
        }
    }
    let pub_path = PathBuf::from(format!("{}.pub", private_path.to_string_lossy()));
    if let Ok(text) = fs::read_to_string(&pub_path) {
        if let Ok(pk) = PublicKey::from_openssh(text.trim()) {
            return Some(pk);
        }
    }
    None
}

pub fn inspect_key(path: &Path, source: KeySource) -> Option<KeyInfo> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let content = fs::read_to_string(path).ok()?;
    if !content.contains("PRIVATE KEY") {
        return None;
    }
    let name = path.file_name()?.to_string_lossy().to_string();
    let modified = meta
        .modified()
        .ok()
        .map(|t| chrono::DateTime::<chrono::Local>::from(t).timestamp());
    let encrypted = PrivateKey::from_openssh(&content)
        .err()
        .map(|e| matches!(e, ssh_key::Error::Encrypted))
        .unwrap_or(false)
        || content.contains("ENCRYPTED");
    let parsed = PrivateKey::from_openssh(&content).ok();
    let (algorithm, fingerprint, comment, public_key) = if let Some(pk) = &parsed {
        let pubk = pk.public_key();
        (
            if pk.algorithm().is_rsa() { "RSA".to_string() } else { algo_label(pubk) },
            pubk.fingerprint(HashAlg::Sha256).to_string(),
            pk.comment().to_string(),
            pubk.to_openssh().ok(),
        )
    } else if let Some(pubk) = read_public_for(path) {
        (
            algo_label(&pubk),
            pubk.fingerprint(HashAlg::Sha256).to_string(),
            pubk.comment().to_string(),
            pubk.to_openssh().ok(),
        )
    } else {
        (
            "私钥".to_string(),
            "已加密 · 需口令解锁".to_string(),
            String::new(),
            None,
        )
    };
    Some(KeyInfo {
        name,
        path: path.to_path_buf(),
        algorithm,
        fingerprint,
        comment,
        public_key,
        encrypted,
        source,
        modified,
        size: meta.len(),
    })
}

pub fn list_keys(app_keys_dir: &Path) -> Vec<KeyInfo> {
    // 仅列出应用自有密钥目录中的应用密钥；系统 ~/.ssh 中的密钥必须由用户通过“导入私钥”显式导入。
    let mut keys: Vec<KeyInfo> = Vec::new();
    if let Ok(rd) = fs::read_dir(app_keys_dir) {
        for entry in rd.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".pub") || name.starts_with('.') {
                continue;
            }
            if let Some(info) = inspect_key(&path, KeySource::App) {
                keys.push(info);
            }
        }
    }
    keys.sort_by(|a, b| a.name.cmp(&b.name));
    keys
}

pub fn sanitize_key_name(input: &str) -> String {
    let mut s: String = input
        .trim()
        .trim_end_matches(".pub")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    while s.starts_with('.') {
        s.remove(0);
    }
    if s.is_empty() {
        s = "id_ed25519".into();
    }
    s
}

fn unique_key_base(keys_dir: &Path, base: &str) -> String {
    let mut candidate = base.to_string();
    let mut i = 2;
    while keys_dir.join(&candidate).exists() || keys_dir.join(format!("{candidate}.pub")).exists() {
        candidate = format!("{base}_{i}");
        i += 1;
    }
    candidate
}

fn write_private(path: &Path, content: &str) -> Result<(), String> {
    let mut opts = fs::OpenOptions::new();
    opts.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path).map_err(|e| format!("写入私钥失败：{e}"))?;
    f.write_all(content.as_bytes()).map_err(|e| format!("写入私钥失败：{e}"))?;
    crate::store::restrict_permissions(path);
    Ok(())
}

pub fn generate_key(
    keys_dir: &Path,
    name_input: &str,
    comment: &str,
    passphrase: &str,
) -> Result<KeyInfo, String> {
    fs::create_dir_all(keys_dir).map_err(|e| e.to_string())?;
    let base = unique_key_base(keys_dir, &sanitize_key_name(name_input));
    let mut rng = rand::rngs::OsRng;
    let mut key = PrivateKey::random(&mut rng, ssh_key::Algorithm::Ed25519)
        .map_err(|e| format!("生成密钥失败：{e}"))?;
    if !comment.trim().is_empty() {
        key.set_comment(comment.trim());
    }
    let public = key.public_key().clone();
    let mut pub_line = public.to_openssh().map_err(|e| format!("导出公钥失败：{e}"))?;
    if public.comment().is_empty() && !comment.trim().is_empty() {
        pub_line.push(' ');
        pub_line.push_str(comment.trim());
    }
    pub_line.push('\n');
    let stored = if passphrase.is_empty() {
        key.clone()
    } else {
        key.encrypt(&mut rng, passphrase.as_bytes())
            .map_err(|e| format!("加密私钥失败：{e}"))?
    };
    let pem = stored
        .to_openssh(LineEnding::LF)
        .map_err(|e| format!("导出私钥失败：{e}"))?;
    let private_path = keys_dir.join(&base);
    let public_path = keys_dir.join(format!("{base}.pub"));
    write_private(&private_path, &pem)?;
    fs::write(&public_path, &pub_line).map_err(|e| format!("写入公钥失败：{e}"))?;
    inspect_key(&private_path, KeySource::App).ok_or_else(|| "密钥已生成，但读取元数据失败".to_string())
}

pub fn import_key(keys_dir: &Path, source_path: &str) -> Result<KeyInfo, String> {
    fs::create_dir_all(keys_dir).map_err(|e| e.to_string())?;
    let src = PathBuf::from(crate::store::shellexpand_home(source_path));
    let content = fs::read_to_string(&src).map_err(|e| format!("无法读取私钥文件：{e}"))?;
    if !content.contains("BEGIN OPENSSH PRIVATE KEY") {
        return Err("仅支持 OpenSSH 格式的私钥（以 -----BEGIN OPENSSH PRIVATE KEY----- 开头）".into());
    }
    let raw_name = src
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "id_ed25519".into());
    let base_input = raw_name.trim_end_matches(".pub");
    let base = unique_key_base(keys_dir, &sanitize_key_name(base_input));
    let dst = keys_dir.join(&base);
    write_private(&dst, &content)?;
    let src_pub = PathBuf::from(format!("{}.pub", src.to_string_lossy()));
    if let Ok(pub_text) = fs::read_to_string(&src_pub) {
        let _ = fs::write(keys_dir.join(format!("{base}.pub")), pub_text);
    }
    inspect_key(&dst, KeySource::App).ok_or_else(|| "导入失败：无法解析该私钥".to_string())
}

pub fn delete_app_key(keys_dir: &Path, name: &str) -> Result<(), String> {
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err("非法的密钥文件名".into());
    }
    let path = keys_dir.join(name);
    if !path.exists() {
        return Err("密钥文件不存在".into());
    }
    fs::remove_file(&path).map_err(|e| format!("删除私钥失败：{e}"))?;
    let _ = fs::remove_file(keys_dir.join(format!("{name}.pub")));
    Ok(())
}

pub fn copy_to_clipboard(ctx: &egui::Context, text: &str) -> bool {
    ctx.copy_text(text.to_string());
    true
}