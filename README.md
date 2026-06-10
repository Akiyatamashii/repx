# repx

[中文](README_TW.md)

`repx` is a Rust-based batch string replacement tool for CSV files.

License: [GPLv3 or later](LICENSE)

It:

- recursively scans a target folder
- finds all `.csv` files
- applies string replacements from `replace.txt` in the same directory
- creates a one-time ZIP backup before the first non-dry run
- creates a `.bak` backup for each modified file
- writes execution logs to `repx.log` and also prints to the terminal

## Requirements

- Rust 1.85 or newer, or any toolchain that supports `edition = "2024"`

## Build

```bash
cargo build --release
```

## Usage

`repx` uses `clap` for command parsing and help output. You can also check the generated help directly.

```bash
repx [target-folder] [--debug] [--dry-run] [--bench]
repx config
repx config path <target-folder>
repx config lang <lang>
cargo bench
```

### Options

- `<target-folder>`: target folder to process; the tool recursively searches for all `.csv` files inside it
- `--debug` / `-d`: show more detailed processing information
- `--dry-run` / `-n`: preview changes only; no files are written and no backups are created
- `--bench`: run in timing mode, print phase timings, and disable progress output
- `repx config`: show all settings in `repx.toml`
- `repx config path <target-folder>`: update the target folder and reset the first-backup state to incomplete
- `repx config lang <lang>`: pin a language; use an empty string to clear the override and return to auto-detection. If the matching `lang/<lang>.toml` does not exist, the setting is not changed

### Default Behavior

- If `repx` is run without `<target-folder>`, it first reads `repx.toml` from the executable directory
- If `repx.toml` does not exist, the executable directory is used as the default target folder
- `repx.toml` stores `path`, `first_backup_done`, and `lang`
- If `lang` is set in `repx.toml`, the corresponding `lang/<code>.toml` override is loaded directly and system language detection is skipped
- If `lang` is not set, the program auto-detects the system language and then tries to load `lang/<code>.toml`
- Missing translation keys fall back to the built-in English strings

### Examples

```bash
repx
repx config
repx data
repx data --debug
repx data --dry-run
repx data --bench
repx config path data
repx config lang zh-TW
cargo bench
```

### Benchmark

The project provides two benchmark layers:

- `cargo bench` runs Criterion against fixed fixtures in `benches/fixtures/repx/`, which is useful for comparing stable changes in core logic
- `repx --bench <target-folder>` measures a real folder in phases, including rule loading, CSV scanning, the first ZIP backup, per-file replacement, and total elapsed time

## `replace.txt` Format

The program reads `replace.txt` from the current working directory at runtime.

Each line defines one replacement rule:

```txt
old_string=new_string
```

### Rule Details

- the first `=` splits the left and right sides
- the left side is the string to be replaced
- the right side is the replacement string
- if the right side is `[rm]`, the left side is removed, meaning it is replaced with an empty string
- blank lines are ignored
- lines starting with `#` are treated as comments
- UTF-8 BOM is supported
- both CSV files and `replace.txt` must be UTF-8; if UTF-16 or another encoding is detected, the program stops and returns an error

### Example

```txt
# rename old field names to new ones
old_name=new_name
foo=bar
abc=b=c
remove_me=[rm]
```

In the example above, `abc=b=c` is parsed as:

- original string: `abc`
- replacement string: `b=c`

`remove_me=[rm]` is parsed as:

- original string: `remove_me`
- replacement string: empty string

## Execution Flow

1. Check whether the target folder exists and is a directory
2. Read `replace.txt` from the current working directory
3. Recursively scan the target folder for `.csv` files
4. If this is the first non-dry run, create the ZIP backup and write the completed state to `repx.toml`
5. Apply the replacement rules one by one
6. In normal mode, create a `.bak` backup before writing the modified file back
7. Record results and errors in `repx.log`

## Output Files

In the current working directory where the program is run, the following files are created or updated:

- `repx.log`: execution log
- `repx.backup.zip`: one-time backup created before the first non-dry run

In normal mode, if a CSV file is modified, the following file is created next to it:

- `original_name.csv.bak`

## Notes

- replacements are plain text replacements, not CSV-field-aware semantic replacements
- replacement order follows the order in `replace.txt`
- if earlier rules change the content, later rules may still apply to the modified text
- `--dry-run` does not create `.bak` files or write to the original files
- `--dry-run` does not create the ZIP backup
- if an error occurs during processing, the program exits with a non-zero status code

## Testing

```bash
cargo test
```

## License

This project is licensed under the GNU General Public License v3.0 or later. See [LICENSE](LICENSE) for details.

## Language Templates

`example.toml` provides a translation template. You can copy it to files such as `lang/zh-TW.toml` or `lang/ja.toml`, then override only the keys you need.
