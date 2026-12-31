# ArchiveIntake｜每日交收核對工作台

供應商或分店每日各自交一份 ZIP。**邊間漏交？邊間交咗昨日數據？入面有新舊兩份報表？** ArchiveIntake 先按預期來源及報表日期核對，全部通過才收件到新資料夾；之後可以核對收據及原樣輸出的 SHA-256。

**v0.4.0 Preview** · [English](README.md) · [安全範圍](docs/SAFETY.md) · [Profile 設定](docs/PROFILES.md) · [驗收](docs/VALIDATION.md)

![本機 Windows 實際繁體中文介面](docs/windows-profile.zh-HK.png)

### 快速試用

1. 解開 Windows x64 portable ZIP，保留兩個 EXE 在同一資料夾，執行 `ArchiveIntake-Desktop.exe`。無需管理員權限；未簽署，唔好繞過裝置政策。
2. 按「開啟清單」選 `examples/delivery-profile.json`，日期設 2026-12-31。
3. 加入 `examples/profile-fixtures` 內兩份 ZIP 再預覽。試下只留 north ZIP，工具會指出 south 漏交。兩份都通過先可以確認收件。
4. 揀一個未存在的新資料夾，確認收件。用「核對收據」檢查有否遺失或被改動的檔案；「私隱摘要」只顯示統計數字，唔包括路徑、檔名及雜湊。
5. 「新建／編輯清單」可以另存本機 JSON。簡易模式維持舊版功能，只檢查已提供 ZIP，不能發現整份來源漏交。

支援 EN／繁體中文介面、手動指定來源、檔名日期模板、選填／必須文件、CSV/TSV 欄名和行數，以及可指定日期欄位核對。內容公式提示只係提示，資料不會因此被清理。工具不會開啟輸出文件、上傳資料或修改原件。收件經過暫存、核對，最後用不覆蓋方式交付。如果中斷，`.archive-intake-stage-…` 資料夾並非完成收件，應先核對，工具不會自動刪除。

只支援有上限的普通 ZIP32，非通用壓縮工具、防毒軟件、寄件者身份驗證或內容清理工具。完整 CLI 指令及限制見 [英文版](README.md)。

