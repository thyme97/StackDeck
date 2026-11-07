//! SSL 证书信息（P2）：扫描应用数据目录 certs/*.pem，用 openssl 读取到期时间，
//! -checkend 判定已过期 / 30 天内到期（无需日期解析库）。

use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CertEntry {
    pub domain: String,
    pub file: String,
    pub end_date: String,
    pub expired: bool,
    pub expiring_soon: bool,
}

/// 解析 `openssl x509 -enddate` 输出 → 日期串
pub fn parse_end_date(out: &str) -> String {
    out.lines()
        .find_map(|l| l.strip_prefix("notAfter="))
        .map(str::trim)
        .unwrap_or("")
        .to_string()
}

fn domain_of_stem(stem: &str) -> String {
    stem.to_string()
}

/// openssl 可执行文件（WIN-OPENSSL：mac 固定 /usr/bin/openssl；Windows 走 find_binary
/// PATH 兜底——Git for Windows / scoop 自带 openssl.exe，找不到回落裸名由系统解析）
fn openssl_bin() -> String {
    if cfg!(windows) {
        crate::util::find_binary("openssl", false)
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| "openssl".into())
    } else {
        "/usr/bin/openssl".into()
    }
}

/// 扫描证书目录；目录不存在或 openssl 不可用返回已收集到的部分
pub fn list_certs() -> Vec<CertEntry> {
    let dir = crate::mcp_data_dir().join("sites").join("certs");
    let Ok(rd) = std::fs::read_dir(&dir) else {
        return vec![];
    };
    let mut files: Vec<std::path::PathBuf> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "pem").unwrap_or(false))
        .collect();
    files.sort();
    let mut out = vec![];
    for f in files {
        let Some(stem) = f.file_stem().map(|s| s.to_string_lossy().to_string()) else {
            continue;
        };
        let path = f.to_string_lossy().to_string();
        let end = std::process::Command::new(openssl_bin())
            .args(["x509", "-in", &path, "-noout", "-enddate"])
            .output()
            .ok()
            .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
            .map(|s| parse_end_date(&s))
            .unwrap_or_default();
        if end.is_empty() {
            continue; // 无法解析（损坏/私钥误放）
        }
        let checkend = |path: &str, secs: u32| -> bool {
            // exit code != 0 = 在 secs 秒内到期
            std::process::Command::new(openssl_bin())
                .args([
                    "x509",
                    "-in",
                    path,
                    "-noout",
                    "-checkend",
                    &secs.to_string(),
                ])
                .output()
                .map(|o| !o.status.success())
                .unwrap_or(false)
        };
        let expired = checkend(&path, 0);
        let expiring_soon = checkend(&path, 30 * 24 * 3600);
        out.push(CertEntry {
            domain: domain_of_stem(&stem),
            file: path,
            end_date: end,
            expired,
            expiring_soon,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_end_date() {
        assert_eq!(
            parse_end_date("notAfter=Aug 24 12:00:00 2028 GMT\n"),
            "Aug 24 12:00:00 2028 GMT"
        );
        assert_eq!(
            parse_end_date("notAfter=Jun  1 00:00:00 2027 GMT"),
            "Jun  1 00:00:00 2027 GMT"
        );
        assert_eq!(parse_end_date(""), "");
        assert_eq!(parse_end_date("something else"), "");
    }
}

#[tauri::command(async)]
pub fn certs_list() -> Vec<CertEntry> {
    list_certs()
}
