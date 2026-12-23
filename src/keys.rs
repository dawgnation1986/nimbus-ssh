use crate::models::{KeyInfo, KeySource};
use eframe::egui;
use ssh_key::{HashAlg, LineEnding, PrivateKey, PublicKey};
use rsa::BigUint;
use ssh_key::private::{Ed25519Keypair, RsaKeypair};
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
    generate_key_with(keys_dir, name_input, comment, passphrase, "ed25519")
}

pub fn generate_key_with(
    keys_dir: &Path,
    name_input: &str,
    comment: &str,
    passphrase: &str,
    algorithm: &str,
) -> Result<KeyInfo, String> {
    fs::create_dir_all(keys_dir).map_err(|e| e.to_string())?;
    let base = unique_key_base(keys_dir, &sanitize_key_name(name_input));
    let mut rng = rand::rngs::OsRng;
    let alg = match algorithm {
        "ecdsa-p256" => ssh_key::Algorithm::Ecdsa { curve: ssh_key::EcdsaCurve::NistP256 },
        "ecdsa-p384" => ssh_key::Algorithm::Ecdsa { curve: ssh_key::EcdsaCurve::NistP384 },
        "ecdsa-p521" => ssh_key::Algorithm::Ecdsa { curve: ssh_key::EcdsaCurve::NistP521 },
        "rsa-3072" | "rsa" => {
            let kp = RsaKeypair::random(&mut rng, 3072).map_err(|e| format!("生成 RSA 密钥失败：{e}"))?;
            let mut key = PrivateKey::from(kp);
            if !comment.trim().is_empty() { key.set_comment(comment.trim()); }
            return write_generated_key(keys_dir, &base, key, comment, passphrase);
        }
        "rsa-4096" => {
            let kp = RsaKeypair::random(&mut rng, 4096).map_err(|e| format!("生成 RSA 密钥失败：{e}"))?;
            let mut key = PrivateKey::from(kp);
            if !comment.trim().is_empty() { key.set_comment(comment.trim()); }
            return write_generated_key(keys_dir, &base, key, comment, passphrase);
        }
        _ => ssh_key::Algorithm::Ed25519,
    };
    let mut key = PrivateKey::random(&mut rng, alg)
        .map_err(|e| format!("生成密钥失败：{e}"))?;
    if !comment.trim().is_empty() {
        key.set_comment(comment.trim());
    }
    write_generated_key(keys_dir, &base, key, comment, passphrase)
}

