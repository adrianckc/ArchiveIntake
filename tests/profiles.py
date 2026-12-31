"""Independent supplier roster, date, CSV/TSV and receipt workflows."""
import copy, hashlib, json, pathlib, subprocess, sys, tempfile, unittest, zipfile
EXE=pathlib.Path(sys.argv.pop(1)).resolve()
DAY="2026-12-31"
class Workflow(unittest.TestCase):
 def setUp(self):
  t=tempfile.TemporaryDirectory();self.addCleanup(t.cleanup);self.p=pathlib.Path(t.name)
  self.cfg=self.p/"profile.json";self.out=self.p/"received";self.a=self.p/f"north-{DAY}.zip"; self.b=self.p/f"south-{DAY}.zip"
  self.doc={"schema":1,"name":"Daily stores","roles":[{"id":"north","archive":"north-{date}.zip","files":[{"name":"report-{date}.csv","header":["date","total"],"min_rows":1,"max_rows":2},{"name":"optional.txt","required":False}]},{"id":"south","archive":"south-{date}.zip","files":[{"name":"report-{date}.csv","header":["date","total"],"min_rows":1,"max_rows":2}]}]}
  self.save();self.zip(self.a,[("in/report-"+DAY+".csv","date,total\n2026-12-31,10\n")]);self.zip(self.b,[("report-"+DAY+".csv","date,total\n2026-12-31,20\n")])
 def save(self):self.cfg.write_text(json.dumps(self.doc,ensure_ascii=False),encoding="utf8")
 def zip(self,p,entries):
  with zipfile.ZipFile(p,"w") as z:
   for name,value in entries:z.writestr(name,value)
  return p
 def call(self,*args):
  return subprocess.run([str(EXE),*map(str,args)],timeout=30,capture_output=True)
 def profile(self,cmd,*paths,date=DAY,extra=()):
  return self.call(cmd,"--profile",self.cfg,"--date",date,"--json",*extra,"--",*paths)
 def preview(self,*paths,code=0,date=DAY,extra=()):
  p=self.profile("preview",*paths,date=date,extra=extra);self.assertEqual(p.returncode,code,(p.stdout,p.stderr))
  return json.loads(p.stdout)
 def receive(self,r,*paths,extra=(),out=None):
  return self.profile("receive",*paths,extra=("--trusted-private-parent","--out",out or self.out,"--confirm",r["preview_token"],*extra))
 def verify(self,receipt=None,code=0):
  p=self.call("verify","--receipt",receipt or self.out/"receipt.json");self.assertEqual(p.returncode,code,(p.stdout,p.stderr));return json.loads(p.stdout) if code==0 else None
 def blocked(self,*paths,**kw):
  r=self.preview(*paths,code=3,**kw);self.assertFalse(r["ready"]);self.assertIsNone(r["preview_token"]);self.assertFalse(self.out.exists());return r
 def test_ready_optional_and_identity(self):
  r=self.preview(self.a,self.b);self.assertEqual([s["role"] for s in r["sources"]],["north","south"])
  self.assertEqual(r["sources"][0]["checklist"]["optional_absent"],["optional.txt"])
  self.assertEqual(r["profile"]["date"],DAY)
  self.assertEqual(self.receive(r,self.a,self.b).returncode,0)
  self.assertEqual(self.verify()["output_count"],2)
 def test_missing_entire_role(self):
  r=self.blocked(self.a);self.assertEqual(r["roster_issues"],[{"code":"missing_role","expected_archive":self.b.name,"role":"south"}])
 def test_missing_every_role(self):
  r=self.blocked();self.assertEqual({i["role"] for i in r["roster_issues"]},{"north","south"})
 def test_duplicate_role(self):
  self.blocked(self.a,self.a,self.b)
 def test_wrong_date(self):
  r=self.blocked(self.a,self.b,date="2026-12-30"); self.assertEqual(sum(i["code"]=="unexpected_source" for i in r["roster_issues"]),2)
 def test_mappings_name_mismatch(self):
  r=self.blocked(extra=("--map","north",self.b,"--map","south",self.a));self.assertEqual(sum(i["code"]=="archive_name_date_mismatch" for i in r["roster_issues"]),2)
 def test_explicit_manual_roles_no_archive_name(self):
  del self.doc["roles"][0]["archive"];del self.doc["roles"][1]["archive"];self.save()
  extra=("--map","north",self.a,"--map","south",self.b);r=self.preview(extra=extra)
  self.assertEqual(self.receive(r,extra=extra).returncode,0)
 def test_unknown_role(self):
  r=self.blocked(extra=("--map","unknown",self.a,"--map","south",self.b));self.assertIn("unknown_role",[q["code"] for q in r["roster_issues"]])
 def test_auto_ambiguous_role(self):
  self.doc["roles"][1]["archive"]=self.doc["roles"][0]["archive"];self.save()
  self.assertIn("ambiguous_role",[i["code"] for i in self.blocked(self.a)["roster_issues"]])
 def test_unexpected_extra(self):
  extra=self.zip(self.p/"extra.zip",[("report.csv","data")]);self.assertIn("unexpected_source",[i["code"] for i in self.blocked(self.a,self.b,extra)["roster_issues"]])
 def test_missing_member(self):
  self.zip(self.a,[("other.csv","a,b")]);r=self.blocked(self.a,self.b)
  self.assertEqual(r["sources"][0]["checklist"]["missing"],["report-"+DAY+".csv"])
 def test_duplicate_required_member(self):
  self.zip(self.a,[("a/report-"+DAY+".csv","date,total\nA,1\n"),("b/report-"+DAY+".csv","date,total\nB,2\n")]);r=self.blocked(self.a,self.b)
  self.assertEqual(r["sources"][0]["checklist"]["ambiguous"],["report-"+DAY+".csv"])
 def test_optional_member_duplicate_blocks(self):
  self.zip(self.a,[("report-"+DAY+".csv","date,total\nA,1\n"),("a/optional.txt","v"),("b/optional.txt","v")]);r=self.blocked(self.a,self.b)
  self.assertEqual(r["sources"][0]["checklist"]["ambiguous"],["optional.txt"])
 def test_csv_quoted_fields_bom_and_formula_hint(self):
  self.zip(self.a,[("report-"+DAY+".csv",'\ufeff"date","total"\r\n"2026,\n12-31","=1+1"\r\n')])
  r=self.preview(self.a,self.b);v=r["sources"][0]["checklist"]["members"][0]["validation"];self.assertEqual(v,{"header_match":True,"date_checked":False,"rows":1,"formula_like_cells":1,"formula_hint_not_sanitised":True})
  self.assertEqual(self.receive(r,self.a,self.b).returncode,0);self.assertEqual((self.out/"source-001"/f"report-{DAY}.csv").read_bytes(),'\ufeff"date","total"\r\n"2026,\n12-31","=1+1"\r\n'.encode())
 def test_csv_invalid_structures(self):
  for value in ["", "wrong,total\nx,y\n","date,total\n","date,total\nx,y\nx,y\nx,y\n","date,total\nx\n","date,total\nx,y,z","date,total\nx,\"y","date,total\nx,\"y\"bad","date,total\nx,y\"z","date,total\nx,\0"]:
   with self.subTest(value=value):
    self.zip(self.a,[("report-"+DAY+".csv",value)]);self.blocked(self.a,self.b)
 def test_utf8_stream_boundary(self):
  for role,p in zip(self.doc["roles"],[self.a,self.b]):
   role["files"]=[{"name":"long.txt"}];self.zip(p,[("long.txt",("a"*65535+"漢字"+role["id"]).encode())])
  self.save();r=self.preview(self.a,self.b);self.assertEqual(self.receive(r,self.a,self.b).returncode,0);self.verify()
 def test_explicit_date_column(self):
  self.doc["roles"][0]["files"][0]["date_column"]="date";self.save()
  r=self.preview(self.a,self.b);self.assertTrue(r["sources"][0]["checklist"]["members"][0]["validation"]["date_checked"])
  self.zip(self.a,[("report-"+DAY+".csv","date,total\n2026-12-30,10\n")]);r=self.blocked(self.a,self.b);self.assertIn("date mismatch",r["sources"][0]["error"])
 def test_duplicate_profile_json_keys(self):
  self.cfg.write_text('{"schema":1,"schema":2,"name":"ambiguous","roles":[]}',encoding="utf8")
  self.assertEqual(self.profile("preview",self.a,self.b).returncode,2)
 def test_tsv_with_quotes(self):
  self.doc["roles"][0]["files"][0]["name"]="report.tsv";self.save();self.zip(self.a,[("report.tsv",'date\ttotal\nA\t"hello\there"')]);r=self.preview(self.a,self.b)
  self.assertEqual(r["sources"][0]["checklist"]["members"][0]["validation"]["rows"],1)
 def test_profile_typo_and_invalid_parameters(self):
  original=copy.deepcopy(self.doc)
  mutations=[("schema",2),("extra",True),("roles",[])]
  for k,v in mutations:
   self.doc=copy.deepcopy(original);self.doc[k]=v;self.save();self.assertEqual(self.profile("preview",self.a,self.b).returncode,2)
  self.doc=original;self.save()
  for date in ["2026-02-29","2026-00-01","2026-13-01","2026-11-31","2026-1-01", "2026-12-31T00:00"]:
   self.assertEqual(self.profile("preview",self.a,self.b,date=date).returncode,2)
 def test_token_profile_mutation(self):
  r=self.preview(self.a,self.b);self.doc["name"]="Different approved checklist";self.save()
  self.assertEqual(self.receive(r,self.a,self.b).returncode,2);self.assertFalse(self.out.exists())
 def test_token_role_order_and_selection_mutation(self):
  r=self.preview(self.a,self.b);self.assertEqual(self.receive(r,self.b,self.a).returncode,2)
  self.doc["roles"][0]["files"][1]["required"]=True;self.save();self.assertEqual(self.receive(r,self.a,self.b).returncode,3);self.assertFalse(self.out.exists())
 def test_compare_dated_prior_receipt(self):
  r=self.preview(self.a,self.b);self.assertEqual(self.receive(r,self.a,self.b).returncode,0)
  prior=self.out/"receipt.json";new_date="2027-01-01";a=self.p/f"north-{new_date}.zip";b=self.p/f"south-{new_date}.zip"
  self.zip(a,[(f"report-{new_date}.csv","date,total\n2026-12-31,10\n")]);self.zip(b,[(f"report-{new_date}.csv","date,total\n2027-01-01,22\n")])
  x=self.preview(a,b,date=new_date,extra=("--previous",prior))
  self.assertEqual({row["role_or_source_name"]:row["state"] for row in x["comparison"]["rows"]},{"north":"same_bytes","south":"changed_bytes"})
  self.assertEqual(x["previous_receipt_sha256"],hashlib.sha256(prior.read_bytes()).hexdigest())
 def test_verify_detects_tampering(self):
  r=self.preview(self.a,self.b);self.assertEqual(self.receive(r,self.a,self.b).returncode,0)
  self.verify();p=self.out/"source-001"/f"report-{DAY}.csv";p.write_bytes(b"altered")
  self.verify(code=2)
 def test_verify_extra_missing_and_incomplete(self):
  r=self.preview(self.a,self.b);self.assertEqual(self.receive(r,self.a,self.b).returncode,0);self.verify()
  p=self.out/"source-001"/"extra.txt";p.write_bytes(b"extra");self.verify(code=2);p.unlink()
  marker=self.out/"INCOMPLETE";marker.write_text("interrupted");self.verify(code=2);marker.unlink()
  (self.out/"source-001"/f"report-{DAY}.csv").unlink();self.verify(code=2)
 def test_summary_only_fixed_numeric_keys(self):
  r=self.preview(self.a,self.b);self.assertEqual(self.receive(r,self.a,self.b).returncode,0)
  p=self.call("summary","--receipt",self.out/"receipt.json")
  self.assertEqual(p.returncode,0,p.stderr);v=json.loads(p.stdout);self.assertEqual(set(v),{"schema","kind","source_count","received_file_count","total_bytes"});self.assertNotIn("north",p.stdout.decode());self.assertNotIn(DAY,p.stdout.decode())
 def test_forged_receipt_path_refused(self):
  r=self.preview(self.a,self.b);self.assertEqual(self.receive(r,self.a,self.b).returncode,0)
  p=self.out/"receipt.json";doc=json.loads(p.read_text(encoding="utf8"));doc["sources"][0]["outputs"][0]["output"]="source-001/../../profile.json";p.write_text(json.dumps(doc))
  q=self.out/"source-001"/"_archive-intake-receipt.json";q.write_text(json.dumps(doc["sources"][0]))
  self.verify(code=2)
 def test_existing_destination_preserved(self):
  r=self.preview(self.a,self.b);self.out.mkdir();sentinel=self.out/"sentinel";sentinel.write_text("unchanged")
  self.assertEqual(self.receive(r,self.a,self.b).returncode,2);self.assertEqual(sentinel.read_text(),"unchanged");self.assertEqual(list(self.out.iterdir()),[sentinel])
if __name__=="__main__":unittest.main(verbosity=2)
