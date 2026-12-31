// Offline Windows Forms front end. All ZIP parsing and writes are in the Rust CLI.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading.Tasks;
using System.Windows.Forms;
using System.Web.Script.Serialization;

class Window : Form
{
    readonly TextBox required = new TextBox();
    readonly ListBox archives = new ListBox();
    readonly ListView matrix = new ListView();
    readonly Label status = new Label();
    readonly Button pick = new Button(), clear = new Button(), preview = new Button(), receive = new Button();
    readonly string engine = Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"archive-intake.exe");
    string token; bool busy;
    public bool Offscreen;
    protected override bool ShowWithoutActivation {get{return Offscreen;}}
    protected override CreateParams CreateParams {get{var cp=base.CreateParams;if(Offscreen)cp.ExStyle|=0x08000000;return cp;}}
    public Window()
    {
        Text = "ArchiveIntake  •  ZIP receiving desk"; MinimumSize = new Size(720,620);
        Size = new Size(860,720); StartPosition = FormStartPosition.CenterScreen;
        Font = new Font("Segoe UI",10); AutoScaleMode = AutoScaleMode.Font;
        var shell = new TableLayoutPanel { Dock=DockStyle.Fill, Padding=new Padding(22), ColumnCount=1, RowCount=11 };
        shell.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,100));
        foreach (float n in new float[]{36,27,30,80,36,84,36,30,0,45,45})
            shell.RowStyles.Add(n==0 ? new RowStyle(SizeType.Percent,100) : new RowStyle(SizeType.Absolute,n));
        Controls.Add(shell);
        var title=new Label {Text="ArchiveIntake",Font=new Font("Segoe UI",19,FontStyle.Bold),AutoSize=true};
        shell.Controls.Add(title,0,0);
        shell.Controls.Add(new Label {Text="Check a delivery before receiving any files. Nothing leaves this computer.",AutoSize=true},0,1);
        shell.Controls.Add(new Label {Text="1   Required filenames  ·  one per line, exactly once in each ZIP",AutoSize=true},0,2);
        required.Multiline=true;required.ScrollBars=ScrollBars.Vertical;required.Dock=DockStyle.Fill;required.Text="report.csv";shell.Controls.Add(required,0,3);
        var bar=new FlowLayoutPanel{Dock=DockStyle.Fill};pick.Text="Add ZIP files…";clear.Text="Clear list"; foreach(var btn in new[]{pick,clear}){btn.AutoSize=true;bar.Controls.Add(btn);}
        shell.Controls.Add(bar,0,4);archives.Dock=DockStyle.Fill;archives.HorizontalScrollbar=true;shell.Controls.Add(archives,0,5);
        preview.Text="2   Preview batch";preview.AutoSize=true;shell.Controls.Add(preview,0,6);
        shell.Controls.Add(new Label{Text="Checklist results and selected members",AutoSize=true},0,7);
        matrix.View=View.Details;matrix.FullRowSelect=true;matrix.GridLines=true;matrix.Dock=DockStyle.Fill;
        matrix.Columns.Add("Source / file",295); matrix.Columns.Add("Result",110);matrix.Columns.Add("Details",370);shell.Controls.Add(matrix,0,8);
        status.AutoEllipsis=true;status.Dock=DockStyle.Fill;status.Text="Add one or more ZIP files to start.";shell.Controls.Add(status,0,9);
        receive.Text="3   Receive in a new folder…";receive.AutoSize=true;shell.Controls.Add(receive,0,10);
        pick.Click+=(s,e)=>{using(var d=new OpenFileDialog{Filter="ZIP archives (*.zip)|*.zip",Multiselect=true}){if(d.ShowDialog(this)==DialogResult.OK){foreach(string f in d.FileNames){if(!archives.Items.Contains(f))archives.Items.Add(f);}InvalidatePreview();}}};
        clear.Click+=(s,e)=>{archives.Items.Clear();InvalidatePreview();};
        required.TextChanged+=(s,e)=>InvalidatePreview();
        preview.Click+=async(s,e)=>await Preview();
        receive.Click+=async(s,e)=>{using(var d=new SaveFileDialog{Title="Name a NEW destination folder (not an existing folder)",Filter="New receiving folder|*.*",FileName="Received batch",AddExtension=false,CheckFileExists=false,OverwritePrompt=false}){
            if(d.ShowDialog(this)!=DialogResult.OK)return;
            if(File.Exists(d.FileName)||Directory.Exists(d.FileName)){MessageBox.Show(this,"Pick a new name. No files have been written.");return;}
            if(MessageBox.Show(this,"Receive only the selected files shown in the preview to:\n"+d.FileName,"Confirm receipt",MessageBoxButtons.OKCancel,MessageBoxIcon.Question)!=DialogResult.OK)return;
            await Receive(d.FileName);
        }};
        FormClosing+=(s,e)=>{if(busy){e.Cancel=true;System.Media.SystemSounds.Beep.Play();}};
        SetBusy(false);
    }
    void InvalidatePreview(){token=null;matrix.Items.Clear();status.Text="Inputs changed. Preview again before receiving.";SetBusy(false);}
    void SetBusy(bool b){busy=b;pick.Enabled=clear.Enabled=required.Enabled=!b;preview.Enabled=!b&&archives.Items.Count>0;receive.Enabled=!b&&token!=null;}
    static string Quote(string a){
        var s=new StringBuilder("\"");int n=0;
        foreach(char c in a){if(c=='\\'){n++;continue;}if(c=='"'){s.Append('\\',2*n+1);s.Append(c);}else{s.Append('\\',n);s.Append(c);}n=0;}
        return s.Append('\\',2*n).Append('"').ToString();
    }
    class Result{public int Code;public string Out,Err;}
    Task<Result> Engine(string command, string dest){
        var args=new List<string>{command,"--json"};foreach(string r in required.Lines.Where(x=>!String.IsNullOrWhiteSpace(x))){args.Add("--require");args.Add(r.Trim());}
        if(dest!=null){args.Add("--out");args.Add(dest);args.Add("--confirm");args.Add(token);}
        args.Add("--");args.AddRange(archives.Items.Cast<string>());
        var pi=new ProcessStartInfo{FileName=engine,Arguments=String.Join(" ",args.Select(Quote)),UseShellExecute=false,CreateNoWindow=true,RedirectStandardOutput=true,RedirectStandardError=true,StandardOutputEncoding=Encoding.UTF8,StandardErrorEncoding=Encoding.UTF8};
        return Task.Run(()=>{using(var p=Process.Start(pi)){var o=p.StandardOutput.ReadToEndAsync();var e=p.StandardError.ReadToEndAsync();p.WaitForExit();Task.WaitAll(o,e);return new Result{Code=p.ExitCode,Out=o.Result,Err=e.Result};}});
    }
    void Add(string first,string second,string third){matrix.Items.Add(new ListViewItem(new string[]{first,second,third}));}
    public async Task<bool> Preview(){
        token=null;matrix.Items.Clear();SetBusy(true);status.Text="Checking ZIPs. No files are being written.";
        try{
            var r=await Engine("preview",null);if(r.Code!=0&&r.Code!=3)throw new Exception(r.Err.Trim());
            var j=new JavaScriptSerializer{MaxJsonLength=8*1024*1024};var root=(Dictionary<string,object>)j.DeserializeObject(r.Out);
            foreach(Dictionary<string,object> src in (object[])root["sources"]){
                string name=(string)src["source_name"];
                if(src.ContainsKey("error")){Add(name,"Blocked",(string)src["error"]);continue;}
                var c=(Dictionary<string,object>)src["checklist"];
                var misses=((object[])c["missing"]).Cast<string>().Select(x=>"Missing: "+x);
                var dupes=((object[])c["ambiguous"]).Cast<string>().Select(x=>"Ambiguous: "+x);
                Add(name,(bool)c["ready"]?"Ready":"Blocked",String.Join("; ",misses.Concat(dupes)));
                foreach(Dictionary<string,object> member in (object[])c["members"]){
                    if((bool)member["selected"])Add("   "+(string)member["path"],"Selected",member["bytes"]+" bytes");
                }
            }
            token=(string)root["preview_token"];status.Text=token!=null?"All ZIPs pass. Review selected files, then choose a new receiving folder.":"Batch blocked. Nothing written. Resolve the highlighted missing, duplicate or refused entries.";
            return token!=null;
        }catch(Exception e){status.Text="Preview failed: "+e.Message;return false;}finally{SetBusy(false);}
    }
    public async Task<bool> Receive(string path){
        SetBusy(true);status.Text="Rechecking inputs and writing selected files…";
        try{var r=await Engine("receive",path);if(r.Code!=0)throw new Exception(r.Code==3?"Batch no longer passes. Preview again.":r.Err.Trim());status.Text="Received. Verified files and receipt.json in "+path;return true;}
        catch(Exception e){status.Text="Receive failed: "+e.Message;return false;}
        finally{token=null;SetBusy(false);}
    }
    public void AddTestInput(string p){archives.Items.Add(p);InvalidatePreview();}
    public string StatusText {get{return status.Text;}}
    public bool CanReceive {get{return receive.Enabled;}}
    public int ResultsCount {get{return matrix.Items.Count;}}
    public void ChangeTestRequirement(){required.Text="other.csv";}
}
static class Program
{
    [STAThread] static int Main(string[] args){
        Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        using(var form=new Window()){
            if(args.Length==0){Application.Run(form);return 0;}
            // Exercise the actual form handlers + Rust executable without displaying a window.
            if(args.Length==3 && args[0]=="--render-demo"){
                var context=new ApplicationContext();int result=1;EventHandler start=null;
                start=async(s,e)=>{Application.Idle-=start;try{form.Offscreen=true;form.ShowInTaskbar=false;form.StartPosition=FormStartPosition.Manual;form.Location=new Point(-28000,-28000);form.Show();form.AddTestInput(args[1]);bool ready=await form.Preview();
                    if(ready){form.PerformLayout(); using(var bm=new Bitmap(form.Width,form.Height)){
                        form.DrawToBitmap(bm,new Rectangle(0,0,bm.Width,bm.Height));using(var stream=new FileStream(args[2],FileMode.CreateNew,FileAccess.Write,FileShare.None)){bm.Save(stream,System.Drawing.Imaging.ImageFormat.Png);}
                    } result=0;}
                }catch(Exception ex){Console.Error.WriteLine(ex.Message);}finally{context.ExitThread();}};
                Application.Idle+=start;Application.Run(context);return result;
            }
            if(args.Length==3 && args[0]=="--ui-smoke"){
                var context=new ApplicationContext();int result=1;
                EventHandler start=null;start=async(s,e)=>{Application.Idle-=start;
                    try{form.AddTestInput(args[1]);bool before=!form.CanReceive;bool ready=await form.Preview();
                    if(!ready)Console.Error.WriteLine(form.StatusText);
                    bool valid=before&&ready&&form.CanReceive&&form.ResultsCount==2;
                    form.ChangeTestRequirement();bool invalidated=!form.CanReceive;
                    form.Dispose();using(var again=new Window()){
                        again.AddTestInput(args[1]);bool prepared=await again.Preview();
                        result=valid&&invalidated&&prepared&&await again.Receive(args[2])?0:1;
                    }}catch(Exception ex){Console.Error.WriteLine(ex.ToString());result=2;}finally{context.ExitThread();}
                };Application.Idle+=start;Application.Run(context);return result;
            }
            return 2;
        }
    }
}
