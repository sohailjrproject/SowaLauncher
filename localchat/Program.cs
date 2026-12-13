using System;using System.Collections.Generic;using System.Diagnostics;using System.Drawing;using System.IO;using System.Net.Http;using System.Text;using System.Text.RegularExpressions;using System.Threading.Tasks;using System.Windows.Forms;
namespace LocalChat{
static class Program{[STAThread]static void Main(){Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);Application.Run(new MainForm());}}
class MainForm:Form{
 RichTextBox chat;TextBox input,endpoint,project;ComboBox models;Button send,refresh;Label status;CheckBox agentMode;Panel guide;
 List<string[]> history=new List<string[]>();static readonly HttpClient http=new HttpClient{Timeout=TimeSpan.FromMinutes(15)};
 string settingsPath=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),"LocalChat","settings.txt");
 public MainForm(){Text="LocalChat — local coding agent";Size=new Size(1040,740);MinimumSize=new Size(760,540);StartPosition=FormStartPosition.CenterScreen;BackColor=Color.FromArgb(10,10,10);ForeColor=Color.White;Font=new Font("Segoe UI",11f);
  var title=new Label{Text="⌁ LocalChat",Font=new Font("Consolas",20f,FontStyle.Bold),Location=new Point(24,14),Size=new Size(260,36)};Controls.Add(title);
  status=new Label{Text="OpenCode-style agent, but 100% local models. It can read/edit files and run commands in your project — with your permission.",ForeColor=Color.FromArgb(170,170,170),Location=new Point(26,52),Size=new Size(900,24)};Controls.Add(status);
  endpoint=new TextBox{Text=LoadSetting(0,"http://localhost:11434"),Location=new Point(24,84),Size=new Size(250,30),BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,BorderStyle=BorderStyle.FixedSingle};Controls.Add(endpoint);
  models=new ComboBox{Location=new Point(284,84),Size=new Size(240,30),BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,FlatStyle=FlatStyle.Flat,DropDownStyle=ComboBoxStyle.DropDownList};Controls.Add(models);
  refresh=Btn("↻ Models",534,82,105);refresh.Click+=async(s,e)=>await LoadModels();
  agentMode=new CheckBox{Text="Agent mode (tools)",Checked=true,Location=new Point(652,86),Size=new Size(180,26),ForeColor=Color.White};Controls.Add(agentMode);
  project=new TextBox{Text=LoadSetting(1,Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments)),Location=new Point(24,122),Size=new Size(760,30),BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,BorderStyle=BorderStyle.FixedSingle};Controls.Add(project);
  var browse=Btn("Project folder…",794,120,160);browse.Click+=(s,e)=>{using(var d=new FolderBrowserDialog()){d.SelectedPath=project.Text;if(d.ShowDialog()==DialogResult.OK){project.Text=d.SelectedPath;SaveSettings();}}};
  chat=new RichTextBox{Location=new Point(24,164),Size=new Size(976,420),Anchor=AnchorStyles.Top|AnchorStyles.Bottom|AnchorStyles.Left|AnchorStyles.Right,BackColor=Color.FromArgb(16,16,16),ForeColor=Color.FromArgb(225,225,225),BorderStyle=BorderStyle.None,ReadOnly=true,Font=new Font("Consolas",11f)};Controls.Add(chat);
  input=new TextBox{Location=new Point(24,600),Size=new Size(850,56),Anchor=AnchorStyles.Bottom|AnchorStyles.Left|AnchorStyles.Right,Multiline=true,BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,BorderStyle=BorderStyle.FixedSingle,Font=new Font("Consolas",12f)};Controls.Add(input);
  input.KeyDown+=(s,e)=>{if(e.KeyCode==Keys.Enter&&!e.Shift){e.SuppressKeyPress=true;Send();}};
  send=Btn("Run ⏎",884,600,116);send.Anchor=AnchorStyles.Bottom|AnchorStyles.Right;send.Height=56;send.BackColor=Color.FromArgb(230,120,94);send.Click+=(s,e)=>Send();
  Line("LocalChat","Local coding agent ready.\n• Pick a model (tool-capable ones work best: qwen2.5-coder, llama3.1, mistral-nemo)\n• Choose your project folder\n• Ask things like: \"explain this project\", \"fix the bug in Program.cs\", \"add a dark mode toggle\"\n• Agent mode lets it read/write files and run commands — it asks before anything that changes files or runs.\n• Commands: /clear  /models  /help");
  guide=new Panel{Location=new Point(190,150),Size=new Size(640,430),BackColor=Color.FromArgb(24,24,24),BorderStyle=BorderStyle.FixedSingle};
  var gt=new Label{Text="Add a local model — 2 minutes",Font=new Font("Segoe UI",18f,FontStyle.Bold),ForeColor=Color.White,Location=new Point(24,18),Size=new Size(580,34)};guide.Controls.Add(gt);
  var gb=new Label{Text="LocalChat runs AI models on YOUR PC. Here's how to put one in:\n\n1. Install Ollama (free) from ollama.com — or LM Studio.\n\n2. Open Terminal / PowerShell and download a model:\n      ollama pull qwen2.5-coder      (best for coding/agent)\n      ollama pull llama3.2              (small + fast chat)\n\n3. Make sure Ollama is running (it usually starts by itself;\n    if not, run:  ollama serve)\n\n4. Come back here and tap \u201cTest connection\u201d below.\n    Your models will appear in the dropdown at the top.\n\nLM Studio instead? Start its local server and change the\naddress at the top to http://localhost:1234",Font=new Font("Consolas",11f),ForeColor=Color.FromArgb(220,220,220),Location=new Point(24,62),Size=new Size(592,280)};guide.Controls.Add(gb);
  var copyBtn=new Button{Text="Copy: ollama pull qwen2.5-coder",Location=new Point(24,352),Size=new Size(280,40),BackColor=Color.FromArgb(38,38,38),ForeColor=Color.White,FlatStyle=FlatStyle.Flat,Font=new Font("Segoe UI",11f,FontStyle.Bold)};copyBtn.FlatAppearance.BorderSize=0;
  copyBtn.Click+=(s2,e2)=>{Clipboard.SetText("ollama pull qwen2.5-coder");copyBtn.Text="Copied \u2713 paste in terminal";};guide.Controls.Add(copyBtn);
  var testBtn=new Button{Text="Test connection",Location=new Point(316,352),Size=new Size(160,40),BackColor=Color.FromArgb(230,120,94),ForeColor=Color.White,FlatStyle=FlatStyle.Flat,Font=new Font("Segoe UI",11f,FontStyle.Bold)};testBtn.FlatAppearance.BorderSize=0;
  testBtn.Click+=async(s2,e2)=>{await LoadModels();if(models.Items.Count>0)guide.Visible=false;else MessageBox.Show(this,"No model found yet at "+Base+"\n\nCheck: Ollama installed? Model downloaded (ollama pull ...)? Ollama running?","LocalChat setup");};guide.Controls.Add(testBtn);
  var closeBtn=new Button{Text="Close",Location=new Point(488,352),Size=new Size(110,40),BackColor=Color.FromArgb(38,38,38),ForeColor=Color.White,FlatStyle=FlatStyle.Flat,Font=new Font("Segoe UI",11f,FontStyle.Bold)};closeBtn.FlatAppearance.BorderSize=0;
  closeBtn.Click+=(s2,e2)=>guide.Visible=false;guide.Controls.Add(closeBtn);
  Controls.Add(guide);guide.BringToFront();
  var helpBtn=Btn("? Setup",846,82,90);helpBtn.Click+=(s,e)=>{guide.Visible=true;guide.BringToFront();};
  Shown+=async(s,e)=>{await LoadModels();guide.Visible=models.Items.Count==0;if(guide.Visible)guide.BringToFront();};
 }
 Button Btn(string t,int x,int y,int w){var b=new Button{Text=t,Location=new Point(x,y),Size=new Size(w,34),BackColor=Color.FromArgb(38,38,38),ForeColor=Color.White,FlatStyle=FlatStyle.Flat,Font=new Font("Segoe UI",11f,FontStyle.Bold)};b.FlatAppearance.BorderSize=0;Controls.Add(b);return b;}
 string LoadSetting(int i,string def){try{if(File.Exists(settingsPath)){var l=File.ReadAllLines(settingsPath);if(l.Length>i&&l[i].Trim().Length>0)return l[i].Trim();}}catch{}return def;}
 void SaveSettings(){try{Directory.CreateDirectory(Path.GetDirectoryName(settingsPath));File.WriteAllLines(settingsPath,new[]{endpoint.Text.Trim(),project.Text.Trim()});}catch{}}
 string Base{get{return endpoint.Text.Trim().TrimEnd('/');}}
 void Line(string who,string text){chat.SelectionStart=chat.TextLength;chat.SelectionColor=who=="You"?Color.FromArgb(230,120,94):who=="tool"?Color.FromArgb(255,200,90):Color.FromArgb(140,200,255);chat.SelectionFont=new Font("Consolas",11f,FontStyle.Bold);chat.AppendText(who+" › ");chat.SelectionColor=Color.FromArgb(225,225,225);chat.SelectionFont=new Font("Consolas",11f);chat.AppendText(text+"\n\n");chat.ScrollToCaret();}
 async Task LoadModels(){SaveSettings();status.Text="Looking for models at "+Base+" …";
  try{string json=await http.GetStringAsync(Base+"/api/tags");models.Items.Clear();
   foreach(Match m in Regex.Matches(json,"\"name\"\\s*:\\s*\"([^\"]+)\""))models.Items.Add(m.Groups[1].Value);
   if(models.Items.Count>0){models.SelectedIndex=0;status.Text=models.Items.Count+" local model(s). Agent mode: "+(agentMode.Checked?"on":"off")+". Project: "+project.Text;}
   else status.Text="No models yet — run: ollama pull qwen2.5-coder";
  }catch{status.Text="Can't reach "+Base+" — start Ollama (ollama serve) or LM Studio server.";}}
 static string Esc(string s){return s.Replace("\\","\\\\").Replace("\"","\\\"").Replace("\r","").Replace("\n","\\n").Replace("\t","\\t");}
 static string Unesc(string s){return Regex.Replace(s,"\\\\(u[0-9a-fA-F]{4}|.)",m=>{string v=m.Groups[1].Value;if(v.StartsWith("u"))return ((char)Convert.ToInt32(v.Substring(1),16)).ToString();return v=="n"?"\n":v=="t"?"\t":v=="r"?"":v;});}
 static string Field(string json,string name){var m=Regex.Match(json,"\""+name+"\"\\s*:\\s*\"((?:\\\\.|[^\"\\\\])*)\"");return m.Success?Unesc(m.Groups[1].Value):"";}
 string ToolsJson(){return ",\"tools\":["+
  "{\"type\":\"function\",\"function\":{\"name\":\"list_files\",\"description\":\"List files in project\",\"parameters\":{\"type\":\"object\",\"properties\":{\"path\":{\"type\":\"string\"}}}}},"+
  "{\"type\":\"function\",\"function\":{\"name\":\"read_file\",\"description\":\"Read a file\",\"parameters\":{\"type\":\"object\",\"properties\":{\"path\":{\"type\":\"string\"}},\"required\":[\"path\"]}}},"+
  "{\"type\":\"function\",\"function\":{\"name\":\"write_file\",\"description\":\"Create/overwrite a file\",\"parameters\":{\"type\":\"object\",\"properties\":{\"path\":{\"type\":\"string\"},\"content\":{\"type\":\"string\"}},\"required\":[\"path\",\"content\"]}}},"+
  "{\"type\":\"function\",\"function\":{\"name\":\"search_files\",\"description\":\"Search text in project files\",\"parameters\":{\"type\":\"object\",\"properties\":{\"query\":{\"type\":\"string\"}},\"required\":[\"query\"]}}},"+
  "{\"type\":\"function\",\"function\":{\"name\":\"run_command\",\"description\":\"Run a shell command in project\",\"parameters\":{\"type\":\"object\",\"properties\":{\"command\":{\"type\":\"string\"}},\"required\":[\"command\"]}}}]";}
 string SafePath(string p){string full=Path.GetFullPath(Path.IsPathRooted(p)?p:Path.Combine(project.Text,p));string root=Path.GetFullPath(project.Text);if(!full.StartsWith(root,StringComparison.OrdinalIgnoreCase))throw new Exception("Path outside project folder blocked: "+p);return full;}
 bool Confirm(string what){return MessageBox.Show(this,"LocalChat wants to:\n\n"+what+"\n\nAllow?","Permission",MessageBoxButtons.YesNo,MessageBoxIcon.Question)==DialogResult.Yes;}
 string RunTool(string name,string args){
  try{
   if(name=="list_files"){string p=Field(args,"path");string dir=SafePath(string.IsNullOrEmpty(p)?".":p);var sb=new StringBuilder();
    foreach(var f in Directory.EnumerateFileSystemEntries(dir))sb.AppendLine(Path.GetFileName(f)+(Directory.Exists(f)?"/":""));return sb.ToString();}
   if(name=="read_file"){string f=SafePath(Field(args,"path"));string t=File.ReadAllText(f);return t.Length>12000?t.Substring(0,12000)+"\n…[truncated]":t;}
   if(name=="write_file"){string f=SafePath(Field(args,"path"));string c=Field(args,"content");
    if(!Confirm("Write file:\n"+f+"\n\n"+(c.Length>600?c.Substring(0,600)+"…":c)))return "User denied write.";
    Directory.CreateDirectory(Path.GetDirectoryName(f));File.WriteAllText(f,c);return "Wrote "+f+" ("+c.Length+" chars)";}
   if(name=="search_files"){string q=Field(args,"query");var sb=new StringBuilder();int n=0;
    foreach(var f in Directory.EnumerateFiles(project.Text,"*",SearchOption.AllDirectories)){if(n>=40)break;try{var lines=File.ReadAllLines(f);for(int i=0;i<lines.Length;i++)if(lines[i].IndexOf(q,StringComparison.OrdinalIgnoreCase)>=0){sb.AppendLine(Path.GetFileName(f)+":"+(i+1)+": "+lines[i].Trim());if(++n>=40)break;}}catch{}}
    return n==0?"No matches.":sb.ToString();}
   if(name=="run_command"){string cmd=Field(args,"command");
    if(!Confirm("Run command in "+project.Text+":\n\n"+cmd))return "User denied command.";
    var psi=new ProcessStartInfo("cmd.exe","/c "+cmd){WorkingDirectory=project.Text,RedirectStandardOutput=true,RedirectStandardError=true,UseShellExecute=false,CreateNoWindow=true};
    using(var pr=Process.Start(psi)){string o=pr.StandardOutput.ReadToEnd()+pr.StandardError.ReadToEnd();pr.WaitForExit(120000);return o.Length>8000?o.Substring(0,8000)+"\n…[truncated]":o;}}
   return "Unknown tool "+name;
  }catch(Exception ex){return "Error: "+ex.Message;}}
 async void Send(){string text=input.Text.Trim();if(text.Length==0)return;input.Clear();
  if(text=="/clear"){history.Clear();chat.Clear();Line("LocalChat","Cleared.");return;}
  if(text=="/models"){await LoadModels();return;}
  if(text=="/help"){Line("LocalChat","/clear new session · /models refresh · Agent mode = file/command tools with permission prompts.");return;}
  if(models.SelectedItem==null){Line("LocalChat","Pick a model first (↻ Models). Download one: ollama pull qwen2.5-coder");return;}
  SaveSettings();Line("You",text);history.Add(new[]{"user",text});
  send.Enabled=false;send.Text="Working…";string model=models.SelectedItem.ToString();
  try{
   for(int step=0;step<12;step++){
    var sb=new StringBuilder();sb.Append("{\"model\":\""+Esc(model)+"\",\"stream\":false,\"messages\":[");
    sb.Append("{\"role\":\"system\",\"content\":\""+Esc("You are LocalChat, a local coding agent like OpenCode. Project folder: "+project.Text+". Use tools to inspect before editing. Be concise. Explain changes after making them.")+"\"}");
    foreach(var h in history)sb.Append(",{\"role\":\""+h[0]+"\",\"content\":\""+Esc(h[1])+"\"}");
    sb.Append("]");if(agentMode.Checked)sb.Append(ToolsJson());sb.Append("}");
    string resp;
    using(var req=new HttpRequestMessage(HttpMethod.Post,Base+"/api/chat")){req.Content=new StringContent(sb.ToString(),Encoding.UTF8,"application/json");
     using(var r=await http.SendAsync(req)){resp=await r.Content.ReadAsStringAsync();if(!r.IsSuccessStatusCode)throw new Exception(resp);}}
    var toolMatch=Regex.Match(resp,"\"tool_calls\"\\s*:\\s*\\[\\s*\\{.*?\"name\"\\s*:\\s*\"([^\"]+)\".*?\"arguments\"\\s*:\\s*(\\{.*?\\})\\s*\\}",RegexOptions.Singleline);
    string content=Field(resp.Substring(resp.IndexOf("\"message\"")>=0?resp.IndexOf("\"message\""):0),"content");
    if(agentMode.Checked&&toolMatch.Success){
     string tool=toolMatch.Groups[1].Value,args=toolMatch.Groups[2].Value;
     if(content.Trim().Length>0)Line(model,content);
     Line("tool",tool+" "+(args.Length>300?args.Substring(0,300)+"…":args));
     string result=RunTool(tool,args);
     Line("tool","→ "+(result.Length>500?result.Substring(0,500)+"…":result));
     history.Add(new[]{"assistant","Called tool "+tool+" with "+args});
     history.Add(new[]{"user","Tool result from "+tool+":\n"+result});
     continue;
    }
    Line(model,string.IsNullOrWhiteSpace(content)?"(empty reply — try a tool-capable model like qwen2.5-coder)":content);
    history.Add(new[]{"assistant",content});break;
   }
  }catch(Exception ex){Line("LocalChat","⚠ "+ex.Message+"\nIs Ollama running? Try: ollama serve");}
  send.Enabled=true;send.Text="Run ⏎";input.Focus();}
}}
