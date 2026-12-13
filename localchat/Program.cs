using System;using System.Collections.Generic;using System.Drawing;using System.IO;using System.Net.Http;using System.Text;using System.Text.RegularExpressions;using System.Threading.Tasks;using System.Windows.Forms;
namespace LocalChat{
static class Program{[STAThread]static void Main(){Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);Application.Run(new MainForm());}}
class Msg{public string Role;public string Content;}
class MainForm:Form{
 RichTextBox chat;TextBox input,endpoint;ComboBox models;Button send,refresh,newChat;Label status;
 List<Msg> history=new List<Msg>();static readonly HttpClient http=new HttpClient{Timeout=TimeSpan.FromMinutes(10)};
 string settingsPath=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData),"LocalChat","settings.txt");
 public MainForm(){Text="LocalChat — your local AI";Size=new Size(980,700);MinimumSize=new Size(720,520);StartPosition=FormStartPosition.CenterScreen;BackColor=Color.FromArgb(12,12,12);ForeColor=Color.White;Font=new Font("Segoe UI",11f);
  var title=new Label{Text="LocalChat",Font=new Font("Segoe UI",22f,FontStyle.Bold),Location=new Point(24,16),Size=new Size(220,38)};Controls.Add(title);
  status=new Label{Text="Connects to Ollama / LM Studio on your PC. Nothing leaves your computer.",ForeColor=Color.FromArgb(170,170,170),Location=new Point(26,56),Size=new Size(700,24)};Controls.Add(status);
  endpoint=new TextBox{Text=LoadEndpoint(),Location=new Point(24,88),Size=new Size(300,30),BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,BorderStyle=BorderStyle.FixedSingle};Controls.Add(endpoint);
  models=new ComboBox{Location=new Point(336,88),Size=new Size(260,30),BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,FlatStyle=FlatStyle.Flat,DropDownStyle=ComboBoxStyle.DropDownList};Controls.Add(models);
  refresh=Btn("↻ Models",608,86,110);refresh.Click+=async(s,e)=>await LoadModels();
  newChat=Btn("New chat",730,86,110);newChat.Click+=(s,e)=>{history.Clear();chat.Clear();AddLine("LocalChat","New chat. Pick a model and type below.");};
  chat=new RichTextBox{Location=new Point(24,132),Size=new Size(916,420),Anchor=AnchorStyles.Top|AnchorStyles.Bottom|AnchorStyles.Left|AnchorStyles.Right,BackColor=Color.FromArgb(20,20,20),ForeColor=Color.White,BorderStyle=BorderStyle.None,ReadOnly=true,Font=new Font("Segoe UI",12f)};Controls.Add(chat);
  input=new TextBox{Location=new Point(24,568),Size=new Size(790,54),Anchor=AnchorStyles.Bottom|AnchorStyles.Left|AnchorStyles.Right,Multiline=true,BackColor=Color.FromArgb(26,26,26),ForeColor=Color.White,BorderStyle=BorderStyle.FixedSingle,Font=new Font("Segoe UI",12f)};Controls.Add(input);
  input.KeyDown+=(s,e)=>{if(e.KeyCode==Keys.Enter&&!e.Shift){e.SuppressKeyPress=true;Send();}};
  send=Btn("Send",826,568,114);send.Anchor=AnchorStyles.Bottom|AnchorStyles.Right;send.Height=54;send.BackColor=Color.FromArgb(230,120,94);send.Click+=(s,e)=>Send();
  AddLine("LocalChat","Hi! I run 100% on your PC.\n\n1. Install Ollama (ollama.com) or LM Studio\n2. Download a model, e.g. in a terminal:  ollama pull llama3.2\n3. Tap ↻ Models, pick it, and chat.\n\nGood starter models for an RX 580 / 8GB-ish PC: llama3.2 (3B), phi3, qwen2.5:3b, mistral (7B if you have 16GB+ RAM).");
  Shown+=async(s,e)=>await LoadModels();
 }
 Button Btn(string t,int x,int y,int w){var b=new Button{Text=t,Location=new Point(x,y),Size=new Size(w,34),BackColor=Color.FromArgb(38,38,38),ForeColor=Color.White,FlatStyle=FlatStyle.Flat,Font=new Font("Segoe UI",11f,FontStyle.Bold)};b.FlatAppearance.BorderSize=0;Controls.Add(b);return b;}
 string LoadEndpoint(){try{if(File.Exists(settingsPath))return File.ReadAllText(settingsPath).Trim();}catch{}return "http://localhost:11434";}
 void SaveEndpoint(){try{Directory.CreateDirectory(Path.GetDirectoryName(settingsPath));File.WriteAllText(settingsPath,endpoint.Text.Trim());}catch{}}
 string Base{get{return endpoint.Text.Trim().TrimEnd('/');}}
 void AddLine(string who,string text){chat.SelectionStart=chat.TextLength;chat.SelectionColor=who=="You"?Color.FromArgb(230,120,94):Color.FromArgb(140,200,255);chat.SelectionFont=new Font("Segoe UI",12f,FontStyle.Bold);chat.AppendText(who+"\n");chat.SelectionColor=Color.White;chat.SelectionFont=new Font("Segoe UI",12f);chat.AppendText(text+"\n\n");chat.ScrollToCaret();}
 async Task LoadModels(){SaveEndpoint();status.Text="Looking for models at "+Base+" …";
  try{string json=await http.GetStringAsync(Base+"/api/tags");models.Items.Clear();
   foreach(Match m in Regex.Matches(json,"\"name\"\\s*:\\s*\"([^\"]+)\""))models.Items.Add(m.Groups[1].Value);
   if(models.Items.Count>0){models.SelectedIndex=0;status.Text=models.Items.Count+" model(s) found. Pick one and chat — all local.";}
   else status.Text="Connected, but no models downloaded yet. Try: ollama pull llama3.2";
  }catch{try{string json=await http.GetStringAsync(Base+"/v1/models");models.Items.Clear();
    foreach(Match m in Regex.Matches(json,"\"id\"\\s*:\\s*\"([^\"]+)\""))models.Items.Add(m.Groups[1].Value);
    if(models.Items.Count>0)models.SelectedIndex=0;status.Text=models.Items.Count+" model(s) found (OpenAI-compatible).";
   }catch{status.Text="Can't reach "+Base+" — is Ollama/LM Studio running? Ollama = http://localhost:11434, LM Studio = http://localhost:1234";}}}
 static string Esc(string s){return s.Replace("\\","\\\\").Replace("\"","\\\"").Replace("\r","").Replace("\n","\\n").Replace("\t","\\t");}
 static string Unesc(string s){return Regex.Replace(s,"\\\\(.)",m=>m.Groups[1].Value=="n"?"\n":m.Groups[1].Value=="t"?"\t":m.Groups[1].Value);}
 async void Send(){string text=input.Text.Trim();if(text.Length==0)return;
  if(models.SelectedItem==null){AddLine("LocalChat","Pick a model first — tap ↻ Models. If none show up, download one: ollama pull llama3.2");return;}
  input.Clear();AddLine("You",text);history.Add(new Msg{Role="user",Content=text});
  send.Enabled=false;send.Text="Thinking…";string model=models.SelectedItem.ToString();string reply="";
  chat.SelectionStart=chat.TextLength;chat.SelectionColor=Color.FromArgb(140,200,255);chat.SelectionFont=new Font("Segoe UI",12f,FontStyle.Bold);chat.AppendText(model+"\n");chat.SelectionColor=Color.White;chat.SelectionFont=new Font("Segoe UI",12f);
  try{var sb=new StringBuilder();sb.Append("{\"model\":\""+Esc(model)+"\",\"stream\":true,\"messages\":[");
   for(int i=0;i<history.Count;i++){if(i>0)sb.Append(",");sb.Append("{\"role\":\""+history[i].Role+"\",\"content\":\""+Esc(history[i].Content)+"\"}");}
   sb.Append("]}");
   using(var req=new HttpRequestMessage(HttpMethod.Post,Base+"/api/chat")){req.Content=new StringContent(sb.ToString(),Encoding.UTF8,"application/json");
    using(var resp=await http.SendAsync(req,HttpCompletionOption.ResponseHeadersRead)){
     if(!resp.IsSuccessStatusCode)throw new Exception("Server said "+(int)resp.StatusCode);
     using(var stream=await resp.Content.ReadAsStreamAsync())using(var reader=new StreamReader(stream)){
      string line;while((line=await reader.ReadLineAsync())!=null){
       var m=Regex.Match(line,"\"content\"\\s*:\\s*\"((?:\\\\.|[^\"\\\\])*)\"");
       if(m.Success){string piece=Unesc(m.Groups[1].Value);reply+=piece;chat.AppendText(piece);chat.ScrollToCaret();}}}}}
   chat.AppendText("\n\n");history.Add(new Msg{Role="assistant",Content=reply});
  }catch(Exception ex){chat.AppendText("\n\n⚠ Couldn't talk to the model: "+ex.Message+"\nCheck the app (Ollama/LM Studio) is running and the address is right.\n\n");}
  send.Enabled=true;send.Text="Send";input.Focus();}
}}
