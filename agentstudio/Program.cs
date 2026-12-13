using System;using System.Diagnostics;using System.Collections.Generic;using System.Drawing;using System.IO;using System.Net.Http;using System.Text;using System.Text.RegularExpressions;using System.Threading.Tasks;using System.Windows.Forms;
namespace AgentStudio{
static class Program{[STAThread]static void Main(){Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);Application.Run(new MainForm());}}
class Agent{public string Name="My Agent";public string Emoji="🤖";public string Model="";public string Prompt="You are a helpful assistant.";public double Temp=0.7;}
class MainForm:Form{
 ListBox agentList;TextBox projectBox;CheckBox toolsBox;RichTextBox chat;TextBox input,endpoint,nameBox,emojiBox,promptBox;ComboBox models;TrackBar tempBar;Label status,tempLabel;Button send;
 List<Agent> agents=new List<Agent>();List<string[]> history=new List<string[]>();
 static readonly HttpClient http=new HttpClient{Timeout=TimeSpan.FromMinutes(15)};
 string dir=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),"AgentStudio");
 string file{get{return Path.Combine(dir,"agents.txt");}}
 Agent Current{get{int i=agentList.SelectedIndex;return i>=0&&i<agents.Count?agents[i]:null;}}
 public MainForm(){Text="Agent Studio — build your own AI agent";Size=new Size(1100,740);MinimumSize=new Size(860,560);StartPosition=FormStartPosition.CenterScreen;BackColor=Color.FromArgb(12,12,12);ForeColor=Color.White;Font=new Font("Segoe UI",11f);
  var title=new Label{Text="Agent Studio",Font=new Font("Segoe UI",22f,FontStyle.Bold),Location=new Point(24,14),Size=new Size(300,38)};Controls.Add(title);
  status=new Label{Text="Create your own agent, give it a personality, chat with it — powered by your local model.",ForeColor=Color.FromArgb(170,170,170),Location=new Point(26,54),Size=new Size(900,24)};Controls.Add(status);
  // left: agents
  var al=new Label{Text="YOUR AGENTS",Font=new Font("Segoe UI",10f,FontStyle.Bold),ForeColor=Color.FromArgb(170,170,170),Location=new Point(24,90),Size=new Size(200,22)};Controls.Add(al);
  agentList=new ListBox{Location=new Point(24,116),Size=new Size(210,300),BackColor=Color.FromArgb(22,22,22),ForeColor=Color.White,BorderStyle=BorderStyle.None,Font=new Font("Segoe UI",12f)};Controls.Add(agentList);
  agentList.SelectedIndexChanged+=(s,e)=>LoadAgent();
  var add=Btn("+ New agent",24,428,100);add.Click+=(s,e)=>{agents.Add(new Agent{Name="Agent "+(agents.Count+1)});Save();RefreshList(agents.Count-1);};
  var del=Btn("Delete",134,428,100);del.Click+=(s,e)=>{if(Current!=null&&MessageBox.Show(this,"Delete "+Current.Name+"?","Agent Studio",MessageBoxButtons.YesNo)==DialogResult.Yes){agents.Remove(Current);Save();RefreshList(0);}};
  var exp=Btn("Export",24,472,100);exp.Click+=(s,e)=>ExportAgent();
  var imp=Btn("Import",134,472,100);imp.Click+=(s,e)=>ImportAgent();
  // middle: editor
  var el=new Label{Text="AGENT SETUP",Font=new Font("Segoe UI",10f,FontStyle.Bold),ForeColor=Color.FromArgb(170,170,170),Location=new Point(254,90),Size=new Size(200,22)};Controls.Add(el);
  emojiBox=Box(254,116,54,32);nameBox=Box(316,116,218,32);
  endpoint=Box(254,156,280,32);endpoint.Text="http://localhost:11434";
  models=new ComboBox{Location=new Point(254,196),Size=new Size(190,32),BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,FlatStyle=FlatStyle.Flat,DropDownStyle=ComboBoxStyle.DropDownList};Controls.Add(models);
  var refBtn=Btn("↻ Models",452,194,82);refBtn.Click+=async(s,e)=>await LoadModels();
  var pl=new Label{Text="Personality / instructions (system prompt):",ForeColor=Color.FromArgb(170,170,170),Location=new Point(254,238),Size=new Size(280,22)};Controls.Add(pl);
  promptBox=new TextBox{Location=new Point(254,262),Size=new Size(280,150),Multiline=true,ScrollBars=ScrollBars.Vertical,BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,BorderStyle=BorderStyle.FixedSingle};Controls.Add(promptBox);
  tempLabel=new Label{Text="Creativity: 0.7",ForeColor=Color.FromArgb(170,170,170),Location=new Point(254,422),Size=new Size(160,22)};Controls.Add(tempLabel);
  tempBar=new TrackBar{Location=new Point(254,446),Size=new Size(280,36),Minimum=0,Maximum=20,Value=7,BackColor=Color.FromArgb(12,12,12)};Controls.Add(tempBar);
  tempBar.ValueChanged+=(s,e)=>tempLabel.Text="Creativity: "+(tempBar.Value/10.0).ToString("0.0");
  var save=Btn("💾 Save agent",254,492,280);save.BackColor=Color.FromArgb(230,120,94);save.Click+=(s,e)=>{SaveAgent();status.Text="Saved "+Current.Name+" ✓";};
  toolsBox=new CheckBox{Text="Coding tools (OpenCode-style)",Checked=true,Location=new Point(254,540),Size=new Size(280,26),ForeColor=Color.White};Controls.Add(toolsBox);
  projectBox=Box(254,570,200,32);projectBox.Text=Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments);
  var pb=Btn("Project…",462,568,72);pb.Click+=(s,e)=>{using(var d=new FolderBrowserDialog()){d.SelectedPath=projectBox.Text;if(d.ShowDialog()==DialogResult.OK)projectBox.Text=d.SelectedPath;}};
  // right: chat
  chat=new RichTextBox{Location=new Point(554,90),Size=new Size(514,470),Anchor=AnchorStyles.Top|AnchorStyles.Bottom|AnchorStyles.Left|AnchorStyles.Right,BackColor=Color.FromArgb(20,20,20),ForeColor=Color.White,BorderStyle=BorderStyle.None,ReadOnly=true,Font=new Font("Segoe UI",12f)};Controls.Add(chat);
  input=new TextBox{Location=new Point(554,574),Size=new Size(394,56),Anchor=AnchorStyles.Bottom|AnchorStyles.Left|AnchorStyles.Right,Multiline=true,BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,BorderStyle=BorderStyle.FixedSingle,Font=new Font("Segoe UI",12f)};Controls.Add(input);
  input.KeyDown+=(s,e)=>{if(e.KeyCode==Keys.Enter&&!e.Shift){e.SuppressKeyPress=true;Send();}};
  send=Btn("Send",958,574,110);send.Anchor=AnchorStyles.Bottom|AnchorStyles.Right;send.Height=56;send.BackColor=Color.FromArgb(230,120,94);send.Click+=(s,e)=>Send();
  LoadAgents();RefreshList(0);
  Line("Agent Studio","Welcome! Make your own agent on the left:\n1. + New agent, name it, pick an emoji\n2. Choose its model (↻ Models — needs Ollama running)\n3. Write its personality/instructions\n4. 💾 Save, then chat with it here →\n\nExport/Import lets you share agents as files.");
  Shown+=async(s,e)=>await LoadModels();
 }
 Button Btn(string t,int x,int y,int w){var b=new Button{Text=t,Location=new Point(x,y),Size=new Size(w,36),BackColor=Color.FromArgb(38,38,38),ForeColor=Color.White,FlatStyle=FlatStyle.Flat,Font=new Font("Segoe UI",11f,FontStyle.Bold)};b.FlatAppearance.BorderSize=0;Controls.Add(b);return b;}
 TextBox Box(int x,int y,int w,int h){var b=new TextBox{Location=new Point(x,y),Size=new Size(w,h),BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,BorderStyle=BorderStyle.FixedSingle,Font=new Font("Segoe UI",12f)};Controls.Add(b);return b;}
 void Line(string who,string text){chat.SelectionStart=chat.TextLength;chat.SelectionColor=who=="You"?Color.FromArgb(230,120,94):Color.FromArgb(140,200,255);chat.SelectionFont=new Font("Segoe UI",12f,FontStyle.Bold);chat.AppendText(who+"\n");chat.SelectionColor=Color.White;chat.SelectionFont=new Font("Segoe UI",12f);chat.AppendText(text+"\n\n");chat.ScrollToCaret();}
 string Base{get{return endpoint.Text.Trim().TrimEnd('/');}}
 void LoadAgents(){try{if(File.Exists(file)){foreach(var block in File.ReadAllText(file).Split(new[]{"\n---\n"},StringSplitOptions.RemoveEmptyEntries)){var l=block.Split('\n');if(l.Length>=5)agents.Add(new Agent{Emoji=l[0],Name=l[1],Model=l[2],Temp=double.Parse(l[3]),Prompt=string.Join("\n",l,4,l.Length-4)});}}}catch{}
  if(agents.Count==0){agents.Add(new Agent{Name="Helper",Emoji="🤖",Prompt="You are a helpful, friendly assistant."});
   agents.Add(new Agent{Name="Coder",Emoji="💻",Prompt="You are an expert programmer. Give clean code with brief explanations."});
   agents.Add(new Agent{Name="Storyteller",Emoji="📖",Prompt="You are a creative storyteller. Write vivid, fun stories."});}}
 void Save(){try{Directory.CreateDirectory(dir);var sb=new StringBuilder();foreach(var a in agents)sb.Append(a.Emoji+"\n"+a.Name+"\n"+a.Model+"\n"+a.Temp.ToString("0.0")+"\n"+a.Prompt+"\n---\n");File.WriteAllText(file,sb.ToString());}catch{}}
 void RefreshList(int sel){agentList.Items.Clear();foreach(var a in agents)agentList.Items.Add(a.Emoji+"  "+a.Name);if(agents.Count>0)agentList.SelectedIndex=Math.Min(sel,agents.Count-1);}
 void LoadAgent(){var a=Current;if(a==null)return;emojiBox.Text=a.Emoji;nameBox.Text=a.Name;promptBox.Text=a.Prompt;tempBar.Value=(int)(a.Temp*10);
  if(a.Model.Length>0){if(!models.Items.Contains(a.Model))models.Items.Add(a.Model);models.SelectedItem=a.Model;}
  history.Clear();}
 void SaveAgent(){var a=Current;if(a==null)return;a.Emoji=emojiBox.Text.Trim().Length>0?emojiBox.Text.Trim():"🤖";a.Name=nameBox.Text.Trim().Length>0?nameBox.Text.Trim():"My Agent";
  a.Prompt=promptBox.Text;a.Temp=tempBar.Value/10.0;if(models.SelectedItem!=null)a.Model=models.SelectedItem.ToString();Save();RefreshList(agentList.SelectedIndex);}
 void ExportAgent(){var a=Current;if(a==null)return;SaveAgent();
  using(var d=new SaveFileDialog{Filter="Agent file|*.agent",FileName=a.Name+".agent"})if(d.ShowDialog()==DialogResult.OK)
   File.WriteAllText(d.FileName,a.Emoji+"\n"+a.Name+"\n"+a.Model+"\n"+a.Temp.ToString("0.0")+"\n"+a.Prompt);}
 void ImportAgent(){using(var d=new OpenFileDialog{Filter="Agent file|*.agent|All files|*.*"})if(d.ShowDialog()==DialogResult.OK){
   var l=File.ReadAllText(d.FileName).Split('\n');if(l.Length>=5){agents.Add(new Agent{Emoji=l[0].Trim(),Name=l[1].Trim(),Model=l[2].Trim(),Temp=double.Parse(l[3]),Prompt=string.Join("\n",l,4,l.Length-4)});Save();RefreshList(agents.Count-1);status.Text="Imported agent ✓";}}}
 async Task LoadModels(){try{string json=await http.GetStringAsync(Base+"/api/tags");string keep=models.SelectedItem==null?"":models.SelectedItem.ToString();models.Items.Clear();
   foreach(Match m in Regex.Matches(json,"\"name\"\\s*:\\s*\"([^\"]+)\""))models.Items.Add(m.Groups[1].Value);
   if(models.Items.Count>0){models.SelectedItem=models.Items.Contains(keep)?keep:models.Items[0];status.Text=models.Items.Count+" local model(s) ready.";}
   else status.Text="Ollama running but no models — run: ollama pull llama3.2";
  }catch{status.Text="Can't reach Ollama at "+Base+" — install from ollama.com and run: ollama pull llama3.2";}}
 static string Esc(string s){return s.Replace("\\","\\\\").Replace("\"","\\\"").Replace("\r","").Replace("\n","\\n").Replace("\t","\\t");}
 static string Unesc(string s){return Regex.Replace(s,"\\\\(u[0-9a-fA-F]{4}|.)",m=>{string v=m.Groups[1].Value;if(v.StartsWith("u"))return ((char)Convert.ToInt32(v.Substring(1),16)).ToString();return v=="n"?"\n":v=="t"?"\t":v=="r"?"":v;});}
 string ToolsJson(){return ",\"tools\":["+
  "{\"type\":\"function\",\"function\":{\"name\":\"list_files\",\"description\":\"List files in project\",\"parameters\":{\"type\":\"object\",\"properties\":{\"path\":{\"type\":\"string\"}}}}},"+
  "{\"type\":\"function\",\"function\":{\"name\":\"read_file\",\"description\":\"Read a file\",\"parameters\":{\"type\":\"object\",\"properties\":{\"path\":{\"type\":\"string\"}},\"required\":[\"path\"]}}},"+
  "{\"type\":\"function\",\"function\":{\"name\":\"write_file\",\"description\":\"Create/overwrite a file\",\"parameters\":{\"type\":\"object\",\"properties\":{\"path\":{\"type\":\"string\"},\"content\":{\"type\":\"string\"}},\"required\":[\"path\",\"content\"]}}},"+
  "{\"type\":\"function\",\"function\":{\"name\":\"search_files\",\"description\":\"Search text in project\",\"parameters\":{\"type\":\"object\",\"properties\":{\"query\":{\"type\":\"string\"}},\"required\":[\"query\"]}}},"+
  "{\"type\":\"function\",\"function\":{\"name\":\"run_command\",\"description\":\"Run shell command in project\",\"parameters\":{\"type\":\"object\",\"properties\":{\"command\":{\"type\":\"string\"}},\"required\":[\"command\"]}}}]";}
 static string Field(string json,string name){var m=Regex.Match(json,"\""+name+"\"\\s*:\\s*\"((?:\\\\.|[^\"\\\\])*)\"");return m.Success?Unesc(m.Groups[1].Value):"";}
 string SafePath(string p){string full=Path.GetFullPath(Path.IsPathRooted(p)?p:Path.Combine(projectBox.Text,p));string root=Path.GetFullPath(projectBox.Text);if(!full.StartsWith(root,StringComparison.OrdinalIgnoreCase))throw new Exception("Outside project folder blocked.");return full;}
 bool Confirm(string what){return MessageBox.Show(this,"Your agent wants to:\n\n"+what+"\n\nAllow?","Permission",MessageBoxButtons.YesNo,MessageBoxIcon.Question)==DialogResult.Yes;}
 string RunTool(string name,string args){try{
   if(name=="list_files"){string dir=SafePath(Field(args,"path").Length>0?Field(args,"path"):".");var sb=new StringBuilder();foreach(var f in Directory.EnumerateFileSystemEntries(dir))sb.AppendLine(Path.GetFileName(f)+(Directory.Exists(f)?"/":""));return sb.ToString();}
   if(name=="read_file"){string t=File.ReadAllText(SafePath(Field(args,"path")));return t.Length>12000?t.Substring(0,12000)+"\n…[truncated]":t;}
   if(name=="write_file"){string f=SafePath(Field(args,"path"));string c=Field(args,"content");if(!Confirm("Write file:\n"+f))return "User denied.";Directory.CreateDirectory(Path.GetDirectoryName(f));File.WriteAllText(f,c);return "Wrote "+f;}
   if(name=="search_files"){string q=Field(args,"query");var sb=new StringBuilder();int n=0;foreach(var f in Directory.EnumerateFiles(projectBox.Text,"*",SearchOption.AllDirectories)){if(n>=40)break;try{var lines=File.ReadAllLines(f);for(int i=0;i<lines.Length;i++)if(lines[i].IndexOf(q,StringComparison.OrdinalIgnoreCase)>=0){sb.AppendLine(Path.GetFileName(f)+":"+(i+1)+": "+lines[i].Trim());if(++n>=40)break;}}catch{}}return n==0?"No matches.":sb.ToString();}
   if(name=="run_command"){string cmd=Field(args,"command");if(!Confirm("Run in "+projectBox.Text+":\n\n"+cmd))return "User denied.";
    var psi=new ProcessStartInfo("cmd.exe","/c "+cmd){WorkingDirectory=projectBox.Text,RedirectStandardOutput=true,RedirectStandardError=true,UseShellExecute=false,CreateNoWindow=true};
    using(var pr=Process.Start(psi)){string o=pr.StandardOutput.ReadToEnd()+pr.StandardError.ReadToEnd();pr.WaitForExit(120000);return o.Length>8000?o.Substring(0,8000):o;}}
   return "Unknown tool";}catch(Exception ex){return "Error: "+ex.Message;}}
 async void Send(){string text=input.Text.Trim();var a=Current;if(text.Length==0||a==null)return;SaveAgent();
  if(models.SelectedItem==null){Line("Agent Studio","Pick a model first — tap ↻ Models (Ollama must be running).");return;}
  input.Clear();Line("You",text);history.Add(new[]{"user",text});
  send.Enabled=false;send.Text="Thinking…";string reply="";
  chat.SelectionStart=chat.TextLength;chat.SelectionColor=Color.FromArgb(140,200,255);chat.SelectionFont=new Font("Segoe UI",12f,FontStyle.Bold);chat.AppendText(a.Emoji+" "+a.Name+"\n");chat.SelectionColor=Color.White;chat.SelectionFont=new Font("Segoe UI",12f);
  try{
   if(toolsBox.Checked){await SendAgent(a);send.Enabled=true;send.Text="Send";input.Focus();return;}
   var sb=new StringBuilder();sb.Append("{\"model\":\""+Esc(models.SelectedItem.ToString())+"\",\"stream\":true,\"options\":{\"temperature\":"+a.Temp.ToString("0.0")+"},\"messages\":[");
   sb.Append("{\"role\":\"system\",\"content\":\""+Esc(a.Prompt)+"\"}");
   foreach(var h in history)sb.Append(",{\"role\":\""+h[0]+"\",\"content\":\""+Esc(h[1])+"\"}");
   sb.Append("]}");
   using(var req=new HttpRequestMessage(HttpMethod.Post,Base+"/api/chat")){req.Content=new StringContent(sb.ToString(),Encoding.UTF8,"application/json");
    using(var resp=await http.SendAsync(req,HttpCompletionOption.ResponseHeadersRead)){
     if(!resp.IsSuccessStatusCode)throw new Exception("Server said "+(int)resp.StatusCode);
     using(var stream=await resp.Content.ReadAsStreamAsync())using(var reader=new StreamReader(stream)){
      string line;while((line=await reader.ReadLineAsync())!=null){
       var m=Regex.Match(line,"\"content\"\\s*:\\s*\"((?:\\\\.|[^\"\\\\])*)\"");
       if(m.Success){string piece=Unesc(m.Groups[1].Value);reply+=piece;chat.AppendText(piece);chat.ScrollToCaret();}}}}}
   chat.AppendText("\n\n");history.Add(new[]{"assistant",reply});
  }catch(Exception ex){chat.AppendText("\n\n⚠ "+ex.Message+" — is Ollama running?\n\n");}
  send.Enabled=true;send.Text="Send";input.Focus();}
 async Task SendAgent(Agent a){
  for(int step=0;step<12;step++){
   var sb=new StringBuilder();sb.Append("{\"model\":\""+Esc(models.SelectedItem.ToString())+"\",\"stream\":false,\"options\":{\"temperature\":"+a.Temp.ToString("0.0")+"},\"messages\":[");
   sb.Append("{\"role\":\"system\",\"content\":\""+Esc(a.Prompt+" You are a coding agent like OpenCode. Project folder: "+projectBox.Text+". Use tools to inspect before editing.")+"\"}");
   foreach(var h in history)sb.Append(",{\"role\":\""+h[0]+"\",\"content\":\""+Esc(h[1])+"\"}");
   sb.Append("]"+ToolsJson()+"}");
   string resp;using(var req=new HttpRequestMessage(HttpMethod.Post,Base+"/api/chat")){req.Content=new StringContent(sb.ToString(),Encoding.UTF8,"application/json");
    using(var r=await http.SendAsync(req)){resp=await r.Content.ReadAsStringAsync();if(!r.IsSuccessStatusCode)throw new Exception(resp);}}
   var tm=Regex.Match(resp,"\"tool_calls\"\\s*:\\s*\\[\\s*\\{.*?\"name\"\\s*:\\s*\"([^\"]+)\".*?\"arguments\"\\s*:\\s*(\\{.*?\\})\\s*\\}",RegexOptions.Singleline);
   string content=Field(resp.Substring(resp.IndexOf("\"message\"")>=0?resp.IndexOf("\"message\""):0),"content");
   if(tm.Success){string tool=tm.Groups[1].Value,args=tm.Groups[2].Value;
    if(content.Trim().Length>0)Line(a.Emoji+" "+a.Name,content);
    Line("tool",tool+" "+(args.Length>250?args.Substring(0,250)+"…":args));
    string result=RunTool(tool,args);Line("tool","→ "+(result.Length>400?result.Substring(0,400)+"…":result));
    history.Add(new[]{"assistant","Called "+tool+" "+args});history.Add(new[]{"user","Tool result from "+tool+":\n"+result});continue;}
   Line(a.Emoji+" "+a.Name,string.IsNullOrWhiteSpace(content)?"(empty — try qwen2.5-coder)":content);history.Add(new[]{"assistant",content});return;
  }
 }
}}
