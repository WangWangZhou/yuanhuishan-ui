//! yuanhuishan-cli：new / check / add / dev / reload
//! new 走路线 A：cargo-generate 模板仓库；dev = watch .yhs + HMR。
use clap::{Parser, Subcommand};

#[derive(Parser)] #[command(name = "yuanhuishan", version)]
struct Cli { #[command(subcommand)] cmd: Cmd }

#[derive(Subcommand)]
enum Cmd {
    /// 新建模板项目（N3/M7, D31）
    New { name: String, #[arg(long, default_value = "default")] template: String },
    /// 校验 .yhs：Schema + 组件白名单（D33）
    Check { path: std::path::PathBuf },
    /// 从 components.json 白名单插入组件片段（D34）
    Add { component: String },
    /// 开发模式：监听 .yhs → HMR 热替换（D39）
    Dev { #[arg(long, default_value = "ui")] dir: std::path::PathBuf },
    /// 设计器保存后触发一次热替换（D43）
    Reload { path: std::path::PathBuf },
}

fn main() {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::New { name, template } => println!("yuanhuishan new {name} (template={template}) — TODO N3/D31"),
        Cmd::Check { path } => println!("check {:?} — TODO N3/D33", path),
        Cmd::Add { component } => println!("add {component} — TODO N3/D34"),
        Cmd::Dev { dir } => println!("dev watch {:?} — TODO N3/D39", dir),
        Cmd::Reload { path } => println!("reload {:?} — TODO N3/D43", path),
    }
}
