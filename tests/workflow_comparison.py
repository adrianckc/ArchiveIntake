"""Same checklist answer on four small, benign, checked-in ZIPs, Windows bsdtar.
This is not an equal-work throughput benchmark: ArchiveIntake additionally verifies
ZIP data and safety policy and emits a receipt-ready manifest. Warm local files.
"""
import json,pathlib,platform,shutil,statistics,subprocess,sys,time
exe=pathlib.Path(sys.argv[1]).resolve()
sample=pathlib.Path(__file__).resolve().parents[1]/"examples"/"fixtures"
names=["north.zip","south.zip","missing.zip","duplicate.zip"];paths=[sample/n for n in names]
tar=shutil.which("tar"); assert tar
def base():
    counts=[]
    for p in paths:
        rows=subprocess.run([tar,"-tf",str(p)],check=True,capture_output=True).stdout.decode().splitlines()
        n=sum(s.rsplit("/",1)[-1].lower()=="report.csv" for s in rows)
        counts.append("missing" if n==0 else "ready" if n==1 else "ambiguous")
    return counts
def candidate():
    r=subprocess.run([str(exe),"preview","--json","--require","report.csv","--",*map(str,paths)],capture_output=True)
    assert r.returncode==3,r
    rows=json.loads(r.stdout)["sources"]
    return ["ready" if x["checklist"]["ready"] else "missing" if x["checklist"]["missing"] else "ambiguous" for x in rows]
expected=["ready","ready","missing","ambiguous"]
for run in [base,candidate]:assert run()==expected
samples={"bsdtar_plus_basename_check":[],"archive_intake_preview":[]}
for i in range(15):
    pairs=[(base,"bsdtar_plus_basename_check"),(candidate,"archive_intake_preview")]
    for run,key in (pairs if i%2 else pairs[::-1]):
        t=time.perf_counter();answer=run();delta=(time.perf_counter()-t)*1000; assert answer==expected
        samples[key].append(round(delta,3))
print(json.dumps({"fixture_count":len(paths),"compressed_bytes":sum(p.stat().st_size for p in paths),"expected":expected,
"platform":platform.system()+" "+platform.release(),"tar":subprocess.check_output([tar,"--version"],text=True).splitlines()[0],
"warm_runs_each":15,"medians_ms":{k:round(statistics.median(v),3) for k,v in samples.items()},"samples_ms":samples,
"boundary":"Warm tiny synthetic batch; baseline invokes tar four times vs one ArchiveIntake process and checks names only. No general speed or manual time-saving claim."},indent=2))

