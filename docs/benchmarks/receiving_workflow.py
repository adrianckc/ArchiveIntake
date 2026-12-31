"""ArchiveIntake v1.0.0 synthetic receiving workflow check (Windows).
Uses only generated small ZIPs and trusted private TemporaryDirectory output.
Run: python docs/benchmarks/receiving_workflow.py PATH_TO_RELEASE_EXE --json NEW.json
Requires an existing PowerShell Expand-Archive; no installs, policy changes or network.
The custom baseline is NOT equivalent to ArchiveIntake's safety model.
"""
import argparse
import csv
from datetime import datetime, timedelta, timezone
import hashlib
import io
import json
import os
import pathlib
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
import zipfile

DATE = "2026-12-31"
ROLES = [f"branch-{i:02d}" for i in range(1, 9)]
ROWS = 1000
REPORT = f"report-{DATE}.csv"
HEADER = ["day", "total", "reference"]
RUNS = 5

def sha(data):
    return hashlib.sha256(data).hexdigest()

def file_sha(path):
    return sha(path.read_bytes())

def csv_bytes(index, *, date=DATE, offset=0):
    return ("day,total,reference\n" + "".join(
        f"{date},{index*1000+i+offset},sample-{index:02d}-{i:04d}\n"
        for i in range(ROWS))).encode("utf8")

def make_zip(path, content, duplicate=False):
    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as z:
        # Fixed stamp improves fixture reproducibility; app date checks use explicit data.
        def member(name, b):
            inf = zipfile.ZipInfo(name, (2026,12,31,0,0,0))
            inf.compress_type = zipfile.ZIP_DEFLATED
            inf.create_system = 0
            z.writestr(inf, b)
        member("reports/"+REPORT, content)
        member("metadata/packing-note.txt", b"unselected synthetic packing note\n")
        if duplicate:
            member("old/"+REPORT, content)
    return path

def run(argv, *, expected=0, env=None):
    p = subprocess.run([str(a) for a in argv], capture_output=True,
                       timeout=90, env=env)
    assert p.returncode == expected, (p.returncode, p.stdout, p.stderr)
    return p.stdout.decode("utf-8-sig")

def parse_json(s):
    return json.loads(s)

