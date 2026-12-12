//! `yuanhuishan check`：解析并校验 `.yhs`，错误带**行号:列号**（D33）。
//!
//! 校验内容：JSON 语法、`version`、组件白名单、id 唯一性、能否编译成 Widget 树。
//! core 的错误只带字节偏移/类型名，行号定位放在 CLI，避免把展示逻辑塞进 core。

use std::fs;
use std::path::Path;

use yuanhuishan_core::schema::{parse_yhs, SchemaCompiler, SchemaError};

/// 校验单个文件。成功返回摘要，失败返回 `path:line:col: 错误`。
pub fn check_file(path: &Path) -> Result<String, String> {
    let src =
        fs::read_to_string(path).map_err(|e| format!("{}:0:0: 读取失败：{e}", path.display()))?;

    match parse_yhs(&src) {
        Ok(schema) => match SchemaCompiler::compile(&schema) {
            Ok(tree) => Ok(format!(
                "{}: OK（version {}，{} 个控件）",
                path.display(),
                schema.version,
                tree.len()
            )),
            Err(e) => Err(format!(
                "{}:{}: error: 编译失败：{e:?}",
                path.display(),
                line_for_error(&src, &e)
            )),
        },
        Err(e) => {
            let (line, col) = locate(&src, &e);
            let detail = describe(&e);
            Err(format!("{}:{line}:{col}: error: {detail}", path.display()))
        }
    }
}

fn describe(e: &SchemaError) -> String {
    match e {
        SchemaError::UnsupportedVersion(v) => {
            format!("不支持的 version={v}（当前只接受 1）")
        }
        SchemaError::UnknownWidget(t) => {
            format!("未知组件类型 {t:?}（不在 v1 白名单内）")
        }
        SchemaError::InvalidColor(s) => format!("非法颜色 {s:?}"),
        SchemaError::DuplicateId(id) => format!("重复的 id {id:?}（HMR 要求 id 唯一）"),
        SchemaError::InvalidPatch(msg) => format!("HMR 补丁错误：{msg}"),
        SchemaError::JsonSyntax(msg) => format!("JSON 语法错误：{msg}"),
    }
}

/// 给错误定位到 1-based 行列。
fn locate(src: &str, e: &SchemaError) -> (usize, usize) {
    match e {
        SchemaError::JsonSyntax(msg) => {
            let off = parse_byte_offset(msg).unwrap_or(0);
            line_col(src, off)
        }
        SchemaError::UnknownWidget(ty) => {
            let line = find_line(src, |l| {
                l.contains("\"type\"") && l.contains(&format!("\"{ty}\""))
            })
            .or_else(|| find_line(src, |l| l.contains("\"type\"")))
            .unwrap_or(1);
            (line, 1)
        }
        SchemaError::DuplicateId(id) => {
            let needle = format!("\"{id}\"");
            let mut hits = src
                .lines()
                .enumerate()
                .filter(|(_, l)| l.contains("\"id\"") && l.contains(&needle))
                .map(|(i, _)| i + 1);
            let first = hits.next();
            (hits.next().or(first).unwrap_or(1), 1)
        }
        SchemaError::UnsupportedVersion(_) => (
            find_line(src, |l| l.contains("\"version\"")).unwrap_or(1),
            1,
        ),
        SchemaError::InvalidColor(_) => (1, 1),
        SchemaError::InvalidPatch(_) => (1, 1),
    }
}

fn line_for_error(src: &str, e: &SchemaError) -> usize {
    locate(src, e).0
}

fn find_line(src: &str, pred: impl Fn(&str) -> bool) -> Option<usize> {
    src.lines()
        .enumerate()
        .find(|(_, line)| pred(line))
        .map(|(i, _)| i + 1)
}

