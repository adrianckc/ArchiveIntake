"""Create allowlisted source and Windows portable bundles in dist/. No private data."""
import hashlib,pathlib,subprocess,tomllib,zipfile,sys
root=pathlib.Path(__file__).resolve().parents[1];out=root/"dist";out.mkdir(exist_ok=True)
version=tomllib.loads((root/"Cargo.toml").read_text(encoding="utf8"))["package"]["version"]
top=["Cargo.toml","Cargo.lock","README.md","README.zh-HK.md","LICENSE-APACHE","LICENSE-MIT","THIRD_PARTY_NOTICES.txt","CHANGELOG.md",".gitignore",".gitattributes"]
dirs=["src","docs","examples","tests","gui","scripts",".github"]
def files(dirs):
    return [a.relative_to(root).as_posix() for d in dirs for a in sorted((root/d).rglob("*"))
        if a.is_file() and "__pycache__" not in a.parts and a.suffix!=".pyc"]
source=out/f"ArchiveIntake-{version}-source.zip";win=out/f"ArchiveIntake-{version}-windows-x64.zip"
def build(name,entries):
    manifest=[]
    with zipfile.ZipFile(name,"w",compression=zipfile.ZIP_DEFLATED,compresslevel=9) as z:
        for local,archive in sorted(entries):
            b=(root/local).read_bytes();z.writestr(archive,b);manifest.append(hashlib.sha256(b).hexdigest()+"  "+archive)
        z.writestr("MEMBER_MANIFEST.sha256","\n".join(manifest)+"\n")
    with zipfile.ZipFile(name) as z: assert z.testzip() is None
entries=[(n,n) for n in top+files(dirs)]
if "--assert-git-head" in sys.argv:
    tracked={x.decode("utf8") for x in subprocess.check_output(["git","ls-tree","-r","--name-only","-z","HEAD"],cwd=root).split(b"\0") if x}
    assert tracked=={n for _,n in entries},"source package allowlist differs from tracked HEAD"
    for local,n in entries:
        assert (root/local).read_bytes()==subprocess.check_output(["git","show","HEAD:"+n],cwd=root),f"source file differs from HEAD: {n}"
build(source,entries)
bin_names=["archive-intake.exe","ArchiveIntake-Desktop.exe"]
build(win,[(n,n) for n in top[2:-2]+[f for f in files(["docs","examples"]) if not f.endswith(".mp4")]] + [("target/release/"+n,n) for n in bin_names])
checks=[hashlib.sha256(p.read_bytes()).hexdigest()+"  "+p.name for p in (source,win)]
(out/"SHA256SUMS.txt").write_text("\n".join(checks)+"\n",encoding="ascii")
print("\n".join(checks))

