#![forbid(unsafe_code)]

//! sigmaos-dust — disk usage analyzer CLI.

use std::path::PathBuf;
use std::process::ExitCode;

use sigmaos_dust_lib as dust;

fn usage() -> &'static str {
    "sigmaos-dust — disk usage analyzer\n\
     \n\
     USAGE:\n  \
       sigmaos-dust [PATH...] [OPTIONS]\n\
     \n\
     OPTIONS:\n  \
       -d, --depth N      max directory depth (0 = unlimited)\n  \
       -n, --top N        show only N largest children per dir\n  \
       -z, --min-size B   hide entries smaller than B bytes\n  \
           --min-size-str S  e.g. 1M, 500K (suffixes K/M/G/T)\n  \
       -r, --reverse      smallest first\n  \
       -s, --apparent     apparent size (file length) not blocks\n  \
           --json         machine-readable output\n  \
       -h, --help         this help\n\
     With no PATH, scans the current directory.\n"
}

fn parse_size(s: &str) -> Result<u64, String> {
    let s = s.trim();
    let (num, mult) = match s.chars().last() {
        Some('K') | Some('k') => (&s[..s.len() - 1], 1024u64),
        Some('M') | Some('m') => (&s[..s.len() - 1], 1024 * 1024),
        Some('G') | Some('g') => (&s[..s.len() - 1], 1024 * 1024 * 1024),
        Some('T') | Some('t') => (&s[..s.len() - 1], 1024u64.pow(4)),
        Some('B') | Some('b') => (&s[..s.len() - 1], 1),
        _ => (s, 1),
    };
    let n: u64 = num.trim().parse().map_err(|_| format!("bad size '{s}'"))?;
    n.checked_mul(mult)
        .ok_or_else(|| format!("size too large: '{s}'"))
}

fn run() -> Result<ExitCode, String> {
    let mut opts = dust::Options::default();
    let mut paths: Vec<PathBuf> = Vec::new();
    let mut json = false;
    let mut min_str: Option<String> = None;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print!("{}", usage());
                return Ok(ExitCode::SUCCESS);
            }
            "-d" | "--depth" => {
                i += 1;
                opts.max_depth = args
                    .get(i)
                    .and_then(|s| s.parse().ok())
                    .ok_or("--depth needs a number")?;
            }
            "-n" | "--top" => {
                i += 1;
                opts.top = Some(
                    args.get(i)
                        .and_then(|s| s.parse().ok())
                        .ok_or("--top needs a number")?,
                );
            }
            "-z" | "--min-size" | "--min-size-str" => {
                i += 1;
                let v = args.get(i).ok_or("--min-size needs a value")?;
                min_str = Some(v.clone());
            }
            "-r" | "--reverse" => opts.reverse = true,
            "-s" | "--apparent" => opts.apparent = true,
            "--json" => json = true,
            other if other.starts_with('-') => {
                return Err(format!("unknown option: {other}"));
            }
            other => paths.push(PathBuf::from(other)),
        }
        i += 1;
    }

    if let Some(ms) = min_str {
        opts.min_size = parse_size(&ms)?;
    }
    if paths.is_empty() {
        paths.push(PathBuf::from("."));
    }

    let nodes = dust::scan_forest(&paths, &opts).map_err(|e| e.to_string())?;
    if json {
        println!("{}", dust::to_json(&nodes));
    } else {
        print!("{}", dust::render(&nodes, opts.min_size));
    }
    Ok(ExitCode::SUCCESS)
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(e) => {
            eprintln!("sigmaos-dust: {e}");
            ExitCode::from(2)
        }
    }
}
