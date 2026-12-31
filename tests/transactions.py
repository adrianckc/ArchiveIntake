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
 def start(self):return subprocess.Popen(self.args("receive","--confirm",self.token,"--out",self.out),stdout=subprocess.PIPE,stderr=subprocess.PIPE)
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
  finally:self.finish(p)
 def test_link_destination_refused(self):
  real=self.p/"other";real.mkdir();sentinel=real/"unrelated";sentinel.write_bytes(b"keep")
  link=self.p/"link"
  if sys.platform=="win32":
   result=subprocess.run(["cmd.exe","/d","/c","mklink","/J",str(link),str(real)],capture_output=True)
   if result.returncode != 0:self.skipTest("Windows runner cannot create synthetic junction (permission restriction)")
  else:link.symlink_to(real,target_is_directory=True)
  try:
   q=self.call("receive","--confirm",self.token,"--out",link/"target");self.assertEqual(q.returncode,2,(q.stdout,q.stderr));self.assertEqual(list(real.iterdir()),[sentinel]);self.assertEqual(sentinel.read_bytes(),b"keep")
  finally:link.rmdir() if sys.platform=="win32" else link.unlink()
if __name__=="__main__": unittest.main(verbosity=2)
