# STATUS — SigmaOS-dust

## State

**Beta** — working scan/render engine + CLI; 12 tests green.

## Implemented

- Recursive usage tree: `Node{name,path,size,children}` aggregation
- du-semantics sizing (`st_blocks`×512, `--apparent` fallback to len)
- Symlink-safe walk (lstat, links are leaves), permission-tolerant
- Sort desc/asc, `--depth`, `--top N`, `--min-size`/`--min-size-str`
  (`K/M/G/T` suffix parsing), `--json`, multi-root `(total)`
- `human()` units B→PiB, `percent()`, `forest_total()`
- CLI: positional paths (default `.`), all flags above, exit 2 on error

## Verification

- `cargo test`: 12 tests green — tree ordering, depth/top/min-size
  pruning, apparent sizing, JSON shape, missing-path error, multi-root
  total, symlink non-follow
- `cargo clippy --all-targets --all-features -- -D warnings`: clean
- `cargo fmt --check`: clean
- Live: `sigmaos-dust --depth 1 ~` rendered real home usage
  (9.5 MiB total, sorted tree with percentages)

## Known limitations

- No interactive bars; percentages instead of dust's block-bar graph
- No `-x` one-filesystem mode; no hardlink dedup; no progress/cancel

## Next milestones

- Optional terminal-width bar graph (dust parity)
- `--one-file-system` (st_dev boundary check)
- Hardlink inode dedup map
- Optional inotify-free incremental rescan cache