/// 从 `位置 42 ...` 中取出字节偏移。
fn parse_byte_offset(msg: &str) -> Option<usize> {
    let rest = msg.strip_prefix("位置 ")?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn line_col(src: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(src.len());
    let before = &src[..offset];
    let line = before.bytes().filter(|b| *b == b'\n').count() + 1;
    let col = before
        .rfind('\n')
        .map(|i| before.len() - i)
        .unwrap_or(before.len() + 1);
    (line, col)
}

/// D47：`yuanhuishan check backend` —— core 内禁止出现引擎类型。
///
/// 与 `scripts/check_boundary.py` 同一规则：跳过 `//` 文档注释行，
/// 其余行出现 `tiny_skia` / `skia_safe` 即失败。成功返回扫描的文件数。
pub fn check_core_boundary(root: &Path) -> Result<usize, String> {
    let src = root.join("crates").join("yuanhuishan-core").join("src");
    if !src.is_dir() {
        return Err(format!("未找到 core 源码目录：{}", src.display()));
    }

    let mut files = Vec::new();
    collect_rs_files(&src, &mut files).map_err(|e| format!("遍历 {} 失败：{e}", src.display()))?;

    let mut hits = Vec::new();
    for file in &files {
        let text =
            fs::read_to_string(file).map_err(|e| format!("读取 {} 失败：{e}", file.display()))?;
        for (i, line) in text.lines().enumerate() {
            let stripped = line.trim();
            if stripped.starts_with("//") {
                continue;
            }
            if stripped.contains("tiny_skia") || stripped.contains("skia_safe") {
                let rel = file.strip_prefix(root).unwrap_or(file);
                hits.push(format!("{}:{}: {stripped}", rel.display(), i + 1));
            }
        }
    }

    if hits.is_empty() {
        Ok(files.len())
    } else {
        Err(format!("crates/core 内出现引擎类型：\n{}", hits.join("\n")))
    }
}

fn collect_rs_files(dir: &Path, out: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_rs_files(&path, out)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_file(tag: &str, content: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "yhs-check-{tag}-{}-{nanos}.yhs",
            std::process::id()
        ));
        fs::write(&path, content).unwrap();
        path
    }

    #[test]
    fn good_file_passes() {
        let path = temp_file(
            "good",
            r#"{
  "version": 1,
  "content": [
    { "type": "Button", "id": "save", "props": { "label": "保存" } }
  ]
}"#,
        );
        let out = check_file(&path).expect("应通过");
        assert!(out.contains("1 个控件"));
    }

    #[test]
    fn unknown_type_reports_line() {
        let path = temp_file(
            "bad-type",
            r#"{
  "version": 1,
  "content": [
    { "type": "Nope", "id": "x" }
  ]
}"#,
        );
        let err = check_file(&path).unwrap_err();
        assert!(err.contains(":4:1: error:"), "应给出行号 4，实际：{err}");
        assert!(err.contains("未知组件类型"));
    }

    #[test]
    fn duplicate_id_reports_second_line() {
        let path = temp_file(
            "dup-id",
            r#"{
  "version": 1,
  "content": [
    { "type": "Button", "id": "same" },
    { "type": "Button", "id": "same" }
  ]
}"#,
        );
        let err = check_file(&path).unwrap_err();
        assert!(err.contains(":5:1: error:"), "应指向第二个 id，实际：{err}");
        assert!(err.contains("重复的 id"));
    }

    #[test]
    fn json_error_reports_line_col() {
        let path = temp_file(
            "bad-json",
            "{\n  \"version\": 1,\n  \"content\": [\n    { \"type\" \"Button\" }\n  ]\n}\n",
        );
        let err = check_file(&path).unwrap_err();
        assert!(err.contains(":4:"), "JSON 错误应定位到第 4 行，实际：{err}");
    }

    #[test]
    fn unsupported_version_reports_line() {
        let path = temp_file(
            "bad-version",
            "{\n  \"version\": 9,\n  \"content\": []\n}\n",
        );
        let err = check_file(&path).unwrap_err();
        assert!(err.contains(":2:1: error:"), "应指向 version 行：{err}");
    }

    #[test]
    fn core_boundary_is_clean() {
        let root = crate::new::repo_root();
        let files = check_core_boundary(&root).expect("core 不应出现引擎类型");
        assert!(files >= 5, "至少应扫描到 core 的多个源文件，实际 {files}");
    }

    #[test]
    fn core_boundary_detects_engine_type() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("yhs-boundary-{}-{nanos}", std::process::id()));
        let src = root.join("crates/yuanhuishan-core/src");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("bad.rs"), "use tiny_skia::Pixmap;\n").unwrap();

        let err = check_core_boundary(&root).unwrap_err();
        assert!(err.contains("tiny_skia"), "{err}");

        // 文档注释里提到引擎名是允许的。
        fs::write(src.join("bad.rs"), "// core 里不能出现 tiny_skia\n").unwrap();
        assert!(check_core_boundary(&root).is_ok());
    }
}