fn write_generated_key(
    keys_dir: &Path,
    base: &str,
    mut key: PrivateKey,
    comment: &str,
    passphrase: &str,
) -> Result<KeyInfo, String> {
    let mut rng = rand::rngs::OsRng;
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
    let private_path = keys_dir.join(base);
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

// ------------------------- PuTTY .ppk 导入（未加密，Ed25519 / RSA） -------------------------

fn b64_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut buf = 0u32;
    let mut bits = 0u32;
    for c in input.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\r' | b'\n' | b' ' | b'\t' => continue,
            _ => return Err("无效的 Base64 数据".into()),
        };
        buf = (buf << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

fn ppk_read_mpint(data: &[u8], pos: &mut usize) -> Result<BigUint, String> {
    if *pos + 4 > data.len() { return Err("PPK 私钥数据不完整".into()); }
    let len = u32::from_be_bytes([data[*pos], data[*pos + 1], data[*pos + 2], data[*pos + 3]]) as usize;
    *pos += 4;
    if *pos + len > data.len() { return Err("PPK 私钥数据越界".into()); }
    let v = BigUint::from_bytes_be(&data[*pos..*pos + len]);
    *pos += len;
    Ok(v)
}

pub fn import_ppk(keys_dir: &Path, source_path: &str) -> Result<KeyInfo, String> {
    let src = PathBuf::from(crate::store::shellexpand_home(source_path));
    let text = fs::read_to_string(&src).map_err(|e| format!("无法读取 PPK 文件：{e}"))?;
    if !text.contains("PuTTY-User-Key-File-") {
        return Err("不是有效的 PuTTY .ppk 文件".into());
    }
    let mut key_type = String::new();
    let mut encryption = String::new();
    let mut comment = String::new();
    let mut public_b64 = String::new();
    let mut private_b64 = String::new();
    let mut section = 0u8;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("PuTTY-User-Key-File-") {
            if let Some((_, val)) = v.split_once(": ") { key_type = val.trim().to_string(); }
        } else if let Some(v) = line.strip_prefix("Encryption: ") {
            encryption = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("Comment: ") {
            comment = v.trim().to_string();
        } else if line.starts_with("Public-Lines:") {
            section = 1;
        } else if line.starts_with("Private-Lines:") {
            section = 2;
        } else if line.starts_with("Private-MAC:") || line.starts_with("Key-Derivation:") {
            section = 0;
        } else if section == 1 {
            public_b64.push_str(line.trim());
        } else if section == 2 {
            private_b64.push_str(line.trim());
        }
    }
    if !encryption.eq_ignore_ascii_case("none") && !encryption.is_empty() {
        return Err(format!("该 PPK 使用了加密保护（{encryption}），当前仅支持导入未加密的 PPK。请先在 PuTTYgen 中移除口令并重新导出。"));
    }
    let pub_blob = b64_decode(&public_b64)?;
    let priv_blob = b64_decode(&private_b64)?;
    if priv_blob.len() < 8 { return Err("PPK 私钥数据过短".into()); }
    let key: PrivateKey = match key_type.as_str() {
        "ssh-ed25519" => {
            let mut seed: Option<[u8; 32]> = None;
            if priv_blob.len() >= 44 {
                let len = u32::from_be_bytes([priv_blob[8], priv_blob[9], priv_blob[10], priv_blob[11]]) as usize;
                if len == 32 && priv_blob.len() >= 44 {
                    let mut s = [0u8; 32]; s.copy_from_slice(&priv_blob[12..44]); seed = Some(s);
                }
            }
            if seed.is_none() && priv_blob.len() >= 40 {
                let mut s = [0u8; 32]; s.copy_from_slice(&priv_blob[8..40]); seed = Some(s);
            }
            let seed = seed.ok_or_else(|| "无法解析 PPK 中的 Ed25519 私钥".to_string())?;
            let kp = Ed25519Keypair::from_seed(&seed);
            PrivateKey::from(kp)
        }
        "ssh-rsa" => {
            let mut pp = 8usize;
            let d = ppk_read_mpint(&priv_blob, &mut pp)?;
            let p = ppk_read_mpint(&priv_blob, &mut pp)?;
            let q = ppk_read_mpint(&priv_blob, &mut pp)?;
            let _iqmp = ppk_read_mpint(&priv_blob, &mut pp).unwrap_or_default();
            let mut ppos = 0usize;
            let _e_pub = ppk_read_mpint(&pub_blob, &mut ppos).or_else(|_| Ok::<BigUint, String>(BigUint::from(65537u32)))?;
            let n_pub = if ppos < pub_blob.len() { ppk_read_mpint(&pub_blob, &mut ppos).unwrap_or_else(|_| BigUint::from(0u32)) } else { BigUint::from(0u32) };
            let n = if n_pub > BigUint::from(0u32) { n_pub } else { &p * &q };
            let e = if _e_pub > BigUint::from(0u32) { _e_pub } else { BigUint::from(65537u32) };
            let rsa_priv = rsa::RsaPrivateKey::from_components(n, e, d, vec![p, q]).map_err(|e| format!("解析 RSA PPK 失败：{e}"))?;
            let kp = RsaKeypair::try_from(rsa_priv).map_err(|e| format!("转换 RSA 密钥失败：{e}"))?;
            PrivateKey::from(kp)
        }
        other => return Err(format!("暂不支持导入该 PPK 密钥类型：{other}（支持 ssh-ed25519 与 ssh-rsa）")),
    };
    let mut key = key;
    if !comment.is_empty() { key.set_comment(comment.as_str()); }
    fs::create_dir_all(keys_dir).map_err(|e| e.to_string())?;
    let raw_name = src.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "putty_key.ppk".into());
    let base = unique_key_base(keys_dir, &sanitize_key_name(raw_name.trim_end_matches(".ppk")));
    let pub_line = {
        let mut l = key.public_key().to_openssh().map_err(|e| format!("导出公钥失败：{e}"))?;
        if !comment.is_empty() && key.public_key().comment().is_empty() { l.push(' '); l.push_str(&comment); }
        l.push('\n'); l
    };
    let pem = key.to_openssh(LineEnding::LF).map_err(|e| format!("导出私钥失败：{e}"))?;
    let private_path = keys_dir.join(&base);
    write_private(&private_path, &pem)?;
    fs::write(keys_dir.join(format!("{base}.pub")), pub_line).map_err(|e| e.to_string())?;
    inspect_key(&private_path, KeySource::App).ok_or_else(|| "PPK 已转换，但读取密钥元数据失败".to_string())
}

