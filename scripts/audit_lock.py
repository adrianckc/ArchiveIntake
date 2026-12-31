"""Optional CI-only public registry advisory check, no runtime telemetry.
Posts exact publicly resolved crates.io names/versions, never source or local file paths.
Any match or incomplete check fails closed for review.
"""
import json,pathlib,sys,tomllib,urllib.request
root=pathlib.Path(__file__).resolve().parents[1]
lock=tomllib.loads((root/"Cargo.lock").read_text(encoding="utf8"))
pkgs=sorted({(p["name"],p["version"]) for p in lock["package"] if p.get("source")=="registry+https://github.com/rust-lang/crates.io-index"})
if not pkgs:raise SystemExit("No crates found to check")
pending=[{"package":{"name":name,"ecosystem":"crates.io"},"version":version} for name,version in pkgs]
matches=set()
for _ in range(10):
 req=urllib.request.Request("https://api.osv.dev/v1/querybatch",json.dumps({"queries":pending}).encode(),{"Content-Type":"application/json"},method="POST")
 with urllib.request.urlopen(req,timeout=45) as response:
  body=response.read(4*1048576+1)
 if len(body)>4*1048576:raise SystemExit("OSV response too large")
 rows=json.loads(body)["results"]
 if len(rows)!=len(pending):raise SystemExit("OSV result count mismatch")
 follow=[]
 for q,r in zip(pending,rows):
  for v in r.get("vulns",[]):matches.add((q["package"]["name"],q["version"],v["id"]))
  if r.get("next_page_token"):follow.append({**q,"page_token":r["next_page_token"]})
 pending=follow
 if not pending:break
else:raise SystemExit("OSV pagination limit reached")
print(json.dumps({"lock_registry_packages":len(pkgs),"matches":[{"crate":n,"version":v,"advisory":i} for n,v,i in sorted(matches)]},indent=2))
sys.exit(1 if matches else 0)
