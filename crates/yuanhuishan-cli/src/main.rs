//! yuanhuishan-cli：`new` / `check` / `add`（W7），`dev` / `reload` 热替换（W8/W9）。
//!
//! `new` / `check` / `add` / `reload` 零第三方依赖：参数解析、模板与
//! `.reload` 信号通道都只用手写逻辑/std。文件监听与预览窗口在 `dev` feature
//! 下引入 notify + runtime + win32，关闭该 feature 即可构建无监听器的精简 CLI（D40）。

mod add;
mod check;
#[cfg(feature = "dev")]
mod dev;
mod new;
mod reload_channel;

use std::path::PathBuf;

const USAGE: &str = "\
用法: yuanhuishan <命令> [参数]

命令:
  new <name> [--template default|todo] [--dir <父目录>] [--force]
      新建项目（模板内嵌，生成后可直接 cargo run）
  check <file.yhs>...        校验 .yhs（白名单 / 版本 / id 唯一性，错误带行号）
  check backend              core 边界扫描 + 列出编译期可用后端（D47）
  add <组件> [--file <path>]  从 components.json 追加白名单组件
  dev [--dir ui] [--file <path>]
      监听 .yhs，保存后 diff + 局部热替换、状态回填并重绘（W8/W9）
  reload <path>              校验 .yhs 后给运行中的 dev 发一次热替换信号（W9）

示例:
  yuanhuishan new demo
  cd demo && cargo run
  yuanhuishan check ui/main.yhs
  yuanhuishan add Button --file ui/main.yhs
  yuanhuishan dev --dir ui
  yuanhuishan reload ui/main.yhs";

fn main() {
    std::process::exit(run());
}

fn run() -> i32 {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("new") => cmd_new(&args[1..]),
        Some("check") => cmd_check(&args[1..]),
        Some("add") => cmd_add(&args[1..]),
        Some("dev") => cmd_dev(&args[1..]),
        Some("reload") => cmd_reload(&args[1..]),
        Some("help" | "--help" | "-h") | None => {
            println!("{USAGE}");
            0
        }
        Some(other) => {
            eprintln!("未知命令 {other:?}\n\n{USAGE}");
            2
        }
    }
}

