"""Build distributable notices from cargo metadata without publishing private paths."""
import json,pathlib,sys
metadata=json.loads(pathlib.Path(sys.argv[1]).read_text(encoding="utf-8-sig"))
lines=["ArchiveIntake — Third-party notices","Windows x64 Cargo dependency resolution (including build-time dependencies).","Project code is MIT OR Apache-2.0; dependencies retain their respective licenses.",""]
for p in sorted(metadata["packages"],key=lambda d:d["name"]):
    if not p.get("source"):continue
    d=pathlib.Path(p["manifest_path"]).parent
    notices=sorted(n for n in d.iterdir() if n.is_file() and n.name.lower().startswith(("license","copying","notice","copyright")))
    if not notices:raise SystemExit("Missing notices: "+p["name"])
    lines += ["="*72,p["name"]+" "+p["version"]+" | "+str(p["license"]), "https://crates.io/crates/"+p["name"]+"/"+p["version"]]
    for n in notices:lines+=["",n.name,n.read_text(encoding="utf-8",errors="strict")]
pathlib.Path(sys.argv[2]).write_text("\n".join(lines),encoding="utf-8",newline="\n")

