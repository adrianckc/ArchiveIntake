"""Create allowlisted source and Windows portable bundles in dist/. No git metadata."""
import hashlib,pathlib,zipfile
root=pathlib.Path(__file__).resolve().parents[1];out=root/"dist";out.mkdir(exist_ok=True)
top=["Cargo.toml","Cargo.lock","README.md","README.zh-HK.md","LICENSE-APACHE","LICENSE-MIT","THIRD_PARTY_NOTICES.txt",".gitignore"]
dirs=["src","docs","examples","tests","gui","scripts",".github"]
def files(dirs):
    return [a.relative_to(root).as_posix() for d in dirs for a in sorted((root/d).rglob("*"))
        if a.is_file() and "__pycache__" not in a.parts and a.suffix!=".pyc"]
source=out/"ArchiveIntake-0.1.0-source.zip";win=out/"ArchiveIntake-0.1.0-windows-x64.zip"
def build(name,entries):
    with zipfile.ZipFile(name,"w",compression=zipfile.ZIP_DEFLATED,compresslevel=9) as z:
        for local,archive in sorted(entries):z.write(root/local,archive)
    with zipfile.ZipFile(name) as z: assert z.testzip() is None
build(source,[(n,n) for n in top+files(dirs)])
bin_names=["archive-intake.exe","ArchiveIntake-Desktop.exe"]
build(win,[(n,n) for n in top[2:-1]+files(["docs","examples"])] + [("target/release/"+n,n) for n in bin_names])
checks=[hashlib.sha256(p.read_bytes()).hexdigest()+"  "+p.name for p in (source,win)]
(out/"SHA256SUMS.txt").write_text("\n".join(checks)+"\n",encoding="ascii")
print("\n".join(checks))

