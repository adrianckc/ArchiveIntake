"""Generate fictional, deterministic delivery ZIPs in a NEW or empty folder."""
import pathlib, sys, zipfile
def generate(directory):
    p=pathlib.Path(directory);p.mkdir(parents=True,exist_ok=True)
    for file, rows in {
        "north.zip":[("export/report.csv","day,total\nMon,12\n"),("notes.txt","Synthetic north delivery\n")],
        "south.zip":[("report.csv","day,total\nMon,14\n"),("readme.txt","Synthetic south delivery\n")],
        "missing.zip":[("export/notes.txt","No report in this delivery\n")],
        "duplicate.zip":[("old/report.csv","day,total\nMon,4\n"),("new/report.csv","day,total\nMon,7\n")],
    }.items():
        with zipfile.ZipFile(p/file,"x") as z:
            for name,txt in rows:
                i=zipfile.ZipInfo(name,(2026,1,1,0,0,0));i.create_system=3;i.external_attr=0o100644<<16;i.compress_type=zipfile.ZIP_DEFLATED
                z.writestr(i,txt.encode("utf-8"))
if __name__=="__main__":
    if len(sys.argv)!=2:raise SystemExit("usage: python make_demo.py NEW_FOLDER")
    generate(sys.argv[1])

