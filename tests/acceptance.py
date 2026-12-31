"""End-to-end acceptance. Independent fixtures from Python stdlib; no user data."""
import hashlib, io, json, os, pathlib, struct, subprocess, sys, tempfile, unittest, warnings, zipfile

EXE = pathlib.Path(sys.argv.pop(1)).resolve()
def fingerprint(path): return hashlib.sha256(path.read_bytes()).hexdigest()
def archive(path, entries, compression=zipfile.ZIP_DEFLATED):
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", UserWarning)
        with zipfile.ZipFile(path, "w", compression=compression) as z:
            for name, data in entries: z.writestr(name,data)
    return path

class Workflow(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory(); self.addCleanup(self.tmp.cleanup)
        self.p=pathlib.Path(self.tmp.name); self.a=self.p/"a.zip"; self.b=self.p/"b.zip"
        self.out=self.p/"new folder"; self.need=["--require","report.csv"]
    def cmd(self,*args):
        p=subprocess.run([str(EXE),*map(str,args)],capture_output=True,timeout=15)
        return p.returncode,p.stdout.decode("utf-8"),p.stderr.decode("utf-8")
    def inspect(self,*src,need=None,expected=0):
        c,o,e=self.cmd("preview",*(need if need is not None else self.need),"--json","--",*src)
        self.assertEqual(c,expected,(o,e))
        return json.loads(o)
    def get(self,t,*src,need=None):
        return self.cmd("receive","--trusted-private-parent",*(need if need is not None else self.need),"--out",self.out,"--confirm",t,"--",*src)
    def refuse(self,entries,reason=None,compression=zipfile.ZIP_STORED):
        archive(self.a,entries,compression)
        report=self.inspect(self.a,expected=3)
        self.assertFalse(report["ready"]);self.assertIsNone(report["preview_token"])
        if reason: self.assertIn(reason,report["sources"][0]["error"])
        self.assertFalse(self.out.exists())
    def test_receive_batch_and_verify_provenance(self):
        archive(self.a,[("nested/report.csv",b"v\n3\n"),("unused.txt",b"leave")])
        archive(self.b,[("report.csv",b"v\n7\n")],zipfile.ZIP_STORED)
        original=[fingerprint(p) for p in (self.a,self.b)]
        before=set(self.p.iterdir())
        r=self.inspect(self.a,self.b)
        self.assertEqual(before,set(self.p.iterdir()))
        self.assertEqual(self.get(r["preview_token"],self.a,self.b)[0],0)
        receipt=json.loads((self.out/"receipt.json").read_text(encoding="utf-8"))
        self.assertEqual([fingerprint(p) for p in (self.a,self.b)],original)
        self.assertEqual(receipt["preview"],r)
        for i,value in enumerate([b"v\n3\n",b"v\n7\n"]):
            dirname=f"source-{i+1:03}"; output=self.out/dirname/"report.csv"
            self.assertEqual(output.read_bytes(),value)
            record=receipt["sources"][i]
            self.assertEqual(record,json.loads((self.out/dirname/"_archive-intake-receipt.json").read_text(encoding="utf-8")))
            self.assertEqual(record["source"]["source_sha256"],original[i])
            self.assertEqual(record["outputs"],[{"output":dirname+"/report.csv","sha256":hashlib.sha256(value).hexdigest(),"bytes":len(value)}])
        self.assertFalse((self.out/"INCOMPLETE").exists()); self.assertFalse(list(self.out.rglob("unused.txt")))
    def test_missing(self):
        archive(self.a,[("ordinary.txt",b"ok")])
        c=self.inspect(self.a,expected=3)["sources"][0]["checklist"]
        self.assertEqual(c["missing"],["report.csv"]); self.assertEqual(c["ambiguous"],[])
    def test_ambiguous_basename_in_distinct_dirs(self):
        archive(self.a,[("one/report.csv",b"1"),("two/REPORT.CSV",b"2")])
        c=self.inspect(self.a,expected=3)["sources"][0]["checklist"];self.assertEqual(c["ambiguous"],["report.csv"])
    def test_duplicate_central_name(self): self.refuse([("report.csv",b"1"),("report.csv",b"2")],"duplicate")
    def test_duplicate_sources(self):
        archive(self.a,[("report.csv",b"a")]);self.b.write_bytes(self.a.read_bytes())
        self.assertIn("same source",self.inspect(self.a,self.b,expected=3)["sources"][1]["error"])
    def test_changed_source_invalidates_preview(self):
        archive(self.a,[("report.csv",b"A")]);t=self.inspect(self.a)["preview_token"]
        archive(self.a,[("report.csv",b"B")]);self.assertEqual(self.get(t,self.a)[0],2);self.assertFalse(self.out.exists())
    def test_changed_selection_invalidates_preview(self):
        archive(self.a,[("report.csv",b"A"),("note.txt",b"B")]);t=self.inspect(self.a)["preview_token"]
        self.assertEqual(self.get(t,self.a,need=["--require","note.txt"])[0],2);self.assertFalse(self.out.exists())
    def test_never_overwrite_or_merge(self):
        archive(self.a,[("report.csv",b"A")]);t=self.inspect(self.a)["preview_token"]
        self.out.mkdir();p=self.out/"keep";p.write_bytes(b"original")
        self.assertEqual(self.get(t,self.a)[0],2);self.assertEqual(set(self.out.iterdir()),{p});self.assertEqual(p.read_bytes(),b"original")
    def test_refusal_blocks_whole_batch(self):
        archive(self.a,[("report.csv",b"1")]);archive(self.b,[("other.txt",b"2")])
        self.assertEqual(self.get("fake",self.a,self.b)[0],3);self.assertFalse(self.out.exists())
    def test_safe_path_policy(self):
        for name in ("../x.txt","/abs.txt","xx:alias.txt","CON.txt","a./report.csv","folder//x.txt"):
            with self.subTest(name=name):self.refuse([("report.csv",b"ok"),(name,b"unused")])
    def test_nonportable_separator_on_disk(self):
        archive(self.a,[("report.csv",b"A"),("sub/x.txt",b"X")])
        # zipfile normalises backslashes on Windows; verify actual fixture bytes.
        b=self.a.read_bytes().replace(b"sub/x.txt",b"sub\\x.txt")
        self.assertEqual(b.count(b"sub\\x.txt"),2);self.a.write_bytes(b)
        self.assertIn("unsafe",self.inspect(self.a,expected=3)["sources"][0]["error"])
    def test_symlink_entry(self):
        special=zipfile.ZipInfo("link.txt");special.create_system=3;special.external_attr=0o120777<<16
        self.refuse([("report.csv",b"A"),(special,b"target")],"link")
    def test_dos_reparse_entry(self):
        special=zipfile.ZipInfo("link.txt");special.create_system=0;special.external_attr=0x400
        self.refuse([("report.csv",b"A"),(special,b"target")],"link")
    def test_archive_inside_or_disguised(self):
        self.refuse([("report.csv",b"A"),("docs.xlsx",b"data")],"nested")
        self.refuse([("report.csv",b"A"),("nested.txt",b"PK\x03\x04sample")],"nested")
    def test_caps(self):
        self.refuse([("report.csv",b"0"*65536)],"quota",zipfile.ZIP_DEFLATED)
        self.refuse([("report.csv",b"X"*(8*1048576+1))],"quota")
    def test_content_mismatch(self):self.refuse([("report.csv",b"a\x00b")],"format")
    def test_selection_allowlist(self):
        archive(self.a,[("example.exe",b"test")]);self.assertEqual(self.cmd("preview","--require","example.exe","--",self.a)[0],2)
    def test_duplicate_checklist(self):
        self.assertEqual(self.cmd("preview","--require","A.txt","--require","a.TXT","--",self.a)[0],2)
    def test_encryption_flag_refused(self):
        archive(self.a,[("report.csv",b"hello")],zipfile.ZIP_STORED)
        b=bytearray(self.a.read_bytes());k=b.index(b"PK\x01\x02");b[6]|=1;b[k+8]|=1;self.a.write_bytes(b)
        self.assertIn("encrypted",self.inspect(self.a,expected=3)["sources"][0]["error"])
    def test_modified_data_fails_crc(self):
        archive(self.a,[("report.csv",b"distinct-marker")],zipfile.ZIP_STORED)
        self.a.write_bytes(self.a.read_bytes().replace(b"distinct-marker",b"altered-bytes!!"))
        self.assertIn("CRC",self.inspect(self.a,expected=3)["sources"][0]["error"])
    def test_non_zip_and_trailing_data(self):
        self.a.write_bytes(b"This is not a ZIP");self.inspect(self.a,expected=3)
        archive(self.a,[("report.csv",b"a")]);self.a.write_bytes(self.a.read_bytes()+b"x");self.inspect(self.a,expected=3)
    def test_directory_entry_and_unicode(self):
        name="香港.csv";archive(self.a,[("folder/",b""),("folder/"+name,"a,乙\n".encode())])
        need=["--require",name];r=self.inspect(self.a,need=need)
        self.assertEqual(self.get(r["preview_token"],self.a,need=need)[0],0)
        self.assertEqual((self.out/"source-001"/name).read_text(encoding="utf-8"),"a,乙\n")
    def test_per_source_checklist_matrix(self):
        archive(self.a,[("report.csv",b"r"),("note.txt",b"n")]); archive(self.b,[("report.csv",b"r")])
        need=self.need+["--require","note.txt"];r=self.inspect(self.a,self.b,need=need,expected=3)
        self.assertTrue(r["sources"][0]["checklist"]["ready"]);self.assertEqual(r["sources"][1]["checklist"]["missing"],["note.txt"])
    def test_preview_text_mode(self):
        archive(self.a,[("sub/report.csv",b"r")]);c,o,e=self.cmd("preview",*self.need,"--",self.a)
        self.assertEqual(c,0,e);self.assertIn("sub/report.csv",o);self.assertIn("READY",o);self.assertIn("Preview token:",o)
    def test_cap_entry_count(self):
        self.refuse([("report.csv",b"r")]+[(f"{i}.txt",b"") for i in range(512)],"quota")
    def test_args(self):
        self.assertEqual(self.cmd("--help")[0],0);self.assertEqual(self.cmd("--version")[0],0)
        self.assertEqual(self.cmd("preview","--require","report.csv","--")[0],2)
        self.assertEqual(self.cmd("receive",*self.need,"--out",self.out,"--",self.a)[0],2)

if __name__=="__main__": unittest.main(verbosity=2)

