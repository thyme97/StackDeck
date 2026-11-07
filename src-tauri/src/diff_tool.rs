//! 文本 Diff（P2，DevToys / 日常工作流）——行级 LCS，零依赖。
//!
//! 输出统一视图行序列（same/add/del + 文本），前端着色渲染。
//! 防炸内存：两侧各限 800 行 / 单行 4KB，超限报错提示手动缩小范围。

use serde::Serialize;

pub const MAX_LINES: usize = 800;
pub const MAX_LINE_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DiffTag {
    Same,
    Add,
    Del,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub tag: DiffTag,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffStats {
    pub added: usize,
    pub removed: usize,
    pub same: usize,
}

fn guard<'a>(text: &'a str, name: &str) -> Result<Vec<&'a str>, String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() > MAX_LINES {
        return Err(format!(
            "{name} 有 {} 行，超过上限 {MAX_LINES}，请缩小范围",
            lines.len()
        ));
    }
    if lines.iter().any(|l| l.len() > MAX_LINE_BYTES) {
        return Err(format!("{name} 存在超长行（>{MAX_LINE_BYTES} 字节）"));
    }
    Ok(lines)
}

/// 行级 LCS diff（纯函数，经典 DP；行数受 guard 上限保护）
pub fn diff_lines(a: &str, b: &str) -> Result<(Vec<DiffLine>, DiffStats), String> {
    let la = guard(a, "原文")?;
    let lb = guard(b, "新文")?;
    let n = la.len();
    let m = lb.len();
    // LCS 长度表：(n+1)×(m+1)，800×800 u32 ≈ 2.5MB 可接受
    let mut dp = vec![0u32; (n + 1) * (m + 1)];
    let idx = |i: usize, j: usize| i * (m + 1) + j;
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[idx(i, j)] = if la[i] == lb[j] {
                dp[idx(i + 1, j + 1)] + 1
            } else {
                dp[idx(i + 1, j)].max(dp[idx(i, j + 1)])
            };
        }
    }
    // 回溯生成统一序列
    let mut out = vec![];
    let (mut i, mut j) = (0, 0);
    while i < n && j < m {
        if la[i] == lb[j] {
            out.push(DiffLine {
                tag: DiffTag::Same,
                text: la[i].to_string(),
            });
            i += 1;
            j += 1;
        } else if dp[idx(i + 1, j)] >= dp[idx(i, j + 1)] {
            out.push(DiffLine {
                tag: DiffTag::Del,
                text: la[i].to_string(),
            });
            i += 1;
        } else {
            out.push(DiffLine {
                tag: DiffTag::Add,
                text: lb[j].to_string(),
            });
            j += 1;
        }
    }
    while i < n {
        out.push(DiffLine {
            tag: DiffTag::Del,
            text: la[i].to_string(),
        });
        i += 1;
    }
    while j < m {
        out.push(DiffLine {
            tag: DiffTag::Add,
            text: lb[j].to_string(),
        });
        j += 1;
    }
    let stats = DiffStats {
        added: out.iter().filter(|l| l.tag == DiffTag::Add).count(),
        removed: out.iter().filter(|l| l.tag == DiffTag::Del).count(),
        same: out.iter().filter(|l| l.tag == DiffTag::Same).count(),
    };
    Ok((out, stats))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_diff_basic() {
        let a = "line1\nline2\nline3\n";
        let b = "line1\nchanged\nline3\nline4\n";
        let (lines, st) = diff_lines(a, b).unwrap();
        // 首行 same，line2 del，changed add，line3 same，line4 add
        assert_eq!(lines[0].tag, DiffTag::Same);
        assert!(lines
            .iter()
            .any(|l| l.tag == DiffTag::Del && l.text == "line2"));
        assert!(lines
            .iter()
            .any(|l| l.tag == DiffTag::Add && l.text == "changed"));
        assert!(lines
            .iter()
            .any(|l| l.tag == DiffTag::Add && l.text == "line4"));
        assert_eq!(st.added, 2);
        assert_eq!(st.removed, 1);
        assert_eq!(st.same, 2);
    }

    #[test]
    fn test_diff_identical_and_empty() {
        let (lines, st) = diff_lines("a\nb\n", "a\nb\n").unwrap();
        assert!(lines.iter().all(|l| l.tag == DiffTag::Same));
        assert_eq!(st.added + st.removed, 0);
        let (lines, st) = diff_lines("", "x\n").unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(st.added, 1);
        let (_, st) = diff_lines("", "").unwrap();
        assert_eq!(st.added + st.removed + st.same, 0);
    }

    #[test]
    fn test_diff_order_stable() {
        // 重排行：LCS("1,2,3","3,1,2") = "1,2" → 仅 3 增删各 1
        let a = "1\n2\n3\n";
        let b = "3\n1\n2\n";
        let (lines, st) = diff_lines(a, b).unwrap();
        assert_eq!(st.added, 1);
        assert_eq!(st.removed, 1);
        assert_eq!(st.same, 2);
        let joined: Vec<&str> = lines.iter().map(|l| l.text.as_str()).collect();
        for want in ["1", "2", "3"] {
            assert!(joined.contains(&want));
        }
    }

    #[test]
    fn test_diff_guard() {
        let big = "x\n".repeat(MAX_LINES + 1);
        assert!(diff_lines(&big, "a").is_err());
        let long = "y".repeat(MAX_LINE_BYTES + 1);
        assert!(diff_lines(&long, "a").is_err());
        assert!(diff_lines("a\n", "b\n").is_ok());
    }
}

#[tauri::command]
pub fn text_diff(a: String, b: String) -> Result<(Vec<DiffLine>, DiffStats), String> {
    diff_lines(&a, &b)
}
