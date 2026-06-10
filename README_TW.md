# repx

[English](README.md)

`repx` 是一個用 Rust 寫的 CSV 批次字串替換工具。

授權： [GPLv3 或更新版本](LICENSE)

它會：

- 遞迴掃描你指定的資料夾
- 找出所有副檔名為 `.csv` 的檔案
- 依照同目錄下的 `replace.txt` 規則做字串替換
- 在正式執行時先建立一次整包 `ZIP` 備份
- 對每個被修改的檔案建立 `.bak` 備份
- 將執行紀錄寫到 `repx.log`，並同時輸出到終端機

## 需求

- Rust 1.85 以上，或支援 `edition = "2024"` 的工具鏈

## 編譯

```bash
cargo build --release
```

## 使用方式

`repx` 目前使用 `clap` 管理命令與說明，可直接查看自動生成的 help。

```bash
repx [target-folder] [--debug] [--dry-run] [--bench]
repx config
repx config path <target-folder>
repx config lang <lang>
cargo bench
```

### 參數

- `<target-folder>`：要處理的目標資料夾，會遞迴搜尋其中所有 `.csv` 檔案
- `--debug` / `-d`：輸出更詳細的處理資訊
- `--dry-run` / `-n`：只預覽變更，不會寫入檔案，也不會建立備份
- `--bench`：以 timing 模式執行，輸出分段耗時，並關閉進度條輸出
- `repx config`：顯示 `repx.toml` 內的所有設定
- `repx config path <target-folder>`：更新目標資料夾，並把首次備份狀態重設為未完成
- `repx config lang <lang>`：固定語言，留空字串代表清除 override 並回到自動偵測；若對應的 `lang/<lang>.toml` 不存在，設定不會被修改

### 預設行為

- 如果直接執行 `repx` 時沒有提供 `<target-folder>`，程式會先讀取執行檔所在資料夾中的 `repx.toml`
- 如果 `repx.toml` 不存在，則預設以執行檔所在資料夾作為目標資料夾
- `repx.toml` 會保存 `path`、`first_backup_done` 與 `lang` 這三個欄位
- 如果 `repx.toml` 內設定了 `lang`，程式會直接載入對應的 `lang/<code>.toml` 覆蓋檔，並略過系統語言偵測
- 若沒有設定 `lang`，程式才會依系統語言自動尋找 `lang/<code>.toml`
- 缺少的翻譯 key 會回退到內建英文

### 範例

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

專案內另外提供兩層 benchmark：

- `cargo bench` 會跑 Criterion，使用 `benches/fixtures/repx/` 內的固定測試資料，適合比較核心邏輯的穩定變化
- `repx --bench <target-folder>` 會對真實資料夾輸出分段耗時，包含規則讀取、CSV 掃描、首次 ZIP 備份、逐檔替換與總耗時

## `replace.txt` 格式

程式會從「執行當下的目前工作目錄」讀取 `replace.txt`。

每一行代表一條替換規則：

```txt
舊字串=新字串
```

### 規則說明

- 以第一個 `=` 分隔左右兩邊
- 左邊是要被替換的字串
- 右邊是替換後的字串
- 如果右邊寫成 `[rm]`，代表刪除左邊字串，也就是把它替換成空字串
- 空白行會被忽略
- 以 `#` 開頭的行會被視為註解
- 支援 UTF-8 BOM
- CSV 與 `replace.txt` 都必須是 UTF-8；若偵測到 UTF-16 等其他編碼會直接停止並回報錯誤

### 範例

```txt
# 將舊欄位名稱改成新欄位名稱
old_name=new_name
foo=bar
abc=b=c
remove_me=[rm]
```

上面的 `abc=b=c` 會被解析成：

- 原字串：`abc`
- 新字串：`b=c`

`remove_me=[rm]` 會被解析成：

- 原字串：`remove_me`
- 新字串：空字串

## 執行流程

1. 檢查目標資料夾是否存在且為資料夾
2. 讀取目前工作目錄下的 `replace.txt`
3. 遞迴掃描目標資料夾中的 `.csv` 檔案
4. 如果是第一次正式執行，先建立整包 `ZIP` 備份並把完成狀態寫回 `repx.toml`
5. 依規則逐條做字串取代
6. 正式模式下，先建立 `.bak` 備份，再寫回原檔
7. 將結果與錯誤記錄到 `repx.log`

## 輸出檔案

在執行程式的目前工作目錄下，會產生或更新：

- `repx.log`：執行紀錄
- `repx.backup.zip`：第一次正式執行前建立的整包備份

正式模式下，若某個 CSV 有被修改，會在同一位置產生：

- `原檔名.csv.bak`

## 注意事項

- 替換是純文字替換，不是 CSV 欄位層級的語意替換
- 替換順序依 `replace.txt` 內的順序逐條套用
- 如果同一筆內容先被前面的規則改掉，後面的規則也可能繼續作用
- `--dry-run` 不會建立 `.bak`，也不會寫入原檔
- `--dry-run` 不會建立整包 `ZIP` 備份
- 若處理過程出現錯誤，程式最後會以非 0 狀態碼結束

## 測試

```bash
cargo test
```

## 授權

本專案採用 GNU General Public License v3.0 或更新版本，詳見 [LICENSE](LICENSE)。

## 語言範本

`example.toml` 提供翻譯範本。你可以直接複製成 `lang/zh-TW.toml`、`lang/ja.toml` 之類的檔案，再只覆蓋需要的 key。
