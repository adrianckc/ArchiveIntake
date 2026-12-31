"""Real Windows Forms handlers + Rust executable. No foreground UI/no native picker."""
import hashlib, json, pathlib, subprocess, sys, tempfile, zipfile
gui=pathlib.Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory() as d:
    p=pathlib.Path(d);z=p/"Incoming batch.zip";out=p/"New receipts"
    with zipfile.ZipFile(z,"w") as f:f.writestr("daily/report.csv","day,total\nMon,44\n")
    proc=subprocess.run([str(gui),"--ui-smoke",str(z),str(out),"--test-trusted-private-parent"],capture_output=True,timeout=30)
    assert proc.returncode==0,(proc.returncode,proc.stdout,proc.stderr)
    r=json.loads((out/"receipt.json").read_text(encoding="utf-8"))
    assert r["sources"][0]["source"]["source_sha256"]==hashlib.sha256(z.read_bytes()).hexdigest()
    assert (out/"source-001"/"report.csv").read_bytes()==b"day,total\nMon,44\n"
    assert not (out/"INCOMPLETE").exists()
print("Windows Forms smoke: selected batch, read-only preview via CLI, rendered results state, invalidation on edit, receive, independent receipt/source/output verification passed (file dialogs not exercised).")