// ------------------------- known_hosts 导入 / 导出 -------------------------

fn endpoint_from_host_field(field: &str) -> Vec<String> {
    let mut out = Vec::new();
    for raw in field.split(',') {
        let h = raw.trim();
        if h.is_empty() || h.starts_with("|") { continue; }
        if let Some(rest) = h.strip_prefix('[') {
            if let Some((host, port)) = rest.split_once("]:") {
                out.push(format!("{host}:{port}"));
                continue;
            }
        }
        out.push(format!("{h}:22"));
    }
    out
}

pub fn import_known_hosts_file(known_hosts_json: &Path, keys_json: &Path, source_path: &str) -> Result<(usize, usize), String> {
    let src = PathBuf::from(crate::store::shellexpand_home(source_path));
    let text = fs::read_to_string(&src).map_err(|e| format!("无法读取 known_hosts 文件：{e}"))?;
    let mut map: std::collections::BTreeMap<String, String> = fs::read_to_string(known_hosts_json).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut kmap: std::collections::BTreeMap<String, String> = fs::read_to_string(keys_json).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let mut imported = 0usize;
    let mut skipped = 0usize;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 && (parts[1].starts_with("ssh-") || parts[1].starts_with("ecdsa-") || parts[1].starts_with("sk-")) {
            if parts[0].starts_with("|1|") { skipped += 1; continue; }
            let pub_line = format!("{} {}", parts[1], parts[2]);
            if let Ok(pk) = PublicKey::from_openssh(&pub_line) {
                let fp = pk.fingerprint(HashAlg::Sha256).to_string();
                let full = pk.to_openssh().unwrap_or(pub_line);
                for ep in endpoint_from_host_field(parts[0]) {
                    map.insert(ep.clone(), fp.clone());
                    kmap.insert(ep, full.clone());
                    imported += 1;
                }
            } else { skipped += 1; }
        } else if parts.len() >= 2 && parts[1].starts_with("SHA256:") {
            map.insert(parts[0].to_string(), parts[1].to_string());
            imported += 1;
        } else {
            skipped += 1;
        }
    }
    fs::write(known_hosts_json, serde_json::to_string_pretty(&map).unwrap_or_default()).map_err(|e| format!("写入 known_hosts 失败：{e}"))?;
    fs::write(keys_json, serde_json::to_string_pretty(&kmap).unwrap_or_default()).map_err(|e| format!("写入 known_hosts 公钥缓存失败：{e}"))?;
    Ok((imported, skipped))
}

pub fn export_known_hosts_file(known_hosts_json: &Path, keys_json: &Path, dest_path: &str) -> Result<usize, String> {
    let map: std::collections::BTreeMap<String, String> = fs::read_to_string(known_hosts_json).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let kmap: std::collections::BTreeMap<String, String> = fs::read_to_string(keys_json).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let dst = PathBuf::from(crate::store::shellexpand_home(dest_path));
    if let Some(parent) = dst.parent() { let _ = fs::create_dir_all(parent); }
    let mut out = String::from("# Exported by Nimbus SSH (OpenSSH known_hosts format)\n");
    for (ep, fp) in &map {
        let host_field = if let Some((host, port)) = ep.rsplit_once(':') {
            if host.contains(':') && !host.starts_with('[') {
                format!("[{host}]:{port}")
            } else if port == "22" { host.to_string() } else { format!("[{host}]:{port}") }
        } else { ep.clone() };
        if let Some(publine) = kmap.get(ep) {
            let parts: Vec<&str> = publine.split_whitespace().collect();
            if parts.len() >= 2 {
                out.push_str(&format!("{host_field} {} {}\n", parts[0], parts[1]));
                continue;
            }
        }
        out.push_str(&format!("# {host_field} {fp} (仅指纹，暂无完整公钥)\n"));
    }
    fs::write(&dst, out).map_err(|e| format!("写入 known_hosts 导出文件失败：{e}"))?;
    Ok(map.len())
}
