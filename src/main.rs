//! kconv：Kitten 4 (.bcm) 与 Kitten N (.bcmkn) 作品互转。
//!
//! 转换建立在 NekoC 的内部标准表示上：Kitten 4 导入后就是 Kitten N 形状的工程，
//! 只是带着 `_nekocKitten4` 来源元数据，以及没有 Kitten N 对应积木的 `kitten4::` 不透明积木。
//! `verify` 用 NekoC 运行时分别按各自格式的语义运行转换前后的作品，逐帧对比状态。
mod blocks;
mod convert;
mod verify;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "kconv", version, about = "Kitten 4 与 Kitten N 作品互转")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Kitten 4 (.bcm) → Kitten N (.bcmkn)
    ToN {
        input: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        /// 转换后立即校验行为，运行这么多帧（0 表示不校验）
        #[arg(long, default_value_t = 0)]
        verify_frames: u32,
    },
    /// Kitten N (.bcmkn) → Kitten 4 (.bcm)
    #[command(name = "to-4")]
    To4 {
        input: PathBuf,
        #[arg(short, long)]
        out: PathBuf,
        #[arg(long, default_value_t = 0)]
        verify_frames: u32,
    },
    /// 按各自格式的语义运行两个作品，逐帧对比变量、场景和角色状态
    Verify {
        a: PathBuf,
        b: PathBuf,
        #[arg(long, default_value_t = 600)]
        frames: u32,
        #[arg(long, default_value_t = 1)]
        seed: u64,
    },
    /// 列出作品里转不过去的积木（不写文件）
    Check { input: PathBuf },
    /// 调试用：输出 Kitten 4 作品经过映射后、尚未检查的 Kitten N 工程
    #[command(hide = true)]
    Lowered { input: PathBuf },
}

fn load(path: &Path) -> Result<serde_json::Value> {
    let project = nekoc::project::load_project(path)?;
    Ok(nekoc::json::clone_value(&project.value))
}

fn save(path: &Path, value: &serde_json::Value) -> Result<()> {
    std::fs::write(path, nekoc::json::to_vec(value)?)
        .with_context(|| format!("写入 {} 失败", path.display()))
}

fn report(value: serde_json::Value) {
    println!("{}", serde_json::to_string_pretty(&value).unwrap());
}

fn main() -> Result<()> {
    match Cli::parse().command {
        Command::ToN { input, out, verify_frames } => {
            let (project, notes) = convert::kitten4_to_n(&load(&input)?)?;
            save(&out, &project)?;
            let mut r = serde_json::json!({"out": out, "notes": notes});
            if verify_frames > 0 {
                r["verify"] = verify::compare(&load(&input)?, &project, verify_frames, 1)?;
            }
            report(r);
        }
        Command::To4 { input, out, verify_frames } => {
            let (project, notes) = convert::n_to_kitten4(&load(&input)?)?;
            save(&out, &project)?;
            let mut r = serde_json::json!({"out": out, "notes": notes});
            if verify_frames > 0 {
                r["verify"] = verify::compare(&load(&input)?, &project, verify_frames, 1)?;
            }
            report(r);
        }
        Command::Verify { a, b, frames, seed } => {
            let r = verify::compare(&load(&a)?, &load(&b)?, frames, seed)?;
            let same = r["same"].as_bool() == Some(true);
            report(r);
            if !same {
                std::process::exit(1);
            }
        }
        Command::Check { input } => report(convert::check(&load(&input)?)?),
        Command::Lowered { input } => println!("{}", serde_json::to_string(&convert::lower_to_n(&load(&input)?)?)?),
    }
    Ok(())
}
