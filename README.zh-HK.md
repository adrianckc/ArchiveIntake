# ArchiveIntake｜每日交收核對工作台

**收到 ZIP，唔等於收到今次要用嘅報表。** 依照分店／供應商清單同報表日期先做核對，指出邊間漏交、邊份重複、邊份日期唔啱；全部通過先確認收件，並且可以核對輸出收據同 SHA-256。

**[下載 Windows x64 v1.0.0 Stable](https://github.com/adrianckc/ArchiveIntake/releases/download/v1.0.0/ArchiveIntake-1.0.0-windows-x64.zip)** · [版本檔案及校驗資料](https://github.com/adrianckc/ArchiveIntake/releases/tag/v1.0.0) · [English](README.md)

[新版 30 秒英文示範影片](docs/promotion-demo-v100.mp4)｜正式 v1.0.0 原生畫面、合成測試資料、無聲英文字幕。

本機 Windows Portable + Rust CLI（Windows/Linux），無須帳戶或雲端服務；只支援有上限的普通 ZIP32。Windows EXE 未簽署，只可收件至明確確認可信任嘅本機私人資料夾。

![本機 Windows 實際繁體中文介面](docs/windows-profile.zh-HK.png)

[30 秒實際合成樣本示範](https://github.com/adrianckc/ArchiveIntake/releases/download/v1.0.0/demo.mp4) · [與 7-Zip、PeaZip、PowerShell 及 PAD 比較（英文）](docs/COMPARISON.md) · [可重做的合成收件流程比較（英文）](docs/WORKFLOW-BENCHMARK.md)

[安全範圍](docs/SAFETY.md) · [Profile 設定](docs/PROFILES.md) · [驗收](docs/VALIDATION.md)

### 快速試用

1. 解開 Windows x64 portable ZIP，保留兩個 EXE 在同一資料夾，執行 `ArchiveIntake-Desktop.exe`。無需管理員權限；未簽署，唔好繞過裝置政策。
2. 按「開啟清單」選 `examples/delivery-profile.json`，日期設 2026-12-31。
3. 加入 `examples/profile-fixtures` 內兩份 ZIP 再預覽。試下只留 north ZIP，工具會指出 south 漏交。兩份都通過先可以確認收件。
4. 揀一個未存在的新資料夾，確認上一級係可信任、其他非可信程式／帳戶不可寫入嘅本機私人資料夾，再收件。CLI v1 新增必須參數 `--trusted-private-parent`，唔係自動驗證資料夾 ACL。用「核對收據」檢查有否遺失或被改動的檔案；「私隱摘要」只顯示統計數字，唔包括路徑、檔名及雜湊。
5. 「新建／編輯清單」可以另存本機 JSON。簡易模式維持舊版功能，只檢查已提供 ZIP，不能發現整份來源漏交。

支援 EN／繁體中文、淺色／深色介面、手動指定來源、檔名日期模板、選填／必須文件、CSV/TSV 欄名和行數，以及可指定日期欄位核對。內容公式提示只係提示，資料不會因此被清理。工具不會開啟輸出文件、上傳資料或修改原件。收件經過暫存、核對，最後用不覆蓋方式交付。如果中斷，`.archive-intake-stage-…` 唔係正式收件。用「中斷收件」唯讀查閱暫存；如目標已存在先核對正式收據，再重新預覽原 ZIP，收件到未存在嘅私人新資料夾。工具不會自動續傳、升格或刪除暫存。

只支援有上限的普通 ZIP32，非通用壓縮工具、防毒軟件、寄件者身份驗證或內容清理工具。完整 CLI 指令及限制見 [英文版](README.md)。


Stable 係指上述有上限、本機交收流程；未簽署，未有一般用戶實際使用試驗，亦唔代表可在不可信共用資料夾安全解壓所有內容。

## 歡迎試用及提供意見

先試內置虛構的交收設定檔。歡迎[提交 GitHub Issue](https://github.com/adrianckc/ArchiveIntake/issues/new)，列出 OS／程式版本、預期及實際結果、收據是否驗證成功；如有幫助，可記錄該次操作時間。只提交合成或已清理的測試資料，切勿提供真實供應商檔案、私人名稱或路徑、憑證或機密收據。目前未完成獨立用戶試用。
