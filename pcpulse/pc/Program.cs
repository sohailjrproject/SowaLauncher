using System;using System.Collections.Generic;using System.Diagnostics;using System.Drawing;using System.IO;using System.Linq;using System.Management;using System.Runtime.InteropServices;using System.Threading.Tasks;using System.Windows.Forms;using Microsoft.Win32;
namespace PCPulse{
static class Program{[STAThread]static void Main(){Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);Application.Run(new MainForm());}}
class MainForm:Form{
 Label score,details;Button scan,clean,startupBtn;ListBox issues;
 [DllImport("kernel32.dll")]static extern bool GlobalMemoryStatusEx(ref MEMORYSTATUSEX lpBuffer);
 [StructLayout(LayoutKind.Sequential)]struct MEMORYSTATUSEX{public uint dwLength;public uint dwMemoryLoad;public ulong ullTotalPhys;public ulong ullAvailPhys;public ulong ullTotalPageFile;public ulong ullAvailPageFile;public ulong ullTotalVirtual;public ulong ullAvailVirtual;public ulong ullAvailExtendedVirtual;}
 public MainForm(){Text="PC Pulse";Size=new Size(760,560);StartPosition=FormStartPosition.CenterScreen;BackColor=Color.FromArgb(12,12,12);ForeColor=Color.White;Font=new Font("Segoe UI",11f);
  var title=new Label{Text="PC Pulse",Font=new Font("Segoe UI",26f,FontStyle.Bold),Location=new Point(28,20),Size=new Size(400,44)};Controls.Add(title);
  var sub=new Label{Text="Why is my PC slow or full? One scan, plain answers, safe fixes.",ForeColor=Color.FromArgb(170,170,170),Location=new Point(30,68),Size=new Size(640,26)};Controls.Add(sub);
  score=new Label{Text="—",Font=new Font("Segoe UI",44f,FontStyle.Bold),ForeColor=Color.FromArgb(230,120,94),Location=new Point(28,104),Size=new Size(180,70)};Controls.Add(score);
  details=new Label{Text="Tap Scan my PC.",ForeColor=Color.FromArgb(200,200,200),Location=new Point(220,112),Size=new Size(480,64)};Controls.Add(details);
  scan=Btn("Scan my PC",28,190,180);scan.Click+=async(s,e)=>await Scan();
  clean=Btn("Clean temp files",220,190,190);clean.Click+=(s,e)=>CleanTemp();
  startupBtn=Btn("Startup apps",422,190,170);startupBtn.Click+=(s,e)=>ShowStartup();
  issues=new ListBox{Location=new Point(28,252),Size=new Size(680,240),BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,BorderStyle=BorderStyle.None,Font=new Font("Segoe UI",11f)};Controls.Add(issues);
 }
 Button Btn(string t,int x,int y,int w){var b=new Button{Text=t,Location=new Point(x,y),Size=new Size(w,44),BackColor=Color.FromArgb(38,38,38),ForeColor=Color.White,FlatStyle=FlatStyle.Flat};b.FlatAppearance.BorderSize=0;Controls.Add(b);return b;}
 static string GB(long b){return (b/1073741824.0).ToString("0.0")+" GB";}
 static long DirSize(string p){try{return Directory.EnumerateFiles(p,"*",SearchOption.AllDirectories).Sum(f=>{try{return new FileInfo(f).Length;}catch{return 0;}});}catch{return 0;}}
 async Task Scan(){scan.Enabled=false;scan.Text="Scanning…";issues.Items.Clear();
  var r=await Task.Run(()=>{var list=new List<string>();int pts=100;
   var drive=new DriveInfo(Path.GetPathRoot(Environment.SystemDirectory));double freePct=100.0*drive.AvailableFreeSpace/drive.TotalSize;
   list.Add("Drive "+drive.Name+"  "+GB(drive.AvailableFreeSpace)+" free of "+GB(drive.TotalSize)+" ("+freePct.ToString("0")+"%)");
   if(freePct<10){pts-=30;list.Add("⚠ Drive almost full — Windows and games slow down hard under 10% free.");}else if(freePct<20){pts-=12;list.Add("Drive getting full — aim for 20%+ free.");}
   var mem=new MEMORYSTATUSEX{dwLength=(uint)Marshal.SizeOf(typeof(MEMORYSTATUSEX))};GlobalMemoryStatusEx(ref mem);
   list.Add("RAM  "+(mem.ullTotalPhys/1073741824.0).ToString("0")+" GB total, "+mem.dwMemoryLoad+"% in use");
   if(mem.dwMemoryLoad>85){pts-=20;list.Add("⚠ RAM nearly full — close browsers/games or add RAM.");}
   string temp=Path.GetTempPath();long ts=DirSize(temp);list.Add("Temp files  "+GB(ts));
   if(ts>2L*1073741824){pts-=10;list.Add("Temp folder is bloated — Clean temp files can reclaim "+GB(ts)+".");}
   foreach(var name in new[]{"Downloads","Desktop","Documents"}){string p=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile),name);long s=DirSize(p);list.Add(name+"  "+GB(s));if(s>20L*1073741824){pts-=8;list.Add(name+" is huge ("+GB(s)+") — old installers/videos usually hide there.");}}
   int startups=0;using(var k=Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run")){if(k!=null)startups+=k.GetValueNames().Length;}
   using(var k=Registry.LocalMachine.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run")){if(k!=null)startups+=k.GetValueNames().Length;}
   list.Add("Startup apps  "+startups);if(startups>12){pts-=12;list.Add("⚠ "+startups+" apps launch at boot — that is slow startups. Tap Startup apps.");}
   try{using(var s=new ManagementObjectSearcher("SELECT Name,NumberOfCores FROM Win32_Processor"))foreach(ManagementObject o in s.Get())list.Add("CPU  "+o["Name"]);}catch{}
   return Tuple.Create(Math.Max(5,pts),list);});
  score.Text=r.Item1.ToString();details.Text=r.Item1>=85?"Your PC is healthy.":r.Item1>=65?"A few things are slowing you down.":"Your PC needs attention — start with the ⚠ items.";
  foreach(var i in r.Item2)issues.Items.Add(i);scan.Enabled=true;scan.Text="Scan again";}
 void CleanTemp(){long freed=0;string temp=Path.GetTempPath();
  foreach(var f in Directory.EnumerateFiles(temp,"*",SearchOption.AllDirectories)){try{long l=new FileInfo(f).Length;File.Delete(f);freed+=l;}catch{}}
  MessageBox.Show(this,"Cleaned "+GB(freed)+" of temp files.","PC Pulse");Scan();}
 void ShowStartup(){var names=new List<string>();
  foreach(var hive in new[]{Registry.CurrentUser,Registry.LocalMachine})using(var k=hive.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Run")){if(k!=null)names.AddRange(k.GetValueNames());}
  MessageBox.Show(this,names.Count==0?"No startup apps found.":string.Join("\n",names.Distinct())+"\n\nDisable ones you don't need in Task Manager → Startup apps.","Startup apps ("+names.Count+")");}
}}
