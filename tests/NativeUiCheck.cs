// Optional interactive Windows smoke: only sends keys to the process we launch.
using System;using System.Diagnostics;using System.IO;using System.Linq;using System.Runtime.InteropServices;using System.Threading;using System.Threading.Tasks;using System.Windows.Automation;using System.Windows.Forms;
class NativeUiCheck{
 [DllImport("user32.dll")]static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")]static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern int GetClassName(IntPtr h,System.Text.StringBuilder b,int n);
 [DllImport("user32.dll")]static extern IntPtr GetDlgItem(IntPtr h,int id);
 [DllImport("user32.dll")]static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll")]static extern uint GetDpiForWindow(IntPtr h);
 static int pid;static IntPtr main;
 static bool Owns(IntPtr h){uint p;GetWindowThreadProcessId(h,out p);return h!=IntPtr.Zero&&p==pid;}
 static void Check(bool b,string why){if(!b)throw new Exception(why);}
 static void Wait(Func<bool> test,string what,int ms=10000){var deadline=Stopwatch.StartNew();while(deadline.ElapsedMilliseconds<ms){try{if(test())return;}catch(ElementNotAvailableException){}Thread.Sleep(50);}throw new Exception("Timed out: "+what);}
 static AutomationElement Button(string name){return AutomationElement.FromHandle(main).FindAll(TreeScope.Descendants,new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Button)).Cast<AutomationElement>().FirstOrDefault(x=>x.Current.Name.Replace("&","").Trim().StartsWith(name,StringComparison.OrdinalIgnoreCase));}
 static void Invoke(string name){var b=Button(name);Check(b!=null&&b.Current.IsEnabled,"enabled button "+name);Task.Run(()=>((InvokePattern)b.GetCurrentPattern(InvokePattern.Pattern)).Invoke());}
 static void FocusOwn(IntPtr h){Check(Owns(h),"target ownership");if(GetForegroundWindow()!=h)SetForegroundWindow(h);Wait(()=>GetForegroundWindow()==h&&Owns(h),"owned foreground",2500);}
 static void KeysTo(IntPtr h,string keys){FocusOwn(h);Check(Owns(GetForegroundWindow()),"keyboard target ownership changed");SendKeys.SendWait(keys);}
 static IntPtr Dialog(){IntPtr h=IntPtr.Zero;Wait(()=>{var w=GetForegroundWindow();if(!Owns(w)||w==main)return false;var cls=new System.Text.StringBuilder(80);GetClassName(w,cls,cls.Capacity);if(cls.ToString()!="#32770")return false;h=w;return true;},"native dialog");return h;}
 static string Escape(string s){var b=new System.Text.StringBuilder();foreach(char c in s){if("+^%~(){}[]".IndexOf(c)>=0)b.Append("{").Append(c).Append("}");else b.Append(c);}return b.ToString();}
 static void FilePath(string path){
   IntPtr dialog=Dialog();var root=AutomationElement.FromHandle(dialog);
   var fields=root.FindAll(TreeScope.Descendants,new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Edit));
   AutomationElement edit=fields.Cast<AutomationElement>().FirstOrDefault(x=>x.Current.AutomationId=="1148");
   if(edit==null){var combo=root.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.AutomationIdProperty,"1148"));if(combo!=null)edit=combo.Current.ControlType==ControlType.Edit?combo:combo.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Edit));}
   object value;
   if(edit!=null&&edit.TryGetCurrentPattern(ValuePattern.Pattern,out value)){((ValuePattern)value).SetValue(path);edit.SetFocus();KeysTo(dialog,"{ENTER}");}
   else{KeysTo(dialog,"%n");KeysTo(dialog,"^a");KeysTo(dialog,Escape(path));KeysTo(dialog,"{ENTER}");}
   Wait(()=>GetForegroundWindow()!=dialog,"file dialog closed");
 }
 static void Confirm(int id){IntPtr dlg=Dialog();IntPtr b=GetDlgItem(dlg,id);Check(b!=IntPtr.Zero&&Owns(b),"confirmation button");Check(PostMessage(b,0x00f5,IntPtr.Zero,IntPtr.Zero),"confirm button invoked");Wait(()=>GetForegroundWindow()!=dlg,"confirmation closed");}
 [STAThread]static int Main(string[] args){
   if(args.Length!=4){Console.Error.WriteLine("usage: NativeUiCheck.exe APP.exe ZIP NEW-DESTINATION tag|stable");return 2;}
   string app=Path.GetFullPath(args[0]),zip=Path.GetFullPath(args[1]),dest=Path.GetFullPath(args[2]);
   Check(File.Exists(app)&&File.Exists(zip)&&!Directory.Exists(dest)&&!File.Exists(dest),"owned fixture paths");
   bool stable=args[3]=="stable";Process p=null;
   try{
    p=Process.Start(new ProcessStartInfo{FileName=app,UseShellExecute=false,WorkingDirectory=Path.GetDirectoryName(app)});
    pid=p.Id;Wait(()=>{p.Refresh();main=p.MainWindowHandle;return main!=IntPtr.Zero&&Owns(main);},"owned main window");
    FocusOwn(main);uint dpi=GetDpiForWindow(main);
    if(stable){Invoke("Dark mode");Wait(()=>Button("Light mode")!=null,"dark theme");Invoke("Light mode");Wait(()=>Button("Dark mode")!=null,"light theme");}
    KeysTo(main,"^o");FilePath(zip);KeysTo(main,"{F5}");
    Wait(()=>{var b=Button("Receive into new folder");return b!=null&&b.Current.IsEnabled;},"keyboard preview and ready state");
    if(stable){Invoke("Receive into new folder");FilePath(dest);Confirm(7);Wait(()=>{var b=Button("Receive into new folder");return b!=null&&b.Current.IsEnabled;},"declined acknowledgement");Check(!Directory.Exists(dest),"declining trust created a destination");}
    Invoke("Receive into new folder");FilePath(dest);Confirm(stable?6:1);
    Wait(()=>File.Exists(Path.Combine(dest,"receipt.json")),"published receipt");
    Check(File.ReadAllText(Path.Combine(dest,"source-001","report.csv"))=="day,total\nMon,91\n","actual output bytes");
    Check(!File.Exists(Path.Combine(dest,"INCOMPLETE")),"no incomplete marker");
    Console.WriteLine("Real native ZIP picker, CTRL+O, F5 preview, destination picker and "+(stable?"private-parent Yes/No confirmation + dark/light theme":"confirmation")+" passed at desktop DPI "+dpi+".");
    return 0;
   }catch(Exception e){Console.Error.WriteLine(e.Message);return 1;}
   finally{if(p!=null){try{if(!p.HasExited){p.CloseMainWindow();if(!p.WaitForExit(5000))p.Kill();}}catch{}p.Dispose();}}
 }
}
