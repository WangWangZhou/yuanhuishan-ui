//! yuanhuishan-cli：`new` / `check` / `add`（W7），`dev` 热替换（W8）。
//!
//! `new` / `check` / `add` 零第三方依赖：参数解析手写，模板与组件清单用
//! `include_str!` 编进二进制。文件监听与预览窗口在 `dev` feature 下引入
//! notify + runtime + win32，关闭该 feature 即可构建无监听器的精简 CLI（D40）。

mod add;
mod check;
#[cfg(feature = "dev")]
mod dev;
mod new;

use std::path::PathBuf;

const USAGE: &str = "\
用法: yuanhuishan <命令> [参数]

命令:
  new <name> [--template default|todo] [--dir <父目录>] [--force]
      新建项目（模板内嵌，生成后可直接 cargo run）
  check <file.yhs>...        校验 .yhs（白名单 / 版本 / id 唯一性，错误带行号）
  add <组件> [--file <path>]  从 components.json 追加白名单组件
  dev [--dir ui] [--file <path>]
      监听 .yhs，保存后 diff + 局部热替换并重绘（W8）
  reload <path>              触发一次热替换（W9，尚未实现）

示例:
  yuanhuishan new demo
  cd demo && cargo run
  yuanhuishan check ui/main.yhs
  yuanhuishan add Button --file ui/main.yhs
  yuanhuishan dev --dir ui";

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
        Some("reload") => {
            eprintln!("reload —— W9/D43 尚未实现");
            2
        }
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

fn usage_error(msg: &str) -> i32 {
    eprintln!("{msg}\n\n{USAGE}");
    2
}
