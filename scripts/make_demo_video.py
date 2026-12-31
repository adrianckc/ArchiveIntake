"""Generate a silent 30-second walkthrough from actual synthetic app renders.
Requires existing FFmpeg, no screen capture, music, service or installation.
"""
from pathlib import Path
import subprocess,tempfile,json,shutil
root=Path(__file__).resolve().parents[1]
ff=shutil.which("ffmpeg");probe=shutil.which("ffprobe")
if not ff or not probe:raise SystemExit("Existing FFmpeg and ffprobe required")
(root/".local").mkdir(exist_ok=True)
images=[root/"docs"/n for n in ("windows-profile-wide.png","windows-blocked.png","windows-profile.zh-HK.png","windows-received.png")]
dur=[7,8,7,8]
caps=["1. Open a saved supplier profile and select the report date.","2. Missing supplier? The batch is blocked; nothing is written.","3. Review CSV date checks and the selected files. EN / zh-HK.","4. Confirm a private new folder, receive, and verify local receipts."]
with tempfile.TemporaryDirectory(prefix="archive-demo-",dir=str(root/".local")) as t:
 t=Path(t);capt=t/"captions.ass"
 lines=["[Script Info]","ScriptType: v4.00+","PlayResX: 1280","PlayResY: 720","[V4+ Styles]","Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding","Style: Default,Segoe UI,26,&H00FFFFFF,&H000000FF,&H00151B24,&H00151B24,0,0,0,0,100,100,0,0,3,7,0,2,32,32,24,1","[Events]","Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text"]
 pos=0
 for d,c in zip(dur,caps):
  lines.append(f"Dialogue: 0,0:00:{pos:02}.00,0:00:{pos+d:02}.00,Default,,0,0,0,,{c}");pos+=d
 capt.write_text("\n".join(lines),encoding="utf-8")
 args=[ff,"-hide_banner","-loglevel","error","-n","-threads","2","-filter_complex_threads","1"]
 for img,d in zip(images,dur):args+=["-loop","1","-framerate","15","-t",str(d),"-i",str(img)]
 filters=[f"[{i}:v]scale=1240:620:force_original_aspect_ratio=decrease,pad=1280:720:(ow-iw)/2:20:color=0x151b24,setsar=1,fps=15,format=yuv420p[v{i}]" for i in range(4)]
 filters.append("".join(f"[v{i}]" for i in range(4))+"concat=n=4:v=1:a=0[v]")
 filters.append("[v]ass=captions.ass[out]")
 out=root/"docs"/"demo.mp4"
 args+=["-filter_complex",";".join(filters),"-map","[out]","-an","-c:v","libx264","-preset","fast","-crf","20","-threads","2","-t","30","-movflags","+faststart",str(out)]
 subprocess.run(args,cwd=t,check=True)
 info=json.loads(subprocess.check_output([probe,"-v","error","-show_entries","format=duration,size:stream=codec_type,width,height","-of","json",str(out)]))
 assert len(info["streams"])==1 and info["streams"][0]["codec_type"]=="video"
 assert info["streams"][0]["width"]==1280 and info["streams"][0]["height"]==720 and abs(float(info["format"]["duration"])-30)<.1
 print(json.dumps(info,indent=2))
