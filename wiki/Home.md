# SigmaOS-dust

Disk usage analyzer — reclaimable-space treemap report answering where did my disk go

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `disk-usage`, `du-tree`, `size-aggregation`, `json-export`
- **Depends on:** none declared
- **Test evidence:** `cargo test: 12 tests green (unit + CLI fixtures); clippy -D warnings clean`
- **Next milestone:** Bar-graph render; -x filesystem boundary; hardlink dedup

## Overview

Disk usage analyzer for SigmaOS — a `du`/`dust`-style tree view that
answers "where did my disk go". Complements SigmaOS-system-cleaner
(which finds junk) by showing the full usage breakdown.

## Features

- Recursive directory scan with per-directory totals
- **du semantics**: allocated blocks (`st_blocks`×512) by default;
  `--apparent` for file lengths
- Sorted largest-first tree with `├──`/`└──` glyphs and per-entry
  percentages of the scanned total
- `--depth N` level limit, `-n/--top N` per-dir truncation,
  `--min-size`/`--min-size-str` pruning (`3K`, `1.5M`, …)
- `--reverse` smallest-first, `--json` machine-readable output
- Symlinks counted as leaves — never followed; unreadable entries
  skipped like `du`
- Multi-root scans with combined `(total)` line

## Usage

```sh
sigmaos-dust ~                 # usage tree of home
sigmaos-dust /var --depth 2    # two levels
sigmaos-dust --top 10 /        # only 10 largest children per dir
sigmaos-dust --json . > usage.json
sigmaos-dust -s --min-size-str 10M ~/Downloads
```

## Library

```rust
let nodes = sigmaos_dust_lib::scan_forest(&paths, &opts)?;
print!("{}", sigmaos_dust_lib::render(&nodes, opts.min_size));
```

## Development

```sh
cargo build && cargo test          # 12 tests
cargo clippy --all-targets --all-features -- -D warnings
cargo fmt --all -- --check
```

## Known limitations

- No interactive UI / terminal-width-aware bars (dust's signature bar
  graph is simplified to percentages)
- No mount-point awareness — crossing filesystems counts everything
  under the root (unlike `du -x`); use `--depth` to bound scans
- No hardlink dedup (same inode counted per path, like `du` default)
- No progress/cancel for huge trees; single-threaded walk

## See Above

- Inspired by `dust` (bootandy/dust), du(1) semantics.

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-dust)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
