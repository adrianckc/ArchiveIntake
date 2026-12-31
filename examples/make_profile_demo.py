"""Fictional daily report fixture; uses no existing files."""
from pathlib import Path
import sys,zipfile
root=Path(sys.argv[1]);root.mkdir(parents=True,exist_ok=True)
for n,v in (("north",12),("south",14)):
 with zipfile.ZipFile(root/f"{n}-2026-12-31.zip","x",compression=zipfile.ZIP_DEFLATED) as z:
  i=zipfile.ZipInfo("reports/report-2026-12-31.csv",(2026,12,31,0,0,0));z.writestr(i,f"day,total\n2026-12-31,{v}\n")
