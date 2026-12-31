"""Synthetic only. Optional 1GiB expanded acceptance benchmark; scoped temporary disk.
Measures Windows process peak working set/peak sampled private bytes. No user files.
"""
import argparse,ctypes,ctypes.wintypes as W,hashlib,json,os,pathlib,platform,random,subprocess,sys,tempfile,time,zipfile
MiB=1048576
class Info(ctypes.Structure):
 _fields_=[("cb",W.DWORD),("Faults",W.DWORD)]+[(n,ctypes.c_size_t) for n in ("PeakWorkingSet","WorkingSet","QuotaPeakPaged","QuotaPaged","QuotaPeakNonPaged","QuotaNonPaged","Pagefile","PeakPagefile","Private")]
def invoke(exe,args):
 start=time.perf_counter();capture_out=tempfile.TemporaryFile();capture_err=tempfile.TemporaryFile();p=subprocess.Popen([str(exe),*map(str,args)],stdout=capture_out,stderr=capture_err)
 peak=private=0
 if sys.platform=="win32":
  fn=ctypes.windll.psapi.GetProcessMemoryInfo;fn.argtypes=[W.HANDLE,ctypes.POINTER(Info),W.DWORD];fn.restype=W.BOOL
  while p.poll() is None:
   m=Info();m.cb=ctypes.sizeof(m)
   if fn(int(p._handle),ctypes.byref(m),m.cb):peak=max(peak,m.PeakWorkingSet);private=max(private,m.Private)
   if time.perf_counter()-start>180:p.kill();p.wait();raise TimeoutError("stream benchmark hard timeout")
   time.sleep(.01)
  m=Info();m.cb=ctypes.sizeof(m)
  if fn(int(p._handle),ctypes.byref(m),m.cb):peak=max(peak,m.PeakWorkingSet);private=max(private,m.Private)
 p.wait(timeout=180);capture_out.seek(0);capture_err.seek(0);out=capture_out.read();err=capture_err.read();capture_out.close();capture_err.close()
 assert p.returncode==0,(p.returncode,err,out[:2048])
 return json.loads(out),{"elapsed_s":round(time.perf_counter()-start,3),"peak_working_set_mib":round(peak/MiB,2) if peak else None,"peak_sampled_private_mib":round(private/MiB,2) if private else None}
def main():
 a=argparse.ArgumentParser();a.add_argument("exe",type=pathlib.Path);a.add_argument("--sources",type=int,default=4);a.add_argument("--member-mib",type=int,default=64);a.add_argument("--members",type=int,default=4);args=a.parse_args()
 assert 1<=args.sources<=4 and 1<=args.member_mib<=64 and 1<=args.members<=4
 with tempfile.TemporaryDirectory(prefix="archive-intake-stream-",dir=pathlib.Path(__file__).resolve().parents[1]/".local") as d:
  root=pathlib.Path(d);paths=[];expected={};rng=random.Random(20261231);alpha=b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";table=bytes(alpha[i%64] for i in range(256))
  t=time.perf_counter()
  for i in range(args.sources):
   p=root/f"source{i}.zip";paths.append(p)
   with zipfile.ZipFile(p,"w",compression=zipfile.ZIP_DEFLATED,compresslevel=1) as z:
    for j in range(args.members):
     name=f"part{j}.txt";h=hashlib.sha256()
     with z.open(name,"w") as out:
      for _ in range(args.member_mib):
       b=rng.randbytes(MiB).translate(table);h.update(b);out.write(b)
     expected[(i,j)]=h.hexdigest()
  profile=root/"p.json";profile.write_text(json.dumps({"schema":1,"name":"Synthetic bounded streaming","roles":[{"id":f"role{i}","archive":p.name,"files":[{"name":f"part{j}.txt"} for j in range(args.members)]} for i,p in enumerate(paths)]}),encoding="utf8")
  metrics={"fixture_bytes_expanded":args.sources*args.members*args.member_mib*MiB,"input_bytes":sum(p.stat().st_size for p in paths),"fixture_generation_s":round(time.perf_counter()-t,3),"platform":platform.platform(),"seed":20261231,"runs":{}}
  exe=args.exe.resolve();base=["--profile",profile,"--date","2026-12-31","--json"]
  report,metrics["runs"]["preview"]=invoke(exe,["preview",*base,"--",*paths]);assert report["ready"] and len(report["sources"])==args.sources
  for i,row in enumerate(report["sources"]):
   actual={m["path"]:m["sha256"] for m in row["checklist"]["members"]}
   assert actual=={f"part{j}.txt":expected[(i,j)] for j in range(args.members)}
  out=root/"received";_,metrics["runs"]["receive"]=invoke(exe,["receive",*base,"--trusted-private-parent","--out",out,"--confirm",report["preview_token"],"--",*paths])
  verification,metrics["runs"]["verify"]=invoke(exe,["verify","--receipt",out/"receipt.json"]);assert verification["verified"]
  for (i,j),h in expected.items():
   with open(out/f"source-{i+1:03}"/f"part{j}.txt","rb") as f:assert hashlib.file_digest(f,"sha256").hexdigest()==h
  metrics["independent_output_hashes_verified"]=len(expected)
  print(json.dumps(metrics,indent=2))
if __name__=="__main__":main()
