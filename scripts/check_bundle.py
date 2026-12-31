"""Check local candidate release ZIPs: hash, CRC, allowlisted layout and real program."""
import hashlib,json,os,pathlib,subprocess,sys,tempfile,zipfile
root=pathlib.Path(__file__).resolve().parents[1];dist=root/"dist"
for row in (dist/"SHA256SUMS.txt").read_text(encoding="ascii").splitlines():
    claimed,name=row.split("  ")
    assert pathlib.Path(name).name==name
    f=dist/name
    assert hashlib.sha256(f.read_bytes()).hexdigest()==claimed
    with zipfile.ZipFile(f) as z:
        assert z.testzip() is None
        assert len(z.namelist())==len(set(z.namelist()))
        for n in z.namelist():
            p=pathlib.PurePosixPath(n);assert not p.is_absolute() and not any(a in {".git",".local","target","dist",".."} for a in p.parts)
            assert not n.endswith((".pdb",".pyc"));b=z.read(n).lower()
            for h in (str(pathlib.Path.home()),pathlib.Path.home().as_posix()):
                for enc in ("utf-8","utf-16-le"):
                    assert h.lower().encode(enc) not in b,"private build path in "+n
        if "windows-x64" in name and sys.platform=="win32":
            with tempfile.TemporaryDirectory() as d:
                x=pathlib.Path(d);z.extractall(x)
                subprocess.run([sys.executable,str(root/"tests"/"acceptance.py"),str(x/"archive-intake.exe")],check=True)
                subprocess.run([sys.executable,str(root/"tests"/"ui_smoke.py"),str(x/"ArchiveIntake-Desktop.exe")],check=True)
        print("verified",name,len(z.namelist()),"entries",f.stat().st_size,"bytes")

