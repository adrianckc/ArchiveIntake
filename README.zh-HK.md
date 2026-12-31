# ArchiveIntake｜批量 ZIP 收件核對

供應商各自交一個 ZIP，每個都應該有一份 `report.csv`。**邊個漏交？邊個同時放咗新舊兩份？** ArchiveIntake 先逐個 ZIP 對清單，全部合格先可以將指定檔案收落一個新資料夾。原件不變，收據列明每份檔案來自邊個 ZIP、入面邊條路徑。

**v0.1.0 Preview**。Windows 有原生桌面介面，另有 Rust CLI；全程本機運行。今版桌面介面為英文。[English](README.md)｜[範圍及限制](docs/SAFETY.md)｜[測試證據](docs/VALIDATION.md)

### 跟樣本試一次

1. 解開 portable ZIP，保留兩個 EXE 喺同一資料夾，開 `ArchiveIntake-Desktop.exe`。毋須管理員權限；此版未簽署，不要繞過公司裝置政策。
2. 保留必須檔名 `report.csv`，在 **Add ZIP files** 揀樣本 `examples/fixtures/north.zip` 同 `south.zip`，按 **Preview batch**。即使報表喺子資料夾都搵到。
3. 加 `missing.zip` 再預覽，會見到漏檔；加 `duplicate.zip` 會見到兩個同名候選。未通過唔會寫出任何檔案。
4. 清單只留 north 同 south，再預覽。核對入面嘅路徑，揀 **Receive in a new folder**，填一個未存在嘅本機資料夾，再確認。每個來源獨立一個子資料夾，同名報表唔會互相覆蓋。
5. 睇 `receipt.json`，核對來源、檔名及 SHA-256。收據含檔名、內部路徑、雜湊，唔好當成匿名摘要外傳。如果見到 `INCOMPLETE`，就算部分檔案已經存在，都唔好用作完整交收。

必須檔名每行一個，要喺**每個** ZIP 入面啱啱好出現一次。英文大小寫視為相同；中文可用。唔收密碼 ZIP、巢狀封裝、捷徑、重複或有異常路徑嘅項目。今版只收指定文字報表、PDF、PNG、JPEG，唔支援 Office 文件或通配符。呢個係收件核對工具，唔係防毒、內容審核或高速通用解壓器。

CLI 完整指令見 [英文版](README.md#cli)。正常流程係 `preview` → 人手核對 → 用同一批參數及預覽 token 行 `receive`。研究同實測未證明有市場首創或者一般效能優勢。

