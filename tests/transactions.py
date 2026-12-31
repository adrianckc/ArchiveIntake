"""Release CLI path/transaction tests using ONLY newly owned temporary directories."""
import json,os,pathlib,subprocess,sys,tempfile,time,unittest,zipfile
EXE=pathlib.Path(sys.argv.pop(1)).resolve()
class Transactions(unittest.TestCase):
 def setUp(self):
  tmp=tempfile.TemporaryDirectory();self.addCleanup(tmp.cleanup);self.p=pathlib.Path(tmp.name)
  self.z=self.p/"one.zip";self.out=self.p/"target";self.profile=self.p/"profile.json"
  self.profile.write_text(json.dumps({"schema":1,"name":"Transaction fixture","roles":[{"id":"one","archive":"one.zip","files":[{"name":"report.txt"}]}]}))
  # Moderate local payload sufficient to observe phase transition; never actual data.
  with zipfile.ZipFile(self.z,"w",compression=zipfile.ZIP_STORED) as z:
   with z.open("report.txt","w") as f:
    for i in range(16):f.write((str(i%10).encode())*1048576)
  p=self.call("preview");self.assertEqual(p.returncode,0,p.stderr);self.token=json.loads(p.stdout)["preview_token"]
 def args(self,cmd,*extra):return [str(EXE),cmd,"--profile",str(self.profile),"--date","2026-12-31","--json",*map(str,extra),"--",str(self.z)]
 def call(self,cmd,*extra):return subprocess.run(self.args(cmd,*extra),capture_output=True,timeout=30)
 def start(self):return subprocess.Popen(self.args("receive","--trusted-private-parent","--confirm",self.token,"--out",self.out),stdout=subprocess.PIPE,stderr=subprocess.PIPE)
 def wait_stage(self,p):
  deadline=time.monotonic()+10
  while time.monotonic()<deadline:
   rows=list(self.p.glob(".archive-intake-stage-*"))
   if rows:return rows[0]
   if p.poll() is not None:break
   time.sleep(.001)
  raise AssertionError("could not observe staging before child completed")
 def finish(self,p):
  try:p.communicate(timeout=20)
  finally:
   if p.poll() is None:p.kill();p.wait()
 def test_target_created_during_receipt(self):
  p=self.start()
  try:
   stage=self.wait_stage(p);self.out.mkdir();sentinel=self.out/"foreign.txt";sentinel.write_bytes(b"foreign contents")
   p.communicate(timeout=20);self.assertEqual(p.returncode,2)
   self.assertEqual(sentinel.read_bytes(),b"foreign contents");self.assertEqual(list(self.out.iterdir()),[sentinel]);self.assertTrue(stage.exists())
   q=subprocess.run([str(EXE),"verify","--receipt",str(stage/"receipt.json")],capture_output=True);self.assertNotEqual(q.returncode,0)
  finally:self.finish(p)
 def test_kill_leaves_no_final_success(self):
  p=self.start()
  try:
   stage=self.wait_stage(p)
   p.kill(); self.finish(p);self.assertFalse(self.out.exists());self.assertTrue(stage.exists());self.assertNotEqual(p.returncode,0)
   q=subprocess.run([str(EXE),"verify","--receipt",str(stage/"receipt.json")],capture_output=True);self.assertNotEqual(q.returncode,0)
   v=self.inspect_stages();self.assertEqual(v["stages"][0]["stage_name"],stage.name)
   # Retry re-previews exact original ZIP and publishes a new complete batch,
   # never promotes or deletes the interrupted stage.
   report=self.call("preview");self.assertEqual(report.returncode,0)
   fresh=json.loads(report.stdout)["preview_token"]
   r=self.call("receive","--trusted-private-parent","--confirm",fresh,"--out",self.out)
   self.assertEqual(r.returncode,0,r.stderr);self.assertTrue(stage.exists())
   q=subprocess.run([str(EXE),"verify","--receipt",str(self.out/"receipt.json")],capture_output=True);self.assertEqual(q.returncode,0,q.stderr)
  finally:self.finish(p)
 def inspect_stages(self):
  q=subprocess.run([str(EXE),"stages","--parent",str(self.p)],capture_output=True,timeout=10);self.assertEqual(q.returncode,0,q.stderr);return json.loads(q.stdout)
 def test_explicit_private_parent_acknowledgment(self):
  before=set(self.p.iterdir());q=self.call("receive","--confirm",self.token,"--out",self.out)
  self.assertEqual(q.returncode,2);self.assertIn(b"trusted-private-parent",q.stderr);self.assertEqual(set(self.p.iterdir()),before)
 def test_case_insensitive_reserved_stage_destination(self):
  q=self.call("receive","--trusted-private-parent","--confirm",self.token,"--out",self.p/".ARCHIVE-INTAKE-STAGE-FAKE")
  self.assertEqual(q.returncode,2)
 def test_readonly_stage_lookup(self):
  fake=self.p/".archive-intake-stage-123-456";fake.mkdir();(fake/"unrelated").write_bytes(b"don't read me")
  look=self.p/".ARCHIVE-INTAKE-STAGE-LOOKALIKE";look.mkdir()
  before={x.name for x in self.p.iterdir()};v=self.inspect_stages()
  self.assertTrue(v["read_only"]);self.assertFalse(v["finalized"]);self.assertEqual({r["state"] for r in v["stages"]},{"unconfirmed_stage","reserved_lookalike_not_inspected"})
  self.assertEqual({x.name for x in self.p.iterdir()},before);self.assertEqual((fake/"unrelated").read_bytes(),b"don't read me")
 def test_verified_transaction_and_metadata_mismatch(self):
  r=self.call("receive","--trusted-private-parent","--confirm",self.token,"--out",self.out);self.assertEqual(r.returncode,0,r.stderr)
  rec=json.loads((self.out/"receipt.json").read_text());meta=self.out/"transaction.json";t=json.loads(meta.read_text())
  self.assertEqual(rec["schema"],3);self.assertEqual(rec["transaction"],t);self.assertEqual(t["destination_basename"],self.out.name)
  q=subprocess.run([str(EXE),"verify","--receipt",str(self.out/"receipt.json")],capture_output=True);self.assertEqual(q.returncode,0,q.stderr)
  t["destination_basename"]="changed";meta.write_text(json.dumps(t))
  q=subprocess.run([str(EXE),"verify","--receipt",str(self.out/"receipt.json")],capture_output=True);self.assertEqual(q.returncode,2)
 @unittest.skipUnless(sys.platform.startswith("linux"),"Linux owner/mode gate")
 def test_linux_group_writable_parent_refused(self):
  parent=self.p/"group-writable";parent.mkdir();parent.chmod(0o770)
  try:
   q=self.call("receive","--trusted-private-parent","--confirm",self.token,"--out",parent/"target");self.assertEqual(q.returncode,2);self.assertEqual(list(parent.iterdir()),[])
  finally:parent.chmod(0o700)
 def test_link_destination_refused(self):
  real=self.p/"other";real.mkdir();sentinel=real/"unrelated";sentinel.write_bytes(b"keep")
  link=self.p/"link"
  if sys.platform=="win32":
   result=subprocess.run(["cmd.exe","/d","/c","mklink","/J",str(link),str(real)],capture_output=True)
   if result.returncode != 0:self.skipTest("Windows runner cannot create synthetic junction (permission restriction)")
  else:link.symlink_to(real,target_is_directory=True)
  try:
   q=self.call("receive","--trusted-private-parent","--confirm",self.token,"--out",link/"target");self.assertEqual(q.returncode,2,(q.stdout,q.stderr));self.assertEqual(list(real.iterdir()),[sentinel]);self.assertEqual(sentinel.read_bytes(),b"keep")
  finally:link.rmdir() if sys.platform=="win32" else link.unlink()
if __name__=="__main__": unittest.main(verbosity=2)