def check_outputs(out, expected):
    """Independent oracle derived from fixture generation, not app/ZIP metadata."""
    found = {str(p.relative_to(out)).replace(os.sep, "/"): file_sha(p)
             for p in out.rglob("*") if p.is_file() and p.suffix == ".csv"}
    assert found == expected, (found, expected)
    assert not list(out.rglob("packing-note.txt"))
    assert not list(out.rglob("*.zip"))

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("cli", type=pathlib.Path)
    parser.add_argument("--json", type=pathlib.Path, required=True)
    args = parser.parse_args()
    assert os.name == "nt", "Windows comparison only"
    cli = args.cli.resolve(strict=True)
    cli_version=run([cli,"--version"]).strip()
    assert cli_version=="archive-intake 1.0.0 Stable", cli_version
    ps = shutil.which("pwsh.exe") or shutil.which("powershell.exe")
    assert ps, "Existing PowerShell required"
    ps_args = [ps,"-NoProfile","-NonInteractive","-Command"]
    version = parse_json(run(ps_args + [
      "@{powershell=$PSVersionTable.PSVersion.ToString(); archive=(Get-Command Expand-Archive -ErrorAction Stop).Module.Version.ToString()} | ConvertTo-Json -Compress"]))
    fixtures = {role:csv_bytes(i) for i,role in enumerate(ROLES,1)}
    expected = {f"source-{i:03}/{REPORT}":sha(fixtures[role])
                for i,role in enumerate(ROLES,1)}
    with tempfile.TemporaryDirectory(prefix="archive-intake-promotion-") as tmp:
        root = pathlib.Path(tmp)
        profile = root/"profile.json"
        profile.write_text(json.dumps({"schema":1,"name":"Daily branch delivery",
          "roles":[{"id":role,"archive":role+"-{date}.zip","files":[
            {"name":"report-{date}.csv","header":HEADER,"min_rows":ROWS,
             "max_rows":ROWS,"date_column":"day"}]} for role in ROLES]}, indent=2),
          encoding="utf8")
        sources = [make_zip(root/"input"/f"{role}-{DATE}.zip",fixtures[role]) for role in ROLES]
        initial = {p.name:file_sha(p) for p in sources}
        size = sum(p.stat().st_size for p in sources)
        common = ["--profile",profile,"--date",DATE,"--json"]
        def preview(paths, expected_exit=0):
            return parse_json(run([cli,"preview",*common,"--",*paths],expected=expected_exit))
        def receive(paths,token,out,expected_exit=0):
            return run([cli,"receive",*common,"--out",out,"--confirm",token,
                        "--trusted-private-parent","--",*paths],expected=expected_exit)
        def verify(out,expected_exit=0):
            data = run([cli,"verify","--receipt",out/"receipt.json"],expected=expected_exit)
            return parse_json(data) if expected_exit == 0 else None
        def unchanged():
            assert {p.name:file_sha(p) for p in sources} == initial
        def intake(out):
            t0 = time.perf_counter()
            prev = preview(sources)
            t1 = time.perf_counter()
            assert prev["ready"] and prev["preview_token"]
            receive(sources,prev["preview_token"],out)
            t2 = time.perf_counter()
            val = verify(out)
            assert val["verified"] and val["output_count"] == len(ROLES)
            check_outputs(out,expected); unchanged()
            t3 = time.perf_counter()
            return {"preview_ms":(t1-t0)*1000,"receive_ms":(t2-t1)*1000,
                    "verify_and_oracle_ms":(t3-t2)*1000,"total_ms":(t3-t0)*1000}
        def baseline(out):
            # Deliberately custom harness, not a claim of builtin PowerShell checks.
            # Only our generated benign archives enter Expand-Archive.
            t0 = time.perf_counter()
            assert [p.name for p in sources] == [f"{role}-{DATE}.zip" for role in ROLES]
            for i, p in enumerate(sources,1):
                with zipfile.ZipFile(p) as z:
                    names = [n for n in z.namelist() if pathlib.PurePosixPath(n).name==REPORT]
                    assert len(names)==1
                    text=z.read(names[0]).decode("utf8")
                    reader=csv.reader(io.StringIO(text),strict=True)
                    assert next(reader)==HEADER
                    rows=list(reader)
                    assert len(rows)==ROWS and all(len(r)==3 and r[0]==DATE for r in rows)
                    assert sha(text.encode("utf8"))==expected[f"source-{i:03}/{REPORT}"]
            t1 = time.perf_counter()
            out.mkdir()
            record=[]
            with tempfile.TemporaryDirectory(prefix="expand-",dir=root) as st:
                stage=pathlib.Path(st)
                plan=[{"source":str(p),"target":str(stage/f"source-{i:03}")}
                      for i,p in enumerate(sources,1)]
                planfile=stage/"plan.json"
                planfile.write_text(json.dumps(plan),encoding="utf8")
                env=dict(os.environ,ARCHIVE_BENCH_PLAN=str(planfile))
                run(ps_args+["$ErrorActionPreference='Stop'; "
                    "$plan=Get-Content -LiteralPath $env:ARCHIVE_BENCH_PLAN -Raw | ConvertFrom-Json; "
                    "foreach($entry in $plan){Expand-Archive -LiteralPath $entry.source -DestinationPath $entry.target}"],
                    env=env)
                for i,p in enumerate(sources,1):
                    rel=f"source-{i:03}/{REPORT}"
                    dest=out/rel;dest.parent.mkdir()
                    shutil.copyfile(stage/f"source-{i:03}"/"reports"/REPORT,dest)
                    record.append({"source":p.name,"source_sha256":file_sha(p),
                                   "output":rel,"output_sha256":file_sha(dest)})
            (out/"receipt.json").write_text(json.dumps(record),encoding="utf8")
            t2=time.perf_counter()
            for row in parse_json((out/"receipt.json").read_text(encoding="utf8")):
                assert file_sha(out/row["output"])==row["output_sha256"]
            check_outputs(out,expected); unchanged()
            t3=time.perf_counter()
            return {"preview_ms":(t1-t0)*1000,"receive_ms":(t2-t1)*1000,
                    "verify_and_oracle_ms":(t3-t2)*1000,"total_ms":(t3-t0)*1000}
        # One unrecorded warmup per engine; alternate order; no cache flushing.
        baseline(root/"warm-baseline")
        intake(root/"warm-intake")
        samples={"archive_intake":[],"powershell_custom":[]}
        for i in range(RUNS):
            operations=[("archive_intake",intake),("powershell_custom",baseline)]
            if i%2:operations.reverse()
            for name,fn in operations:
                samples[name].append(fn(root/f"{name}-{i}"))
        safety={}
        def blocked(name,paths,reason):
            before=set(root.iterdir())
            result=preview(paths,3)
            assert not result["ready"] and result["preview_token"] is None
            assert reason(result), name
            assert before==set(root.iterdir())
            safety[name]="pass"
        blocked("missing_whole_supplier",sources[:-1],
                lambda r: any(x["code"]=="missing_role" and x["role"]==ROLES[-1] for x in r["roster_issues"]))
        blocked("duplicate_supplier",[sources[0],*sources],
                lambda r: any(x["code"]=="duplicate_role" and x["role"]==ROLES[0] for x in r["roster_issues"]))
        stale=make_zip(root/"stale"/sources[0].name,csv_bytes(1,date="2026-12-30"))
        blocked("stale_csv_with_correct_filename",[stale,*sources[1:]],
                lambda r: any("date mismatch" in (x.get("error") or "") for x in r["sources"]))
        duplicate=make_zip(root/"duplicate"/sources[0].name,fixtures[ROLES[0]],duplicate=True)
        blocked("duplicate_required_basename",[duplicate,*sources[1:]],
                lambda r: any(REPORT in (x.get("checklist") or {}).get("ambiguous",[]) for x in r["sources"]))
        mutated=make_zip(root/"mutated"/sources[0].name,fixtures[ROLES[0]])
        paths=[mutated,*sources[1:]]
        token=preview(paths)["preview_token"]
        make_zip(mutated,csv_bytes(1,offset=7))
        forbidden=root/"forbidden"
        receive(paths,token,forbidden,2)
        assert not forbidden.exists()
        safety["changed_after_preview_refused"]="pass"
        token=preview(sources)["preview_token"]
        occupied=root/"occupied";occupied.mkdir()
        sentinel=occupied/"sentinel.txt";sentinel.write_text("keep",encoding="utf8")
        receive(sources,token,occupied,2)
        assert sentinel.read_text(encoding="utf8")=="keep" and list(occupied.iterdir())==[sentinel]
        safety["existing_destination_preserved"]="pass"
        output=root/"archive_intake-0"
        summary=parse_json(run([cli,"summary","--receipt",output/"receipt.json"]))
        assert set(summary)=={"schema","kind","source_count","received_file_count","total_bytes"}
        assert summary["source_count"]==len(ROLES) and summary["received_file_count"]==len(ROLES)
        safety["count_only_verified_summary"]="pass"
        (output/"source-001"/REPORT).write_text("tampered",encoding="utf8")
        verify(output,2)
        safety["changed_output_detected"]="pass"
        unchanged(); safety["source_sha256_unchanged"]="pass"
        out={"schema":1,"date_hkt":datetime.now(timezone(timedelta(hours=8))).date().isoformat(),
             "fixture_report_date":DATE,"archive_intake_version":cli_version,"cli_sha256":file_sha(cli),
             "platform":platform.system()+" "+platform.release()+" "+platform.machine(),
             "python":platform.python_version(),"powershell":version,
             "fixture":{"sources":len(ROLES),"csv_rows_each":ROWS,"zip_members_each":2,
                        "selected_files":len(ROLES),"selected_bytes":sum(map(len,fixtures.values())),
                        "compressed_bytes":size},
             "runs_per_engine":RUNS,
             "result":"all measured runs selected exactly the expected reports; hashes matched",
             "samples_ms":{k:[{a:round(b,3) for a,b in s.items()} for s in v] for k,v in samples.items()},
             "medians_ms":{k:{metric:round(statistics.median(s[metric] for s in v),3)
                     for metric in v[0]} for k,v in samples.items()},
             "total_ranges_ms":{k:[round(min(s["total_ms"] for s in v),3),
                                    round(max(s["total_ms"] for s in v),3)] for k,v in samples.items()},
             "archive_intake_safety_fixture_checks":safety,
             "boundary":"Warm synthetic data only. Includes process/module startup, read/write, custom verification and stage cleanup. PowerShell baseline has extra Python roster/CSV checks and basic receipt; no claim of equal security, general extraction throughput, user-time savings or product superiority. PowerShell was not given adversarial input.",
            }
        args.json.parent.mkdir(parents=True,exist_ok=True)
        with args.json.open("x",encoding="utf8",newline="\n") as f:
            json.dump(out,f,indent=2);f.write("\n")
        print(json.dumps(out,indent=2))

if __name__=="__main__":
    main()
