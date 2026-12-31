"""Optional compatibility test against original v0.1 release CLI, not a mock."""
import pathlib,sys,subprocess,tempfile,zipfile,json
old,new=[str(pathlib.Path(s).resolve()) for s in sys.argv[1:3]]
with tempfile.TemporaryDirectory() as d:
 p=pathlib.Path(d);z=p/"sample.zip";out=p/"received"
 with zipfile.ZipFile(z,"w") as f:f.writestr("report.csv","a,b\n1,2\n")
 def c(exe,*a):return subprocess.run([exe,*map(str,a)],check=True,capture_output=True).stdout
 r=json.loads(c(old,"preview","--require","report.csv","--json","--",z))
 c(old,"receive","--require","report.csv","--out",out,"--confirm",r["preview_token"],"--",z)
 schema=json.loads((out/"receipt.json").read_text())["schema"];assert schema in (1,2)
 result=json.loads(c(new,"verify","--receipt",out/"receipt.json"))
 assert result["verified"] and result["schema"]==schema and result["output_count"]==1
 assert (out/"source-001"/"report.csv").read_bytes()==b"a,b\n1,2\n"
print("Actual earlier release receipt verified by current candidate.")
