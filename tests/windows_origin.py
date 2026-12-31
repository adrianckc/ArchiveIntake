"""Independent NTFS Mark-of-the-Web tests; no system policy or existing source changes."""
from pathlib import Path
import json, subprocess, sys, tempfile, zipfile, unittest
EXE=Path(sys.argv.pop(1)).resolve()
class Origin(unittest.TestCase):
 def setUp(self):
  t=tempfile.TemporaryDirectory(); self.addCleanup(t.cleanup);self.d=Path(t.name);self.z=self.d/"marked.zip";self.o=self.d/"new"
  with zipfile.ZipFile(self.z,"w") as f:f.writestr("report.csv","day,total\nMon,5\n")
  self.ads=Path(str(self.z)+":Zone.Identifier")
 def call(self,cmd,*args):
  return subprocess.run([str(EXE),cmd,"--require","report.csv","--json",*map(str,args),"--",str(self.z)],capture_output=True,timeout=30)
 def preview(self):
  p=self.call("preview");return p,json.loads(p.stdout)
 def test_marks(self):
  for zone in (0,1,2,3,4):
   with self.subTest(zone=zone):
    orig=f"[ZoneTransfer]\r\nZoneId={zone}\r\nHostUrl=https://example.invalid/private\r\n".encode()
    self.ads.write_bytes(orig)
    p,r=self.preview();self.assertEqual(p.returncode,0,p.stderr);self.assertEqual(r["sources"][0]["windows_zone_id"],zone)
    out=self.d/f"out-{zone}";p=self.call("receive","--trusted-private-parent","--out",out,"--confirm",r["preview_token"])
    self.assertEqual(p.returncode,0,(p.stdout,p.stderr));output=out/"source-001"/"report.csv"
    self.assertEqual(Path(str(output)+":Zone.Identifier").read_bytes(),f"[ZoneTransfer]\r\nZoneId={zone}\r\n".encode())
    self.assertEqual(self.ads.read_bytes(),orig);self.assertEqual(output.read_bytes(),b"day,total\nMon,5\n")
 def test_stripped_output_mark_detected(self):
  self.ads.write_bytes(b"[ZoneTransfer]\nZoneId=3")
  p,r=self.preview();self.assertEqual(p.returncode,0,p.stderr);p=self.call("receive","--trusted-private-parent","--out",self.o,"--confirm",r["preview_token"])
  self.assertEqual(p.returncode,0,p.stderr);output=self.o/"source-001"/"report.csv";mark=Path(str(output)+":Zone.Identifier")
  mark.unlink() # Synthetic test only. The production tool never removes a mark.
  p=subprocess.run([str(EXE),"verify","--receipt",str(self.o/"receipt.json")],capture_output=True)
  self.assertEqual(p.returncode,2,p.stderr);self.assertIn(b"origin mark mismatch",p.stderr)
 def test_invalid_marker(self):
  for s in [b"Not a mark",b"[ZoneTransfer]\nZoneId=3\nZoneId=1",b"[ZoneTransfer]\nZoneId=5"]:
   self.ads.write_bytes(s);p,r=self.preview();self.assertEqual(p.returncode,3,(p.stdout,p.stderr));self.assertFalse(r["ready"])
 def test_mark_change_stales_token(self):
  self.ads.write_bytes(b"[ZoneTransfer]\nZoneId=3");p,r=self.preview();self.assertEqual(p.returncode,0,p.stderr)
  self.ads.write_bytes(b"[ZoneTransfer]\nZoneId=4")
  self.assertEqual(self.call("receive","--trusted-private-parent","--out",self.o,"--confirm",r["preview_token"]).returncode,2);self.assertFalse(self.o.exists())
if __name__=="__main__":
 if sys.platform!="win32":raise SystemExit("NTFS Windows required")
 unittest.main(verbosity=2)
