// Native local UI. No ZIP parsing or archive writes outside Rust engine.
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
    readonly TextBox required=new TextBox(), role=new TextBox();
    readonly ListBox archives=new ListBox();
    readonly ListView matrix=new ListView();
    readonly Label title=new Label(), intro=new Label(), modeText=new Label(), dateLabel=new Label(), profileInfo=new Label(), previousInfo=new Label(), requiredLabel=new Label(), mapLabel=new Label(), status=new Label();
    readonly Button pick=new Button(), clear=new Button(), chooseProfile=new Button(), editProfile=new Button(), legacy=new Button(), previousButton=new Button(), clearHistory=new Button(), map=new Button(), unmap=new Button(), preview=new Button(), receive=new Button(), cancel=new Button(), verify=new Button(), summary=new Button(), language=new Button();
    readonly DateTimePicker date=new DateTimePicker();
    readonly Dictionary<string,string> mapping=new Dictionary<string,string>(StringComparer.OrdinalIgnoreCase);
    readonly string engine=Path.Combine(AppDomain.CurrentDomain.BaseDirectory,"archive-intake.exe");
    string token,profile,prior; bool busy,zh; Process running;
    public bool Offscreen;
    string T(string en,string hk){return zh?hk:en;}
    protected override bool ShowWithoutActivation{get{return Offscreen;}}
    protected override CreateParams CreateParams{get{var cp=base.CreateParams;if(Offscreen)cp.ExStyle|=0x08000000;return cp;}}
    static Label Label(string name){return new Label{Text=name,AutoSize=true,Anchor=AnchorStyles.Left};}
    static FlowLayoutPanel Row(params Control[] controls){var r=new FlowLayoutPanel{Dock=DockStyle.Fill,AutoSize=true,WrapContents=true,Padding=new Padding(0,2,0,2)};foreach(var x in controls)r.Controls.Add(x);return r;}
    public Window()
    {
        StartPosition=FormStartPosition.CenterScreen; Font=new Font("Segoe UI",10);
        AutoScaleMode=AutoScaleMode.Dpi; AutoScroll=true; MinimumSize=new Size(720,620); Size=new Size(960,810);
        var shell=new TableLayoutPanel{Dock=DockStyle.Fill,AutoScroll=true,Padding=new Padding(16),ColumnCount=1,RowCount=11};
        shell.ColumnStyles.Add(new ColumnStyle(SizeType.Percent,100));
        foreach(float n in new float[]{34,28,38,30,72,39,87,40,0,45,45})
            shell.RowStyles.Add(n==0?new RowStyle(SizeType.Percent,100):new RowStyle(SizeType.Absolute,n));
        Controls.Add(shell);
        title.Font=new Font("Segoe UI",18,FontStyle.Bold);title.AutoSize=true;shell.Controls.Add(Row(title,language),0,0);
        intro.AutoSize=true;shell.Controls.Add(intro,0,1);
        var allButtons=new[]{pick,clear,chooseProfile,editProfile,legacy,previousButton,clearHistory,map,unmap,preview,receive,cancel,verify,summary,language};
        foreach(var b in allButtons){b.AutoSize=true;b.MinimumSize=new Size(40,30);}
        date.Format=DateTimePickerFormat.Custom;date.CustomFormat="yyyy-MM-dd";date.Width=125;date.Value=DateTime.Now.Date;
        shell.Controls.Add(Row(chooseProfile,editProfile,legacy,dateLabel,date),0,2);
        profileInfo.AutoSize=true;profileInfo.AutoEllipsis=true;profileInfo.Dock=DockStyle.Fill;shell.Controls.Add(profileInfo,0,3);
        required.Multiline=true;required.ScrollBars=ScrollBars.Vertical;required.Dock=DockStyle.Fill;required.Text="report.csv";required.AccessibleName="Required basenames";
        var box=new TableLayoutPanel{Dock=DockStyle.Fill,RowCount=2,ColumnCount=1};box.RowStyles.Add(new RowStyle(SizeType.Absolute,24));box.RowStyles.Add(new RowStyle(SizeType.Percent,100));requiredLabel.AutoSize=true;box.Controls.Add(requiredLabel,0,0);box.Controls.Add(required,0,1);shell.Controls.Add(box,0,4);
        role.Width=80;role.AccessibleName="Supplier role ID";mapLabel.AutoSize=true;
        shell.Controls.Add(Row(pick,clear,mapLabel,role,map,unmap),0,5);
        archives.Dock=DockStyle.Fill;archives.HorizontalScrollbar=true;archives.AllowDrop=true;archives.SelectionMode=SelectionMode.One;archives.AccessibleName="Selected archives";shell.Controls.Add(archives,0,6);
        previousInfo.AutoSize=true;
        shell.Controls.Add(Row(preview,cancel,previousButton,clearHistory,previousInfo),0,7);
        matrix.View=View.Details;matrix.FullRowSelect=true;matrix.GridLines=true;matrix.Dock=DockStyle.Fill;matrix.AccessibleName="Preview results";
        matrix.Columns.Add("",290);matrix.Columns.Add("",145);matrix.Columns.Add("",400);shell.Controls.Add(matrix,0,8);
        status.Dock=DockStyle.Fill;status.AutoEllipsis=true;status.AccessibleName="Workflow status";shell.Controls.Add(status,0,9);
        shell.Controls.Add(Row(receive,verify,summary),0,10);
        pick.Click+=(s,e)=>{using(var d=new OpenFileDialog{Filter="ZIP archives (*.zip)|*.zip",Multiselect=true}){if(d.ShowDialog(this)==DialogResult.OK)AddFiles(d.FileNames);}};
        archives.DragEnter+=(s,e)=>{if(!busy&&e.Data.GetDataPresent(DataFormats.FileDrop))e.Effect=DragDropEffects.Copy;};
        archives.DragDrop+=(s,e)=>{if(!busy&&e.Data.GetDataPresent(DataFormats.FileDrop))AddFiles((string[])e.Data.GetData(DataFormats.FileDrop));};
        clear.Click+=(s,e)=>{archives.Items.Clear();mapping.Clear();InvalidatePreview();};
        archives.KeyDown+=(s,e)=>{if(e.KeyCode==Keys.Delete&&!busy&&archives.SelectedItem!=null){var v=(ArchiveEntry)archives.SelectedItem;mapping.Remove(v.Path);archives.Items.Remove(v);InvalidatePreview();e.Handled=true;}};
        map.Click+=(s,e)=>{var p=archives.SelectedItem as ArchiveEntry;if(p==null||String.IsNullOrWhiteSpace(role.Text)){status.Text=T("Select a ZIP and enter a role ID.","請選擇 ZIP 並輸入來源 ID。");return;}mapping[p.Path]=role.Text.Trim();RefreshEntry(p);InvalidatePreview();};
        unmap.Click+=(s,e)=>{var p=archives.SelectedItem as ArchiveEntry;if(p!=null){mapping.Remove(p.Path);RefreshEntry(p);InvalidatePreview();}};
        chooseProfile.Click+=(s,e)=>{using(var d=new OpenFileDialog{Filter="Profile JSON (*.json)|*.json"}){if(d.ShowDialog(this)==DialogResult.OK)SetProfile(d.FileName);}};
        editProfile.Click+=(s,e)=>EditProfile();
        legacy.Click+=(s,e)=>SetProfile(null);
        previousButton.Click+=(s,e)=>{using(var d=new OpenFileDialog{Filter="Receipt JSON (receipt.json)|receipt.json",FileName="receipt.json"}){if(d.ShowDialog(this)==DialogResult.OK){prior=d.FileName;InvalidatePreview();RefreshMode();}}};
        clearHistory.Click+=(s,e)=>{prior=null;InvalidatePreview();RefreshMode();};
        required.TextChanged+=(s,e)=>InvalidatePreview();
        date.ValueChanged+=(s,e)=>InvalidatePreview();
        language.Click+=(s,e)=>{zh=!zh;RefreshMode();InvalidatePreview();};
        preview.Click+=async(s,e)=>await Preview();
        cancel.Click+=(s,e)=>{var p=running;if(p!=null){try{if(!p.HasExited)p.Kill();}catch{}status.Text=T("Stopping… If receipt was interrupted, its private stage is not final.","正在停止… 中斷的暫存收件並非完成。");}};
        receive.Click+=async(s,e)=>{using(var d=new SaveFileDialog{Title=T("Name a NEW destination folder","輸入未存在的新資料夾名稱"),Filter="New folder|*.*",FileName="Received batch",AddExtension=false,CheckFileExists=false,OverwritePrompt=false}){
            if(d.ShowDialog(this)!=DialogResult.OK)return;
            if(File.Exists(d.FileName)||Directory.Exists(d.FileName)){MessageBox.Show(this,T("Pick a new name; nothing written.","請揀新名稱；未寫入檔案。"));return;}
            if(MessageBox.Show(this,T("Receive selected files to:\n","確認將已揀選檔案收至：\n")+d.FileName,T("Confirm receipt","確認收件"),MessageBoxButtons.OKCancel,MessageBoxIcon.Question)!=DialogResult.OK)return;
            await Receive(d.FileName);
        }};
        verify.Click+=async(s,e)=>await ReceiptAction("verify");
        summary.Click+=async(s,e)=>await ReceiptAction("summary");
        FormClosing+=(s,e)=>{if(busy){e.Cancel=true;status.Text=T("Cancel the active operation first.","請先停止現有工作。");}};
        KeyPreview=true;KeyDown+=(s,e)=>{if(e.Control&&e.KeyCode==Keys.O&&!busy){pick.PerformClick();e.SuppressKeyPress=true;}else if(e.KeyCode==Keys.F5&&preview.Enabled){preview.PerformClick();e.SuppressKeyPress=true;}else if(e.KeyCode==Keys.Escape&&cancel.Enabled){cancel.PerformClick();e.SuppressKeyPress=true;}};
        RefreshMode();SetBusy(false);
    }
    class ArchiveEntry{
        public readonly string Path;readonly Dictionary<string,string> roles;
        public ArchiveEntry(string p,Dictionary<string,string> m){Path=p;roles=m;}
        public override string ToString(){string r;return roles.TryGetValue(Path,out r)?r+"  →  "+Path:Path;}
    }
    void RefreshEntry(ArchiveEntry item){int i=archives.Items.IndexOf(item);archives.Items[i]=item;archives.SelectedIndex=i;}
    void AddFiles(IEnumerable<string> files){
        foreach(string f in files){if(!f.EndsWith(".zip",StringComparison.OrdinalIgnoreCase)||archives.Items.Cast<ArchiveEntry>().Any(x=>String.Equals(x.Path,f,StringComparison.OrdinalIgnoreCase)))continue;archives.Items.Add(new ArchiveEntry(f,mapping));}InvalidatePreview();
    }
    void SetProfile(string p){profile=p;prior=null;mapping.Clear();for(int i=0;i<archives.Items.Count;i++)archives.Items[i]=archives.Items[i];RefreshMode();InvalidatePreview();}
    void RefreshMode(){
        Text=T("ArchiveIntake • Delivery receiving desk","ArchiveIntake • 交收核對工作台");title.Text="ArchiveIntake";intro.Text=T("Preview expected suppliers and files before receiving. Offline; no sender authentication.","收件前核對預期來源及文件。本機運行；並非寄件者身分驗證。");
        language.Text=zh?"English":"繁體中文";chooseProfile.Text=T("&Open profile…","開啟清單(&O)…");editProfile.Text=T("New/edit profile…","新建／編輯清單…");legacy.Text=T("Simple checklist","簡易清單");dateLabel.Text=T("Report date","報表日期");
        requiredLabel.Text=T("Required basenames in EVERY ZIP (simple mode)","每個 ZIP 都要有嘅檔名（簡易模式）");
        profileInfo.Text=profile==null?T("Simple mode: checks supplied ZIPs only. No expected-source roster.","簡易模式：只核對已選 ZIP，不會檢查有否來源漏交。"):T("Profile: ","收件清單：")+Path.GetFileName(profile)+T("  |  exact role/date checks","  |  核對來源及日期");
        pick.Text=T("&Add ZIPs…","加入 ZIP (&A)…");clear.Text=T("Clear","清空");mapLabel.Text=T("Role ID","來源 ID");map.Text=T("Assign selected","指定來源");unmap.Text=T("Auto match","自動配對");
        previousButton.Text=T("Prior receipt…","舊收據…");clearHistory.Text=T("Clear prior","清除舊收據");previousInfo.Text=prior==null?T("Optional history","選填歷史收據"):Path.GetFileName(prior)+T(" (selected)","（已選）");
        preview.Text=T("&Preview (F5)","預覽 (&P, F5)");receive.Text=T("&Receive into new folder…","收件到新資料夾 (&R)…");cancel.Text=T("Cancel (Esc)","停止 (Esc)");verify.Text=T("Verify receipt…","核對收據…");summary.Text=T("Private summary…","私隱摘要…");
        matrix.Columns[0].Text=T("Role / file","來源／檔案");matrix.Columns[1].Text=T("Result","結果");matrix.Columns[2].Text=T("Details","詳細資料");
    }
    void EditProfile(){
        try{
            const string example="{\r\n  \"schema\": 1,\r\n  \"name\": \"Daily delivery\",\r\n  \"roles\": [\r\n    {\"id\":\"north\",\"archive\":\"north-{date}.zip\",\"files\":[{\"name\":\"report-{date}.csv\",\"header\":[\"date\",\"total\"],\"min_rows\":1}]},\r\n    {\"id\":\"south\",\"archive\":\"south-{date}.zip\",\"files\":[{\"name\":\"report-{date}.csv\"}]}\r\n  ]\r\n}\r\n";
            string txt=example;if(profile!=null){if(new FileInfo(profile).Length>262144)throw new Exception("Profile exceeds size limit.");txt=File.ReadAllText(profile,Encoding.UTF8);}
            using(var dialog=new Form{Text=T("Profile editor • save as new file","清單編輯器 • 另存新檔"),Size=new Size(720,520),StartPosition=FormStartPosition.CenterParent}){
                var area=new TextBox{Multiline=true,ScrollBars=ScrollBars.Both,WordWrap=false,Dock=DockStyle.Fill,Text=txt,Font=new Font("Consolas",10),MaxLength=262144};
                var save=new Button{Text=T("Save NEW profile…","另存清單…"),Dock=DockStyle.Bottom,Height=40};
                dialog.Controls.Add(area);dialog.Controls.Add(save);
                save.Click+=(s,e)=>{using(var d=new SaveFileDialog{Filter="JSON profile (*.json)|*.json",FileName="delivery-profile.json",OverwritePrompt=true}){if(d.ShowDialog(dialog)!=DialogResult.OK)return;
                    try{using(var f=new FileStream(d.FileName,FileMode.CreateNew,FileAccess.Write,FileShare.None)){var bytes=new UTF8Encoding(false).GetBytes(area.Text);if(bytes.Length>262144)throw new Exception("Profile too large.");f.Write(bytes,0,bytes.Length);}SetProfile(d.FileName);dialog.Close();}
                    catch(Exception ex){MessageBox.Show(dialog,T("New filename required or invalid file: ","請使用新檔名：")+ex.Message);}}};
                dialog.ShowDialog(this);
            }
        }catch(Exception e){MessageBox.Show(this,e.Message);}
    }
    void InvalidatePreview(){token=null;matrix.Items.Clear();status.Text=T("Inputs changed. Preview again before receiving.","輸入已變更，收件前請再預覽。");SetBusy(false);}
    void SetBusy(bool b){
        busy=b;pick.Enabled=clear.Enabled=chooseProfile.Enabled=editProfile.Enabled=legacy.Enabled=previousButton.Enabled=clearHistory.Enabled=language.Enabled=verify.Enabled=summary.Enabled=archives.Enabled=!b;
        required.Enabled=!b&&profile==null;date.Enabled=role.Enabled=map.Enabled=unmap.Enabled=!b&&profile!=null;previousInfo.Enabled=!b;
        preview.Enabled=!b&&(archives.Items.Count>0||profile!=null);receive.Enabled=!b&&token!=null;cancel.Enabled=b;
    }
    static string Quote(string a){var s=new StringBuilder("\"");int n=0;foreach(char c in a){if(c=='\\'){n++;continue;}if(c=='"'){s.Append('\\',2*n+1);s.Append(c);}else{s.Append('\\',n);s.Append(c);}n=0;}return s.Append('\\',2*n).Append('"').ToString();}
    class Result{public int Code;public string Out,Err;}
    Task<Result> Execute(List<string> args){
        var pi=new ProcessStartInfo{FileName=engine,Arguments=String.Join(" ",args.Select(Quote)),UseShellExecute=false,CreateNoWindow=true,RedirectStandardOutput=true,RedirectStandardError=true,StandardOutputEncoding=Encoding.UTF8,StandardErrorEncoding=Encoding.UTF8};
        return Task.Run(()=>{using(var p=Process.Start(pi)){running=p;try{var o=p.StandardOutput.ReadToEndAsync();var e=p.StandardError.ReadToEndAsync();p.WaitForExit();Task.WaitAll(o,e);return new Result{Code=p.ExitCode,Out=o.Result,Err=e.Result};}finally{running=null;}}});
    }
    Task<Result> Engine(string command,string dest){
        var args=new List<string>{command,"--json"};
        if(profile!=null){
            args.AddRange(new[]{ "--profile",profile,"--date",date.Value.ToString("yyyy-MM-dd",System.Globalization.CultureInfo.InvariantCulture)});
            foreach(ArchiveEntry p in archives.Items){string r;if(mapping.TryGetValue(p.Path,out r))args.AddRange(new[]{"--map",r,p.Path});}
        }else foreach(string r in required.Lines.Where(x=>!String.IsNullOrWhiteSpace(x)))args.AddRange(new[]{"--require",r.Trim()});
        if(prior!=null)args.AddRange(new[]{"--previous",prior});
        if(dest!=null)args.AddRange(new[]{"--out",dest,"--confirm",token});
        args.Add("--");foreach(ArchiveEntry p in archives.Items)if(profile==null||!mapping.ContainsKey(p.Path))args.Add(p.Path);
        return Execute(args);
    }
    void Add(string first,string second,string third){matrix.Items.Add(new ListViewItem(new[]{first,second,third}));}
    string Issue(string code){
        if(!zh)return code;switch(code){
            case "missing_role":return "來源漏交";case "duplicate_role":return "來源重複";case "unexpected_source":return "清單以外來源";case "ambiguous_role":return "來源不明";case "archive_name_date_mismatch":return "檔名／日期不符";case "unknown_role":return "未知來源 ID";default:return code;
        }
    }
    public async Task<bool> Preview(){
        token=null;matrix.Items.Clear();SetBusy(true);status.Text=T("Checking ZIPs. No data written.","正在核對 ZIP；不會寫入資料。");
        try{
            var r=await Engine("preview",null);if(r.Code!=0&&r.Code!=3)throw new Exception(String.IsNullOrWhiteSpace(r.Err)?T("Stopped or engine error.","已停止或引擎出錯。"):r.Err.Trim());
            var j=new JavaScriptSerializer{MaxJsonLength=32*1024*1024};var root=(Dictionary<string,object>)j.DeserializeObject(r.Out);
            foreach(Dictionary<string,object> issue in (object[])root["roster_issues"]){var who=issue.ContainsKey("role")?(string)issue["role"]:(string)issue["source_name"];Add(who,T("Blocked","不合格"),Issue((string)issue["code"]));}
            foreach(Dictionary<string,object> src in (object[])root["sources"]){
                string name=(src.ContainsKey("role")?(string)src["role"]+"  |  ":"")+(string)src["source_name"];
                if(src.ContainsKey("error")){Add(name,T("Blocked","不合格"),(string)src["error"]);continue;}
                var c=(Dictionary<string,object>)src["checklist"];
                var misses=((object[])c["missing"]).Cast<string>().Select(x=>T("Missing: ","欠交：")+x);
                var dupes=((object[])c["ambiguous"]).Cast<string>().Select(x=>T("Ambiguous: ","有重複：")+x);
                var optional=((object[])c["optional_absent"]).Cast<string>().Select(x=>T("Optional absent: ","選填未交：")+x);
                string origin=src.ContainsKey("windows_zone_id")&&src["windows_zone_id"]!=null?"  ZoneId="+src["windows_zone_id"]:String.Empty;
                Add(name,(bool)c["ready"]?T("Ready","合格"):T("Blocked","不合格"),String.Join("; ",misses.Concat(dupes).Concat(optional))+origin);
                foreach(Dictionary<string,object> member in (object[])c["members"]){
                    if((bool)member["selected"]){
                        string details=member["bytes"]+" bytes";
                        if(member.ContainsKey("validation")){var v=(Dictionary<string,object>)member["validation"];details+="  |  "+v["rows"]+T(" rows"," 行");if(v.ContainsKey("date_checked")&&(bool)v["date_checked"])details+=T(" • date matches"," • 日期相符");if((bool)v["formula_hint_not_sanitised"])details+=T("  • formula-like cells (not sanitised)","  • 疑似公式（未清理）");}
                        Add("   "+(string)member["path"],T("Selected","已選"),details);
                    }
                }
            }
            if(root.ContainsKey("comparison")){var c=(Dictionary<string,object>)root["comparison"];foreach(Dictionary<string,object> row in (object[])c["rows"]){Add((string)row["role_or_source_name"]+" / "+(string)row["logical_report"],T("History","歷史"),(string)row["state"]);}}
            token=(string)root["preview_token"];status.Text=token!=null?T("Ready. Review selected files, then confirm a new receiving folder.","已通過。核對已選檔案，再確認新資料夾。"):T("Blocked. Nothing written. Resolve the highlighted entries.","未通過；未寫入任何檔案。請處理列出的問題。");
            return token!=null;
        }catch(Exception e){status.Text=T("Preview failed: ","預覽失敗：")+e.Message;return false;}finally{SetBusy(false);}
    }
    public async Task<bool> Receive(string path){
        SetBusy(true);status.Text=T("Rechecking inputs, staging and verifying outputs…","正在重核資料、暫存及核實輸出…");
        try{var r=await Engine("receive",path);if(r.Code!=0)throw new Exception(String.IsNullOrWhiteSpace(r.Err)?T("Batch blocked/stopped; any stage is incomplete, no receipt success.","收件拒絕／已停止；暫存不是完成。"):r.Err.Trim());status.Text=T("Received and verified: ","收件及核對完成：")+path;return true;}
        catch(Exception e){status.Text=T("Receive failed: ","收件失敗：")+e.Message;return false;}finally{token=null;SetBusy(false);}
    }
    async Task ReceiptAction(string action){
        using(var d=new OpenFileDialog{Filter="Receipt JSON (receipt.json)|receipt.json",FileName="receipt.json"}){
            if(d.ShowDialog(this)!=DialogResult.OK)return;SetBusy(true);
            try{var r=await Execute(new List<string>{action,"--receipt",d.FileName});MessageBox.Show(this,r.Code==0?r.Out:r.Err,T("Receipt result","收據結果"));}
            catch(Exception e){MessageBox.Show(this,e.Message);}finally{SetBusy(false);}
        }
    }
    public void AddTestInput(string p){AddFiles(new[]{p});}
    public void SetTestProfile(string p){SetProfile(p);date.Value=new DateTime(2026,12,31);}
    public void SetTestLanguage(bool value){zh=value;RefreshMode();InvalidatePreview();}
    public string StatusText{get{return status.Text;}} public bool CanReceive{get{return receive.Enabled;}} public int ResultsCount{get{return matrix.Items.Count;}}
    public void ChangeTestRequirement(){required.Text="other.csv";}
}
static class Program
{
    [STAThread] static int Main(string[] args){
        Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
        using(var form=new Window()){
            if(args.Length==0){Application.Run(form);return 0;}
            bool legacy=args.Length==3&&args[0]=="--ui-smoke";
            bool profile=args.Length==5&&args[0]=="--ui-profile-smoke";
            bool render=args.Length>=3&&(args[0]=="--render-demo"||args[0]=="--render-profile");
            if(!legacy&&!profile&&!render)return 2;
            var context=new ApplicationContext();int result=1;EventHandler start=null;
            start=async(s,e)=>{Application.Idle-=start;try{
                if(render){form.Offscreen=true;form.ShowInTaskbar=false;form.StartPosition=FormStartPosition.Manual;form.Location=new Point(-28000,-28000);
                    if(args[0]=="--render-profile"){form.SetTestLanguage(true);form.SetTestProfile(args[1]);form.AddTestInput(args[2]);form.AddTestInput(args[3]);}
                    else form.AddTestInput(args[1]);
                    form.Show();bool ok=await form.Preview();if(ok){form.PerformLayout();using(var bm=new Bitmap(form.Width,form.Height)){form.DrawToBitmap(bm,new Rectangle(0,0,bm.Width,bm.Height));using(var stream=new FileStream(args[args.Length-1],FileMode.CreateNew,FileAccess.Write,FileShare.None)){bm.Save(stream,System.Drawing.Imaging.ImageFormat.Png);}}result=0;}
                }else if(profile){form.SetTestLanguage(true);form.SetTestProfile(args[1]);form.AddTestInput(args[2]);bool blocked=!await form.Preview()&&!form.CanReceive;form.AddTestInput(args[3]);bool ok=await form.Preview()&&form.CanReceive;result=blocked&&ok&&await form.Receive(args[4])?0:1;}
                else{form.AddTestInput(args[1]);bool valid=!form.CanReceive&&await form.Preview()&&form.CanReceive&&form.ResultsCount==2;form.ChangeTestRequirement();bool invalid=!form.CanReceive;
                    using(var again=new Window()){again.AddTestInput(args[1]);result=valid&&invalid&&await again.Preview()&&await again.Receive(args[2])?0:1;}
                }
            }catch(Exception ex){Console.Error.WriteLine(ex.ToString());result=2;}finally{context.ExitThread();}};
            Application.Idle+=start;Application.Run(context);return result;
        }
    }
}
