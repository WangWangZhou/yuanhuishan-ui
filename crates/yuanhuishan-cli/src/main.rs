//! yuanhuishan-cli：new / check / add / dev / reload
//!
//! 现状（W1）：占位骨架，不引入 clap（新增第三方依赖需按纪律先评审）。
//! N3/W7（D31–D34）再替换为 `clap` 的 derive 子命令，并接入模板与 HMR。

use std::path::PathBuf;

const USAGE: &str = "用法: yuanhuishan <new|check|add|dev|reload> [参数]\n\
  new <name> [--template default]   新建模板项目（N3/D31）\n\
  check <path>                      校验 .yhs（N3/D33）\n\
  add <component>                   插入组件片段（N3/D34）\n\
  dev [--dir ui]                    监听 .yhs + HMR（N3/D39）\n\
  reload <path>                     触发一次热替换（N3/D43）";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("new") => {
            let name = args.get(1).map(String::as_str).unwrap_or("<missing>");
            let template = flag(&args, "--template").unwrap_or("default");
            println!("yuanhuishan new {name} (template={template}) — TODO N3/D31");
        }
        Some("check") => {
            let path = args.get(1).map(PathBuf::from).unwrap_or_default();
            println!("check {} — TODO N3/D33", path.display());
        }
        Some("add") => {
            let component = args.get(1).map(String::as_str).unwrap_or("<missing>");
            println!("add {component} — TODO N3/D34");
        }
        Some("dev") => {
            let dir = flag(&args, "--dir").unwrap_or("ui");
            println!("dev watch {dir} — TODO N3/D39");
        }
        Some("reload") => {
            let path = args.get(1).map(PathBuf::from).unwrap_or_default();
            println!("reload {} — TODO N3/D43", path.display());
        }
        _ => println!("{USAGE}"),
    }
}

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1))
        .map(String::as_str)
}
