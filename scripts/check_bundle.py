"""Verify candidate ZIP checksums, member manifest, bounded layout/privacy and actual CLI/UI."""
import hashlib,pathlib,subprocess,sys,tempfile,zipfile
root=pathlib.Path(__file__).resolve().parents[1];dist=root/"dist"
for row in (dist/"SHA256SUMS.txt").read_text(encoding="ascii").splitlines():
    claimed,name=row.split("  ");assert pathlib.Path(name).name==name
    f=dist/name;assert hashlib.sha256(f.read_bytes()).hexdigest()==claimed
    with zipfile.ZipFile(f) as z:
        assert z.testzip() is None
        assert len(z.namelist())==len(set(z.namelist()))
        manifest={}
        for line in z.read("MEMBER_MANIFEST.sha256").decode("utf8").splitlines():
            h,n=line.split("  ",1);assert n not in manifest;manifest[n]=h
        assert set(manifest)==set(z.namelist())-{"MEMBER_MANIFEST.sha256"}
        for n in z.namelist():
            p=pathlib.PurePosixPath(n);assert not p.is_absolute() and not any(a in {".git",".local","target","dist",".."} for a in p.parts)
            assert not n.endswith((".pdb",".pyc"));raw=z.read(n)
            if n in manifest:assert hashlib.sha256(raw).hexdigest()==manifest[n]
            b=raw.lower()
            for h in (str(pathlib.Path.home()),pathlib.Path.home().as_posix(),"C:\\Users\\user","C:"+"/Users/"+"user","BeforeSend"+"-v1-candidate","ArchiveIntake"+"-next"):
                for enc in ("utf-8","utf-16-le"):
                    assert h.lower().encode(enc) not in b,"private build path in "+n
        if "windows-x64" in name and sys.platform=="win32":
            with tempfile.TemporaryDirectory() as d:
                x=pathlib.Path(d);z.extractall(x);cli=x/"archive-intake.exe";ui=x/"ArchiveIntake-Desktop.exe"
                for script,exe in (("acceptance.py",cli),("profiles.py",cli),("windows_origin.py",cli),("transactions.py",cli),("ui_smoke.py",ui),("ui_profiles.py",ui)):
                    subprocess.run([sys.executable,str(root/"tests"/script),str(exe)],check=True)
        print("verified",name,len(z.namelist()),"entries",f.stat().st_size,"bytes")

