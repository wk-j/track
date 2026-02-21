# track

A file-watching command runner with scrollable TUI output. Watches directories for filesystem changes and re-executes a shell command, displaying output in a scrollable, ANSI-color-aware terminal buffer.

## Install

```
cargo install --path .
```

## Usage

```
track -c <COMMAND> [-d <DIR>...] [-t <DIR>...]
```

### Options

| Flag | Description |
|------|-------------|
| `-c <CMD>` | Command to run |
| `-d <DIR>` | Watch a directory (non-recursive, repeatable) |
| `-t <DIR>` | Watch a directory tree (recursive, repeatable) |
| `-x <PAT>` | Glob pattern to exclude (repeatable) |
| `-e <EXT>` | Only trigger on this file extension (repeatable) |
| `-f` | Follow tail of output |
| `-r` | Show "running.." indicator |
| `-i` | Incremental output (implies `-r`) |
| `-s <MS>` | Stabilization delay in ms (default: 200) |
| `-g` | Show debug info |

### Examples

```
track -t src -c "cargo build 2>&1"
track -t src -x "*.log" -c "make test" -f
track -d . -c "ls -la" -i
track -t . -e rs -e toml -c "cargo test 2>&1"
```

## Keys

| Key | Action |
|-----|--------|
| `j/k`, Up/Down | Scroll vertically |
| `h/l`, Left/Right | Scroll horizontally |
| `g/G`, Home/End | Top / bottom |
| PgUp/PgDn | Page scroll |
| Ctrl-u/d | Half-page scroll |
| Space | Manual re-run |
| `q` | Quit |

## License

BSD-3-Clause
