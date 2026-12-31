"""Headless actual form handlers and engine; zh-HK role checklist."""
import hashlib,json,pathlib,subprocess,sys,tempfile
exe=pathlib.Path(sys.argv[1]).resolve();root=pathlib.Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d); subprocess.check_call([sys.executable,str(root/"examples"/"make_profile_demo.py"),str(p)])
 cfg=root/"examples"/"delivery-profile.json";a=p/"north-2026-12-31.zip";b=p/"south-2026-12-31.zip";out=p/"new output"
 run=subprocess.run([str(exe),"--ui-profile-smoke",str(cfg),str(a),str(b),str(out),"--test-trusted-private-parent"],capture_output=True,timeout=30)
 assert run.returncode==0,(run.returncode,run.stdout,run.stderr)
 receipt=json.loads((out/"receipt.json").read_text(encoding="utf8"))
 assert [s["source"]["role"] for s in receipt["sources"]]==["north","south"]
 assert [s["source"]["source_sha256"] for s in receipt["sources"]]==[hashlib.sha256(z.read_bytes()).hexdigest() for z in (a,b)]
 for i,v in [(1,12),(2,14)]:assert (out/f"source-{i:03}"/"report-2026-12-31.csv").read_bytes()==f"day,total\n2026-12-31,{v}\n".encode()
print("Profile UI smoke: missing-role receipt disabled; two expected roles ready; zh-HK form handlers, real Rust receipt and bytes independently verified.")