fn cmd_new(args: &[String]) -> i32 {
    let mut name: Option<String> = None;
    let mut template = String::from("default");
    let mut parent = PathBuf::from(".");
    let mut force = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--template" => match args.get(i + 1) {
                Some(v) => {
                    template = v.clone();
                    i += 2;
                }
                None => return usage_error("--template 缺少参数"),
            },
            "--dir" => match args.get(i + 1) {
                Some(v) => {
                    parent = PathBuf::from(v);
                    i += 2;
                }
                None => return usage_error("--dir 缺少参数"),
            },
            "--force" => {
                force = true;
                i += 1;
            }
            other if other.starts_with('-') => {
                return usage_error(&format!("new 不认识的选项 {other:?}"))
            }
            other => {
                if name.is_some() {
                    return usage_error("new 只接受一个项目名");
                }
                name = Some(other.to_string());
                i += 1;
            }
        }
    }

    let Some(name) = name else {
        return usage_error("new 需要项目名，例如：yuanhuishan new demo");
    };

    match new::create(&name, &template, &parent, force) {
        Ok(dest) => {
            println!("已生成项目：{}", dest.display());
            println!("下一步：cd {} && cargo run", dest.display());
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn cmd_check(args: &[String]) -> i32 {
    // D47：`yuanhuishan check backend` = core 边界扫描 + 编译期后端清单。
    if args == ["backend"] {
        return cmd_check_backend();
    }

    let paths: Vec<PathBuf> = args
        .iter()
        .filter(|a| !a.starts_with('-'))
        .map(PathBuf::from)
        .collect();
    if paths.len() != args.len() {
        return usage_error("check 不接受选项，只接受 .yhs 文件路径");
    }
    if paths.is_empty() {
        return usage_error("check 需要至少一个 .yhs 文件");
    }

    let mut failed = false;
    for path in &paths {
        match check::check_file(path) {
            Ok(summary) => println!("{summary}"),
            Err(detail) => {
                eprintln!("{detail}");
                failed = true;
            }
        }
    }
    if failed {
        1
    } else {
        0
    }
}

/// D47：`check backend` 的实现。
fn cmd_check_backend() -> i32 {
    let root = new::repo_root();
    match check::check_core_boundary(&root) {
        Ok(files) => println!("core 边界 OK：扫描 {files} 个文件，零引擎类型"),
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    }

    #[cfg(feature = "dev")]
    {
        let names: Vec<String> = yuanhuishan_runtime::BackendRegistry::new()
            .available()
            .iter()
            .map(|kind| format!("{kind:?}"))
            .collect();
        println!("编译期可用后端：{}", names.join(", "));
    }
    #[cfg(not(feature = "dev"))]
    println!("编译期可用后端：未启用 dev feature，无法查询 runtime 注册表");

    0
}

fn cmd_add(args: &[String]) -> i32 {
    let mut component: Option<String> = None;
    let mut file: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--file" => match args.get(i + 1) {
                Some(v) => {
                    file = Some(PathBuf::from(v));
                    i += 2;
                }
                None => return usage_error("--file 缺少参数"),
            },
            other if other.starts_with('-') => {
                return usage_error(&format!("add 不认识的选项 {other:?}"))
            }
            other => {
                if component.is_some() {
                    return usage_error("add 只接受一个组件名");
                }
                component = Some(other.to_string());
                i += 1;
            }
        }
    }

    let Some(component) = component else {
        return usage_error("add 需要组件名，例如：yuanhuishan add Button");
    };

    match add::add(&component, file.as_deref()) {
        Ok(msg) => {
            println!("{msg}");
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn cmd_dev(args: &[String]) -> i32 {
    let mut dir: Option<String> = None;
    let mut file: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" => match args.get(i + 1) {
                Some(v) => {
                    dir = Some(v.clone());
                    i += 2;
                }
                None => return usage_error("--dir 缺少参数"),
            },
            "--file" => match args.get(i + 1) {
                Some(v) => {
                    file = Some(v.clone());
                    i += 2;
                }
                None => return usage_error("--file 缺少参数"),
            },
            other if other.starts_with('-') => {
                return usage_error(&format!("dev 不认识的选项 {other:?}"))
            }
            other => {
                if file.is_some() {
                    return usage_error("dev 只接受一个 .yhs 路径");
                }
                file = Some(other.to_string());
                i += 1;
            }
        }
    }

    #[cfg(feature = "dev")]
    {
        dev::run(dir.as_deref(), file.as_deref())
    }
    #[cfg(not(feature = "dev"))]
    {
        let _ = (dir, file);
        eprintln!("本二进制未启用 dev feature：请用默认 feature 重新构建，或运行 cargo run -p yuanhuishan-cli -- dev");
        2
    }
}

/// D43：设计器保存 `.yhs` 后走与 `dev` 完全相同的通道。
///
/// 先按 `check` 规则校验，失败不打扰运行中的 dev；成功则写 `<file>.reload`
/// 信号文件，watcher 收到后执行同一条 reload → diff → apply 链路。
fn cmd_reload(args: &[String]) -> i32 {
    let mut path: Option<PathBuf> = None;
    for arg in args {
        if arg.starts_with('-') {
            return usage_error(&format!("reload 不认识的选项 {arg:?}"));
        }
        if path.is_some() {
            return usage_error("reload 只接受一个 .yhs 路径");
        }
        path = Some(PathBuf::from(arg));
    }
    let Some(path) = path else {
        return usage_error("reload 需要 .yhs 路径，例如：yuanhuishan reload ui/main.yhs");
    };

    match check::check_file(&path) {
        Ok(summary) => println!("{summary}"),
        Err(detail) => {
            eprintln!("{detail}");
            return 1;
        }
    }

    match reload_channel::request(&path) {
        Ok(trigger) => {
            println!(
                "已写入热替换信号：{}（运行中的 dev 会立即重载）",
                trigger.display()
            );
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn usage_error(msg: &str) -> i32 {
    eprintln!("{msg}\n\n{USAGE}");
    2
}
