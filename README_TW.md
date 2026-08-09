# repx

[English](README.md)

`repx` 是一個用 Rust 寫的文字檔與 Office 文件批次字串替換工具。

授權： [GPLv3 或更新版本](LICENSE)

它會：

- 遞迴掃描你指定的資料夾
- 找出支援的文字檔與 Office 文件
- 依照目前工作目錄下的 `replace.txt` 規則做字串替換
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

- `<target-folder>`：要處理的目標資料夾，會遞迴搜尋支援的文字檔與 Office 文件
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
- `repx --bench <target-folder>` 會對真實資料夾輸出分段耗時，包含規則讀取、支援檔案掃描、首次 ZIP 備份、平行替換與總耗時

### 平行處理

- 不同檔案會使用 Rayon 平行處理，平行度依 CPU 數量自動決定
- 同一檔案內的所有規則會透過多模式搜尋一次完成，不會為每條規則建立執行緒
- 統計、debug 訊息與錯誤會依掃描順序彙整，避免輸出順序因 worker 完成時間不同而改變

### Rust library API

如果將 `repx` 作為 Rust library 使用：

- `apply_replacements` 現在回傳 `Result<(String, usize)>`
- `try_apply_replacements` 提供明確的錯誤回傳 API
- `ReplacementEngine::new` 可建立共享的多模式替換引擎，適合重複處理多個檔案
- 重複來源字串會回傳錯誤，不會自動選擇其中一條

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
- 所有規則以原始內容為基準，在一次掃描中完成替換
- 同一位置有多條規則命中時，依 `replace.txt` 順序使用第一條規則
- 相同來源字串出現多次會在啟動時報錯
- 空白行會被忽略
- 以 `#` 開頭的行會被視為註解
- 支援 UTF-8 BOM
- 目標文字檔與 `replace.txt` 都必須是 UTF-8；若偵測到 UTF-16 等其他編碼會直接停止並回報錯誤

### 支援的文字格式

目前支援：`csv`、`tsv`、`txt`、`md`、`json`、`xml`、`yaml`、`yml`、`toml`、`ini`、`html`、`css`、`js`、`ts`、`sql`、`log`、`jsx`、`tsx`、`vue`、`svelte`、`scss`、`less`、`properties`、`env`、`sh`、`bat`、`ps1`。

這些格式目前都採用保留原始排版的純文字替換，不會依 JSON、XML 或 YAML 的欄位與節點進行結構化處理。

### 支援的二進位文件格式

目前支援 `DOCX`、`XLSX`、`PPTX`。程式會保留 Office ZIP package 中未處理的內容，只替換指定 XML part 內單一可見文字節點。

- DOCX：主文件、頁首頁尾、註腳、尾註、註解與文字框
- XLSX：shared strings 與 worksheet inline strings；不修改公式、數值與樣式
- PPTX：投影片、投影片版面與投影片母片文字
- 跨多個文字 run 的替換不會執行
- `DOCM`、`XLSM`、`PPTM` 及 PDF 目前不支援
- 若文件無法解析或重新封裝，該檔案會被跳過並記錄錯誤，不會寫回原檔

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
3. 遞迴掃描目標資料夾中的支援檔案
4. 如果是第一次正式執行，先建立整包 `ZIP` 備份並把完成狀態寫回 `repx.toml`
5. 以原始內容為基準，一次套用全部規則
6. 正式模式下，先建立 `.bak` 備份，再寫回原檔
7. 將結果與錯誤記錄到 `repx.log`

## 輸出檔案

在執行程式的目前工作目錄下，會產生或更新：

- `repx.log`：執行紀錄
- `repx.backup.zip`：第一次正式執行前建立的整包備份

正式模式下，若某個支援檔案有被修改，會在同一位置產生：

- `原檔名.ext.bak`

## 注意事項

- 一般文字格式使用純文字替換；Office 文件只替換支援 XML part 中的單一可見文字節點
- 重疊規則依 `replace.txt` 內的順序決定優先權
- 替換結果不會再被後續規則重複處理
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
