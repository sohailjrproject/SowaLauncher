using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;

namespace SowaLauncher;

public partial class LauncherForm
{
	private FlowLayoutPanel profilePanel;
	private readonly Dictionary<string, Process> runningGames = new Dictionary<string, Process>();

	public bool IsGameRunning(GameEntry game)
	{
		try
		{
			Process proc;
			if (runningGames.TryGetValue(game.Name, out proc) && proc != null && !proc.HasExited) return true;
		}
		catch { }
		try
		{
			if (!string.IsNullOrEmpty(game.FilePath) && game.FilePath.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
			{
				string procName = Path.GetFileNameWithoutExtension(game.FilePath);
				if (Process.GetProcessesByName(procName).Length > 0) return true;
			}
		}
		catch { }
		return false;
	}

	public void StopGame(GameEntry game)
	{
		bool stopped = false;
		try
		{
			Process proc;
			if (runningGames.TryGetValue(game.Name, out proc) && proc != null && !proc.HasExited)
			{
				proc.Kill();
				stopped = true;
			}
			runningGames.Remove(game.Name);
		}
		catch { }
		try
		{
			if (!string.IsNullOrEmpty(game.FilePath) && game.FilePath.EndsWith(".exe", StringComparison.OrdinalIgnoreCase))
			{
				string procName = Path.GetFileNameWithoutExtension(game.FilePath);
				foreach (Process proc in Process.GetProcessesByName(procName))
				{
					try { proc.Kill(); stopped = true; } catch { }
				}
			}
		}
		catch { }
		ShowToast(stopped ? ("STOPPED " + game.Name.ToUpperInvariant()) : (game.Name.ToUpperInvariant() + " IS NOT RUNNING"));
		RebuildLater();
	}
	private Label profileNameLabel;
	private Label profileStatsLabel;
	private TextBox profileNameBox;

	private string ProfileName
	{
		get
		{
			try
			{
				string f = Path.Combine(DataDir, "profile.txt");
				if (File.Exists(f))
				{
					string n = File.ReadAllText(f).Trim();
					if (n.Length > 0) return n;
				}
			}
			catch { }
			return Environment.UserName;
		}
	}

	private void BuildProfilePanel()
	{
		profilePanel = new FlowLayoutPanel();
		profilePanel.Dock = DockStyle.Fill;
		profilePanel.BackColor = Theme.Bg;
		profilePanel.AutoScroll = true;
		profilePanel.WrapContents = false;
		profilePanel.FlowDirection = FlowDirection.TopDown;
		profilePanel.Padding = new Padding(24, 10, 24, 0);
		profilePanel.Visible = false;
		Panel card = new Panel();
		card.Size = new Size(760, 170);
		card.BackColor = Theme.Card;
		card.Margin = new Padding(0, 0, 0, 14);
		Label avatar = new Label();
		avatar.Text = ProfileName.Substring(0, 1).ToUpperInvariant();
		avatar.Font = Theme.Display(34f);
		avatar.ForeColor = Color.White;
		avatar.BackColor = Theme.Pink;
		avatar.TextAlign = ContentAlignment.MiddleCenter;
		avatar.Size = new Size(84, 84);
		avatar.Location = new Point(24, 24);
		card.Controls.Add(avatar);
		profileNameLabel = new Label();
		profileNameLabel.Font = Theme.Display(20f);
		profileNameLabel.ForeColor = Theme.Text;
		profileNameLabel.Location = new Point(128, 28);
		profileNameLabel.Size = new Size(500, 36);
		card.Controls.Add(profileNameLabel);
		profileStatsLabel = new Label();
		profileStatsLabel.Font = Theme.Body(10f);
		profileStatsLabel.ForeColor = Theme.Muted;
		profileStatsLabel.Location = new Point(128, 68);
		profileStatsLabel.Size = new Size(560, 24);
		card.Controls.Add(profileStatsLabel);
		profileNameBox = new TextBox();
		profileNameBox.Location = new Point(128, 104);
		profileNameBox.Size = new Size(240, 30);
		profileNameBox.Font = Theme.Body(10f);
		profileNameBox.BackColor = Theme.Panel;
		profileNameBox.ForeColor = Theme.Text;
		profileNameBox.BorderStyle = BorderStyle.FixedSingle;
		card.Controls.Add(profileNameBox);
		GlowButton saveBtn = new GlowButton();
		saveBtn.Text = "SAVE NAME";
		saveBtn.AccentColor = Theme.Pink;
		saveBtn.Filled = true;
		saveBtn.Size = new Size(120, 34);
		saveBtn.Location = new Point(380, 102);
		saveBtn.Click += delegate
		{
			try
			{
				Directory.CreateDirectory(DataDir);
				File.WriteAllText(Path.Combine(DataDir, "profile.txt"), profileNameBox.Text.Trim());
				RefreshProfile();
				RefreshIdentity();
				ShowToast("PROFILE SAVED");
			}
			catch { }
		};
		card.Controls.Add(saveBtn);
		Panel picPanel = new Panel();
		picPanel.Location = new Point(24, 24);
		picPanel.Size = new Size(84, 84);
		picPanel.BackColor = Color.Transparent;
		picPanel.Cursor = Cursors.Hand;
		picPanel.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
			string pic = Path.Combine(DataDir, "profile-picture.png");
			if (File.Exists(pic))
			{
				try
				{
					using (Image img = Image.FromFile(pic))
					using (System.Drawing.Drawing2D.GraphicsPath clip = new System.Drawing.Drawing2D.GraphicsPath())
					{
						clip.AddEllipse(0, 0, 84, 84);
						e.Graphics.SetClip(clip);
						e.Graphics.DrawImage(img, 0, 0, 84, 84);
						e.Graphics.ResetClip();
					}
					return;
				}
				catch { }
			}
			using (SolidBrush brush = new SolidBrush(Theme.Pink)) e.Graphics.FillEllipse(brush, 0, 0, 84, 84);
			TextRenderer.DrawText(e.Graphics, ProfileName.Substring(0, 1).ToUpperInvariant(), Theme.Display(30f), new Rectangle(0, 0, 84, 84), Color.White, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
		};
		EventHandler pickPic = delegate
		{
			using (OpenFileDialog dialog = new OpenFileDialog())
			{
				dialog.Filter = "Pictures|*.png;*.jpg;*.jpeg;*.bmp;*.gif";
				dialog.Title = "Choose your profile picture";
				if (dialog.ShowDialog(this) == DialogResult.OK)
				{
					try
					{
						Directory.CreateDirectory(DataDir);
						using (Image img = Image.FromFile(dialog.FileName))
						{
							img.Save(Path.Combine(DataDir, "profile-picture.png"), System.Drawing.Imaging.ImageFormat.Png);
						}
						picPanel.Invalidate();
						ShowToast("PROFILE PICTURE SAVED");
					}
					catch (Exception ex) { MessageBox.Show(this, ex.Message, "SOWA Profile", MessageBoxButtons.OK, MessageBoxIcon.Hand); }
				}
			}
		};
		picPanel.Click += pickPic;
		card.Controls.Add(picPanel);
		picPanel.BringToFront();
		GlowButton picBtn = new GlowButton();
		picBtn.Text = "📷 ADD PICTURE";
		picBtn.AccentColor = Theme.Pink;
		picBtn.Filled = false;
		picBtn.Size = new Size(150, 34);
		picBtn.Location = new Point(512, 102);
		picBtn.Click += pickPic;
		card.Controls.Add(picBtn);
		TextBox bioBox = new TextBox();
		bioBox.Location = new Point(128, 142);
		bioBox.Size = new Size(400, 26);
		bioBox.Font = Theme.Body(9.5f);
		bioBox.BackColor = Theme.Panel;
		bioBox.ForeColor = Theme.Text;
		bioBox.BorderStyle = BorderStyle.FixedSingle;
		try
		{
			string bioFile = Path.Combine(DataDir, "profile-bio.txt");
			bioBox.Text = File.Exists(bioFile) ? File.ReadAllText(bioFile) : "";
		}
		catch { }
		card.Controls.Add(bioBox);
		GlowButton bioBtn = new GlowButton();
		bioBtn.Text = "SAVE BIO";
		bioBtn.AccentColor = Theme.Pink;
		bioBtn.Filled = true;
		bioBtn.Size = new Size(110, 30);
		bioBtn.Location = new Point(540, 138);
		bioBtn.Click += delegate
		{
			try { Directory.CreateDirectory(DataDir); File.WriteAllText(Path.Combine(DataDir, "profile-bio.txt"), bioBox.Text.Trim()); ShowToast("BIO SAVED"); } catch { }
		};
		card.Controls.Add(bioBtn);
		profilePanel.Controls.Add(card);
		Panel accounts = new Panel();
		accounts.Size = new Size(760, 210);
		accounts.BackColor = Theme.Card;
		accounts.Margin = new Padding(0, 0, 0, 14);
		Label title = new Label();
		title.Text = "Linked accounts";
		title.Font = Theme.Display(13f);
		title.ForeColor = Theme.Text;
		title.Location = new Point(20, 16);
		title.Size = new Size(400, 26);
		accounts.Controls.Add(title);
		string[][] links = new string[][]
		{
			new string[] { "Steam", "Link your Steam account for your library and downloads", "https://store.steampowered.com/login/" },
			new string[] { "Epic Games", "Link your Epic account for your library and free games", "https://www.epicgames.com/id/login" },
			new string[] { "Xbox", "Link your Xbox / Game Pass account", "https://www.xbox.com/en-US/auth/msa?action=logIn" }
		};
		for (int i = 0; i < links.Length; i++)
		{
			string url = links[i][2];
			Label name = new Label();
			name.Text = links[i][0];
			name.Font = Theme.Body(11f, FontStyle.Bold);
			name.ForeColor = Theme.Text;
			name.Location = new Point(20, 56 + i * 50);
			name.Size = new Size(140, 24);
			accounts.Controls.Add(name);
			Label desc = new Label();
			desc.Text = links[i][1];
			desc.Font = Theme.Body(9f);
			desc.ForeColor = Theme.Muted;
			desc.Location = new Point(164, 58 + i * 50);
			desc.Size = new Size(420, 24);
			accounts.Controls.Add(desc);
			GlowButton linkBtn = new GlowButton();
			linkBtn.Text = "LINK";
			linkBtn.AccentColor = Theme.Pink;
			linkBtn.Filled = true;
			linkBtn.Size = new Size(100, 32);
			linkBtn.Location = new Point(620, 50 + i * 50);
			string accountName = links[i][0];
			string linkedUser = LinkedAccountUser(accountName);
			if (linkedUser != null)
			{
				linkBtn.Text = "✓ LINKED";
				desc.Text = "Linked as " + linkedUser;
			}
			linkBtn.Click += delegate { LinkAccount(accountName, url, linkBtn, desc); };
			accounts.Controls.Add(linkBtn);
		}
		profilePanel.Controls.Add(accounts);
		RefreshProfile();
	}

	private void RefreshProfile()
	{
		if (profileNameLabel == null) return;
		profileNameLabel.Text = ProfileName;
		if (profileNameBox != null && profileNameBox.Text.Length == 0) profileNameBox.Text = ProfileName;
		int favorites = 0;
		int plays = 0;
		foreach (GameEntry g in games)
		{
			if (g.Favorite) favorites++;
			plays += g.PlayCount;
		}
		profileStatsLabel.Text = games.Count + " games  ·  " + favorites + " favorites  ·  " + plays + " launches";
	}

	// ---------- Music in-app ----------
	private string ToolsDir
	{
		get
		{
			string d = Path.Combine(DataDir, "tools");
			Directory.CreateDirectory(d);
			return d;
		}
	}

	private string EnsureYtDlp()
	{
		string exe = Path.Combine(ToolsDir, "yt-dlp.exe");
		if (File.Exists(exe) && new FileInfo(exe).Length > 1000000) return exe;
		ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
		using (WebClient client = new WebClient())
		{
			client.Headers[HttpRequestHeader.UserAgent] = "SOWA-Launcher";
			client.DownloadFile("https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe", exe);
		}
		return exe;
	}

	private string EnsureFfmpeg()
	{
		string dir = Path.Combine(ToolsDir, "ffmpeg");
		string exe = Path.Combine(dir, "ffmpeg.exe");
		if (File.Exists(exe)) return exe;
		Directory.CreateDirectory(dir);
		string zip = Path.Combine(ToolsDir, "ffmpeg.zip");
		ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
		using (WebClient client = new WebClient())
		{
			client.Headers[HttpRequestHeader.UserAgent] = "SOWA-Launcher";
			client.DownloadFile("https://github.com/BtbN/FFmpeg-Builds/releases/download/latest/ffmpeg-master-latest-win64-gpl.zip", zip);
		}
		string extract = Path.Combine(ToolsDir, "ffmpeg-extract");
		if (Directory.Exists(extract)) Directory.Delete(extract, true);
		ZipFile.ExtractToDirectory(zip, extract);
		foreach (string found in Directory.GetFiles(extract, "ffmpeg.exe", SearchOption.AllDirectories))
		{
			File.Copy(found, exe, true);
			break;
		}
		return exe;
	}

	private void SearchMusicInApp()
	{
		string q = MusicQuery();
		if (q.Length == 0) { ShowToast("TYPE A SONG FIRST"); return; }
		ShowToast("SEARCHING…");
		Thread thread = new Thread((ThreadStart)delegate
		{
			List<string[]> results = new List<string[]>();
			try
			{
				ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
				string html;
				using (WebClient client = new WebClient())
				{
					client.Headers[HttpRequestHeader.UserAgent] = "Mozilla/5.0 (Windows NT 10.0; Win64; x64)";
					html = client.DownloadString("https://www.youtube.com/results?search_query=" + Uri.EscapeDataString(q + " official audio"));
				}
				foreach (Match m in Regex.Matches(html, "\"videoId\":\"([A-Za-z0-9_-]{11})\".*?\"title\":\\{\"runs\":\\[\\{\"text\":\"((?:[^\"\\\\]|\\\\.)*)\"", RegexOptions.Singleline))
				{
					string id = m.Groups[1].Value;
					bool dupe = false;
					foreach (string[] r in results) if (r[0] == id) dupe = true;
					if (!dupe) results.Add(new string[] { id, m.Groups[2].Value.Replace("\\u0026", "&") });
					if (results.Count >= 12) break;
				}
			}
			catch { }
			try
			{
				BeginInvoke((MethodInvoker)delegate { ShowMusicResults(results); });
			}
			catch { }
		});
		thread.IsBackground = true;
		thread.Start();
	}

	private void ShowMusicResults(List<string[]> results)
	{
		if (musicListPanel == null) return;
		musicListPanel.SuspendLayout();
		Control[] old = new Control[musicListPanel.Controls.Count];
		musicListPanel.Controls.CopyTo(old, 0);
		musicListPanel.Controls.Clear();
		foreach (Control c in old) c.Dispose();
		if (results.Count == 0)
		{
			Label empty = new Label();
			empty.Text = "No results. Try another search.";
			empty.Font = Theme.Body(10f);
			empty.ForeColor = Theme.Muted;
			empty.Size = new Size(720, 30);
			musicListPanel.Controls.Add(empty);
		}
		foreach (string[] result in results)
		{
			string id = result[0];
			string title = result[1];
			Panel row = new Panel();
			row.Size = new Size(736, 42);
			row.Margin = new Padding(0, 0, 0, 2);
			row.BackColor = Theme.Card;
			Label name = new Label();
			name.Text = "♪  " + title;
			name.Font = Theme.Body(9.5f);
			name.ForeColor = Theme.Text;
			name.AutoEllipsis = true;
			name.UseMnemonic = false;
			name.TextAlign = ContentAlignment.MiddleLeft;
			name.Size = new Size(540, 42);
			name.Location = new Point(12, 0);
			row.Controls.Add(name);
			GlowButton play = new GlowButton();
			play.Text = "▶ PLAY & SAVE";
			play.AccentColor = Theme.Green;
			play.Filled = true;
			play.Size = new Size(150, 32);
			play.Location = new Point(566, 5);
			play.Click += delegate { PlayMusicInApp(id); };
			row.Controls.Add(play);
			musicListPanel.Controls.Add(row);
		}
		musicListPanel.ResumeLayout();
		ShowToast(results.Count + " RESULTS — PICK ONE");
	}

	private void PlayMusicInApp(string videoId)
	{
		string q = MusicQuery();
		if (videoId == null && q.Length == 0) { ShowToast("TYPE A SONG FIRST"); return; }
		ShowToast("GETTING SONG…");
		if (nowPlayingLabel != null) nowPlayingLabel.Text = "Loading song inside SOWA…";
		Thread thread = new Thread((ThreadStart)delegate
		{
			string saved = null;
			string error = null;
			try
			{
				string yt = EnsureYtDlp();
				string ffmpeg = EnsureFfmpeg();
				string musicDir = Path.Combine(DataDir, "Music");
				Directory.CreateDirectory(musicDir);
				string target = videoId != null ? ("https://www.youtube.com/watch?v=" + videoId) : ("ytsearch1:" + q + " official audio");
				ProcessStartInfo psi = new ProcessStartInfo(yt,
					"--no-playlist -x --audio-format mp3 --audio-quality 0 --ffmpeg-location \"" + ffmpeg + "\" -o \"" + Path.Combine(musicDir, "%(title)s.%(ext)s") + "\" --print after_move:filepath \"" + target + "\"");
				psi.UseShellExecute = false;
				psi.CreateNoWindow = true;
				psi.RedirectStandardOutput = true;
				psi.RedirectStandardError = true;
				using (Process proc = Process.Start(psi))
				{
					string output = proc.StandardOutput.ReadToEnd();
					proc.WaitForExit();
					foreach (string line in output.Split('\n'))
					{
						string t = line.Trim();
						if (t.Length > 3 && File.Exists(t)) saved = t;
					}
					if (saved == null)
					{
						string[] files = Directory.GetFiles(musicDir);
						Array.Sort(files, delegate(string a, string b) { return File.GetLastWriteTime(b).CompareTo(File.GetLastWriteTime(a)); });
						if (files.Length > 0 && (DateTime.Now - File.GetLastWriteTime(files[0])).TotalMinutes < 5) saved = files[0];
					}
				}
			}
			catch (Exception ex) { error = ex.Message; }
			try
			{
				BeginInvoke((MethodInvoker)delegate
				{
					if (saved != null)
					{
						PlayLocalSong(saved);
						RefreshMusicLibrary();
						ShowToast("SAVED TO YOUR MUSIC");
					}
					else
					{
						if (nowPlayingLabel != null) nowPlayingLabel.Text = "Couldn't get that song. Try another result.";
						ShowToast("SONG FAILED — TRY ANOTHER");
						if (error != null) System.Diagnostics.Debug.WriteLine(error);
					}
				});
			}
			catch { }
		});
		thread.IsBackground = true;
		thread.Start();
	}

	private void CreateAlbum()
	{
		Form dialog = new Form();
		dialog.Text = "Create album";
		dialog.Size = new Size(380, 180);
		dialog.StartPosition = FormStartPosition.CenterParent;
		dialog.BackColor = Theme.Bg;
		dialog.FormBorderStyle = FormBorderStyle.FixedDialog;
		dialog.MaximizeBox = false;
		dialog.MinimizeBox = false;
		Label label = new Label();
		label.Text = "Album name";
		label.Font = Theme.Body(10f, FontStyle.Bold);
		label.ForeColor = Theme.Text;
		label.Location = new Point(20, 18);
		label.Size = new Size(300, 24);
		dialog.Controls.Add(label);
		TextBox box = new TextBox();
		box.Location = new Point(20, 48);
		box.Size = new Size(320, 30);
		box.Font = Theme.Body(11f);
		box.BackColor = Theme.Panel;
		box.ForeColor = Theme.Text;
		box.BorderStyle = BorderStyle.FixedSingle;
		dialog.Controls.Add(box);
		GlowButton create = new GlowButton();
		create.Text = "CREATE ALBUM";
		create.AccentColor = Theme.Pink;
		create.Filled = true;
		create.Size = new Size(150, 36);
		create.Location = new Point(190, 96);
		create.Click += delegate
		{
			string name = box.Text.Trim();
			foreach (char c in Path.GetInvalidFileNameChars()) name = name.Replace(c, '-');
			if (name.Length == 0) return;
			Directory.CreateDirectory(Path.Combine(DataDir, "Music", name));
			dialog.Close();
			ShowToast("ALBUM CREATED: " + name.ToUpperInvariant());
			MessageBox.Show(this, "Album \"" + name + "\" created.\n\nSongs you save go to your Music library — drag song files into the album folder to organize them:\n" + Path.Combine(DataDir, "Music", name), "SOWA Music", MessageBoxButtons.OK, MessageBoxIcon.Information);
		};
		dialog.Controls.Add(create);
		dialog.ShowDialog(this);
	}

	// ---------- In-app game downloads with progress ----------
	private void DownloadGameInApp(string appid, string name)
	{
		Form dialog = new Form();
		dialog.Text = "Download — " + name;
		dialog.Size = new Size(560, 340);
		dialog.StartPosition = FormStartPosition.CenterParent;
		dialog.BackColor = Theme.Bg;
		dialog.FormBorderStyle = FormBorderStyle.FixedDialog;
		dialog.MaximizeBox = false;
		dialog.MinimizeBox = false;
		Label title = new Label();
		title.Text = "Downloading inside SOWA";
		title.Font = Theme.Display(15f);
		title.ForeColor = Theme.Text;
		title.Location = new Point(24, 20);
		title.Size = new Size(500, 32);
		dialog.Controls.Add(title);
		Label status = new Label();
		status.Text = "Preparing download…";
		status.Font = Theme.Body(10f);
		status.ForeColor = Theme.Muted;
		status.Location = new Point(24, 58);
		status.Size = new Size(500, 48);
		dialog.Controls.Add(status);
		ProgressBar bar = new ProgressBar();
		bar.Location = new Point(24, 116);
		bar.Size = new Size(500, 22);
		bar.Minimum = 0;
		bar.Maximum = 100;
		dialog.Controls.Add(bar);
		Label speed = new Label();
		speed.Text = "";
		speed.Font = Theme.Body(10f, FontStyle.Bold);
		speed.ForeColor = Theme.Green;
		speed.Location = new Point(24, 146);
		speed.Size = new Size(500, 24);
		dialog.Controls.Add(speed);
		Label userLabel = new Label();
		userLabel.Text = "Steam username (leave blank for free games)";
		userLabel.Font = Theme.Body(9f);
		userLabel.ForeColor = Theme.Muted;
		userLabel.Location = new Point(24, 184);
		userLabel.Size = new Size(400, 20);
		dialog.Controls.Add(userLabel);
		TextBox userBox = new TextBox();
		userBox.Location = new Point(24, 206);
		userBox.Size = new Size(240, 30);
		userBox.Font = Theme.Body(10f);
		userBox.BackColor = Theme.Panel;
		userBox.ForeColor = Theme.Text;
		userBox.BorderStyle = BorderStyle.FixedSingle;
		dialog.Controls.Add(userBox);
		GlowButton startBtn = new GlowButton();
		startBtn.Text = "⬇ START DOWNLOAD";
		startBtn.AccentColor = Theme.Green;
		startBtn.Filled = true;
		startBtn.Size = new Size(200, 38);
		startBtn.Location = new Point(324, 252);
		dialog.Controls.Add(startBtn);
		GlowButton closeBtn = new GlowButton();
		closeBtn.Text = "CLOSE";
		closeBtn.AccentColor = Theme.Cyan;
		closeBtn.Filled = false;
		closeBtn.Size = new Size(110, 38);
		closeBtn.Location = new Point(24, 252);
		closeBtn.Click += delegate { dialog.Close(); };
		dialog.Controls.Add(closeBtn);
		startBtn.Click += delegate
		{
			startBtn.Enabled = false;
			SetDownloadState(name, 0, "", true);
			string username = userBox.Text.Trim();
			Thread thread = new Thread((ThreadStart)delegate
			{
				RunSteamCmdDownload(appid, name, username, dialog, status, bar, speed);
			});
			thread.IsBackground = true;
			thread.Start();
		};
		dialog.ShowDialog(this);
	}

	private void SetDownloadUi(Form dialog, Label status, ProgressBar bar, Label speed, string text, int percent, string speedText)
	{
		try
		{
			dialog.BeginInvoke((MethodInvoker)delegate
			{
				status.Text = text;
				if (percent >= 0) bar.Value = Math.Max(0, Math.Min(100, percent));
				if (speedText != null) speed.Text = speedText;
				});
		}
		catch { }
		try
		{
			BeginInvoke((MethodInvoker)delegate
			{
				bool finished = percent >= 100
					|| (text != null && (text.StartsWith("Done!") || text.StartsWith("Download didn't") || text.StartsWith("Download failed")));
				SetDownloadState(null, percent, speedText, !finished);
			});
		}
		catch { }
	}

	private string EnsureSteamCmd(Form dialog, Label status, ProgressBar bar, Label speed)
	{
		string dir = Path.Combine(ToolsDir, "steamcmd");
		string exe = Path.Combine(dir, "steamcmd.exe");
		if (File.Exists(exe)) return exe;
		Directory.CreateDirectory(dir);
		SetDownloadUi(dialog, status, bar, speed, "Downloading the Steam download engine (one time)…", 2, "");
		string zip = Path.Combine(ToolsDir, "steamcmd.zip");
		ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
		using (WebClient client = new WebClient())
		{
			client.Headers[HttpRequestHeader.UserAgent] = "SOWA-Launcher";
			client.DownloadFile("https://steamcdn-a.akamaihd.net/client/installer/steamcmd.zip", zip);
		}
		ZipFile.ExtractToDirectory(zip, dir);
		return exe;
	}

	private static long FolderSize(string dir)
	{
		long total = 0;
		try
		{
			foreach (string f in Directory.GetFiles(dir, "*", SearchOption.AllDirectories))
			{
				try { total += new FileInfo(f).Length; } catch { }
			}
		}
		catch { }
		return total;
	}

	private void RunSteamCmdDownload(string appid, string name, string username, Form dialog, Label status, ProgressBar bar, Label speed)
	{
		try
		{
			string steamcmd = EnsureSteamCmd(dialog, status, bar, speed);
			string installDir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.MyDocuments), "SOWA Games", name);
			Directory.CreateDirectory(installDir);
			string login = username.Length > 0 ? ("+login " + username) : "+login anonymous";
			SetDownloadUi(dialog, status, bar, speed, username.Length > 0
				? "Signing in as " + username + " — Steam may ask for your password / Guard code in a console window."
				: "Downloading " + name + "…", 5, "");
			ProcessStartInfo psi = new ProcessStartInfo(steamcmd,
				"+force_install_dir \"" + installDir + "\" " + login + " +app_update " + appid + " validate +quit");
			psi.UseShellExecute = false;
			psi.CreateNoWindow = username.Length == 0;
			psi.RedirectStandardOutput = username.Length == 0;
			psi.RedirectStandardError = username.Length == 0;
			long lastSize = 0;
			DateTime lastTime = DateTime.Now;
			using (Process proc = Process.Start(psi))
			{
				if (username.Length == 0)
				{
					string line;
					while ((line = proc.StandardOutput.ReadLine()) != null)
					{
						Match m = Regex.Match(line, @"progress:\s*([0-9.]+)");
						int percent = -1;
						if (m.Success)
						{
							double p;
							if (double.TryParse(m.Groups[1].Value, out p)) percent = (int)p;
						}
						long size = FolderSize(installDir);
						double seconds = Math.Max(0.5, (DateTime.Now - lastTime).TotalSeconds);
						double mbps = Math.Max(0, (size - lastSize) / 1048576.0 / seconds);
						lastSize = size;
						lastTime = DateTime.Now;
						SetDownloadUi(dialog, status, bar, speed,
							"Downloading " + name + " — " + (percent >= 0 ? percent + "%" : "working…") + "  ·  " + (size / 1048576.0).ToString("0") + " MB downloaded",
							percent, mbps > 0.1 ? mbps.ToString("0.0") + " MB/s" : "");
					}
				}
				proc.WaitForExit();
			}
			string exe = FindMainExe(installDir);
			if (exe != null)
			{
				SetDownloadUi(dialog, status, bar, speed, "Done! " + name + " is installed and added to your library.", 100, "");
				BeginInvoke((MethodInvoker)delegate
				{
					AddDetectedGame(name, exe, "Steam", "steam:" + appid);
					SaveLibrary();
					RebuildLibrary();
					UpdateCount();
					ShowToast(name.ToUpperInvariant() + " INSTALLED");
				});
			}
			else
			{
				SetDownloadUi(dialog, status, bar, speed,
					"Download didn't finish. This game may need your Steam account — enter your username above and try again, or it may not be owned/free on that account.", -1, "");
			}
		}
		catch (Exception ex)
		{
			SetDownloadUi(dialog, status, bar, speed, "Download failed: " + ex.Message, -1, "");
		}
	}

	// ---------- Better game scanning ----------
	private int[] ScanMoreGames()
	{
		int found = 0;
		int added = 0;
		// Installed programs from the Windows uninstall registry
		string[] roots = new string[]
		{
			@"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
			@"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"
		};
		foreach (string root in roots)
		{
			try
			{
				using (Microsoft.Win32.RegistryKey key = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(root))
				{
					if (key == null) continue;
					foreach (string subName in key.GetSubKeyNames())
					{
						try
						{
							using (Microsoft.Win32.RegistryKey sub = key.OpenSubKey(subName))
							{
								if (sub == null) continue;
								string display = sub.GetValue("DisplayName") as string;
								string install = sub.GetValue("InstallLocation") as string;
								if (string.IsNullOrEmpty(display) || string.IsNullOrEmpty(install) || !Directory.Exists(install)) continue;
								string lower = (display + " " + install).ToLowerInvariant();
								bool looksGame = lower.Contains("game") || lower.Contains("steam") || lower.Contains("epic") ||
									lower.Contains("gog") || lower.Contains("riot") || lower.Contains("battle.net") ||
									lower.Contains("ubisoft") || lower.Contains("ea games") || lower.Contains("origin") ||
									lower.Contains("roblox") || lower.Contains("minecraft") || lower.Contains("fortnite");
								if (!looksGame) continue;
								string exe = FindMainExe(install);
								if (exe == null) continue;
								found++;
								added += AddDetectedGame(display, exe, "PC", "");
							}
						}
						catch { }
					}
				}
			}
			catch { }
		}
		// Common launcher / game folders on every drive
		string[] folderNames = new string[]
		{
			"Games", "Riot Games", "GOG Games", "EA Games", "Ubisoft Game Launcher\\games",
			"Battle.net", "Program Files\\EA Games", "Program Files (x86)\\Ubisoft\\Ubisoft Game Launcher\\games",
			"Program Files\\GOG Galaxy\\Games", "Program Files (x86)\\GOG Galaxy\\Games"
		};
		foreach (DriveInfo drive in DriveInfo.GetDrives())
		{
			try
			{
				if (!drive.IsReady) continue;
				foreach (string folder in folderNames)
				{
					string root = Path.Combine(drive.RootDirectory.FullName, folder);
					if (!Directory.Exists(root)) continue;
					foreach (string gameDir in Directory.GetDirectories(root))
					{
						string exe = FindMainExe(gameDir);
						if (exe == null) continue;
						found++;
						added += AddDetectedGame(Path.GetFileName(gameDir), exe, "PC", "");
					}
				}
			}
			catch { }
		}
		// Desktop and Start Menu shortcuts
		try
		{
			Type shellType = Type.GetTypeFromProgID("WScript.Shell");
			if (shellType != null)
			{
				object shell = Activator.CreateInstance(shellType);
				string[] shortcutDirs = new string[]
				{
					Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory),
					Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory),
					Environment.GetFolderPath(Environment.SpecialFolder.StartMenu),
					Environment.GetFolderPath(Environment.SpecialFolder.CommonStartMenu)
				};
				foreach (string dir in shortcutDirs)
				{
					if (!Directory.Exists(dir)) continue;
					foreach (string lnk in Directory.GetFiles(dir, "*.lnk", SearchOption.AllDirectories))
					{
						try
						{
							object shortcut = shellType.InvokeMember("CreateShortcut", System.Reflection.BindingFlags.InvokeMethod, null, shell, new object[] { lnk });
							string target = shortcut.GetType().InvokeMember("TargetPath", System.Reflection.BindingFlags.GetProperty, null, shortcut, null) as string;
							if (string.IsNullOrEmpty(target) || !target.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) || !File.Exists(target)) continue;
							string lower = target.ToLowerInvariant();
							if (lower.Contains("\\windows\\") || lower.Contains("uninstall") || lower.Contains("setup") ||
								lower.Contains("chrome") || lower.Contains("edge") || lower.Contains("discord") ||
								lower.Contains("spotify") || lower.Contains("steam.exe") || lower.Contains("epicgameslauncher")) continue;
							bool looksGame = lower.Contains("game") || lower.Contains("steamapps") || lower.Contains("epic") ||
								lower.Contains("riot") || lower.Contains("roblox") || lower.Contains("minecraft") ||
								lower.Contains("xboxgames") || lower.Contains("gog") || lower.Contains("battle.net");
							if (!looksGame) continue;
							found++;
							added += AddDetectedGame(Path.GetFileNameWithoutExtension(lnk), target, "PC", "");
						}
						catch { }
					}
				}
			}
		}
		catch { }
		return new int[] { found, added };
	}

	private Panel musicProgressTrack;
	private Panel musicProgressFill;
	private Label musicTimeLabel;
	private System.Windows.Forms.Timer musicTimer;
	private bool musicRepeat;

	private void BuildMusicPlayerBar(Panel playerCard)
	{
		musicProgressTrack = new Panel();
		musicProgressTrack.Location = new Point(18, 84);
		musicProgressTrack.Size = new Size(560, 6);
		musicProgressTrack.BackColor = Theme.Panel2;
		musicProgressTrack.Cursor = Cursors.Hand;
		musicProgressFill = new Panel();
		musicProgressFill.Location = new Point(0, 0);
		musicProgressFill.Size = new Size(0, 6);
		musicProgressFill.BackColor = Theme.Text;
		musicProgressTrack.Controls.Add(musicProgressFill);
		EventHandler seek = delegate(object sender, EventArgs e)
		{
			MouseEventArgs me = e as MouseEventArgs;
			if (me == null || currentSongPath == null) return;
			long length = MusicLengthMs();
			if (length <= 0) return;
			int x = me.X;
			if (sender == musicProgressFill) x += musicProgressFill.Left;
			long pos = length * Math.Max(0, Math.Min(musicProgressTrack.Width, x)) / musicProgressTrack.Width;
			mciSendString("seek sowaSong to " + pos, null, 0, IntPtr.Zero);
			mciSendString("play sowaSong", null, 0, IntPtr.Zero);
		};
		musicProgressTrack.Click += seek;
		musicProgressFill.Click += seek;
		playerCard.Controls.Add(musicProgressTrack);
		musicTimeLabel = new Label();
		musicTimeLabel.Text = "0:00 / 0:00";
		musicTimeLabel.Font = Theme.Body(8.5f);
		musicTimeLabel.ForeColor = Theme.Muted;
		musicTimeLabel.Location = new Point(590, 78);
		musicTimeLabel.Size = new Size(110, 20);
		playerCard.Controls.Add(musicTimeLabel);
		string[] labels = new string[] { "⏮ Prev", "⏭ Next", "🔁 Repeat" };
		for (int i = 0; i < labels.Length; i++)
		{
			int index = i;
			GlowButton btn = new GlowButton();
			btn.Text = labels[i];
			btn.AccentColor = Theme.Pink;
			btn.Filled = false;
			btn.Size = new Size(104, 30);
			btn.Location = new Point(18 + i * 116, 98);
			btn.Click += delegate
			{
				if (index == 0) PlayAdjacentSong(-1);
				else if (index == 1) PlayAdjacentSong(1);
				else
				{
					musicRepeat = !musicRepeat;
					btn.Filled = musicRepeat;
					ShowToast(musicRepeat ? "REPEAT ON — PLAYS FOREVER" : "REPEAT OFF");
				}
			};
			playerCard.Controls.Add(btn);
		}
		musicTimer = new System.Windows.Forms.Timer();
		musicTimer.Interval = 500;
		musicTimer.Tick += delegate { UpdateMusicProgress(); };
		musicTimer.Start();
	}

	private long MusicStatusMs(string what)
	{
		try
		{
			StringBuilder sb = new StringBuilder(64);
			mciSendString("status sowaSong " + what, sb, sb.Capacity, IntPtr.Zero);
			long value;
			if (long.TryParse(sb.ToString().Trim(), out value)) return value;
		}
		catch { }
		return 0;
	}

	private long MusicLengthMs() { return MusicStatusMs("length"); }

	private static string FormatMs(long ms)
	{
		long total = ms / 1000;
		return (total / 60) + ":" + (total % 60).ToString("00");
	}

	private void UpdateMusicProgress()
	{
		if (musicProgressFill == null || musicTimeLabel == null) return;
		if (currentSongPath == null)
		{
			musicProgressFill.Width = 0;
			musicTimeLabel.Text = "0:00 / 0:00";
			return;
		}
		long pos = MusicStatusMs("position");
		long length = MusicLengthMs();
		if (length > 0)
		{
			musicProgressFill.Width = (int)(musicProgressTrack.Width * Math.Min(1.0, (double)pos / length));
			musicTimeLabel.Text = FormatMs(pos) + " / " + FormatMs(length);
			if (pos >= length - 600)
			{
				if (musicRepeat)
				{
					mciSendString("seek sowaSong to 0", null, 0, IntPtr.Zero);
					mciSendString("play sowaSong", null, 0, IntPtr.Zero);
				}
				else PlayAdjacentSong(1);
			}
		}
	}

	private void PlayAdjacentSong(int direction)
	{
		try
		{
			string musicDir = Path.Combine(DataDir, "Music");
			List<string> songs = new List<string>();
			if (Directory.Exists(musicDir)) songs.AddRange(Directory.GetFiles(musicDir, "*.mp3", SearchOption.AllDirectories));
			songs.Sort(StringComparer.OrdinalIgnoreCase);
			if (songs.Count == 0) { ShowToast("NO SAVED SONGS YET"); return; }
			int index = currentSongPath == null ? -1 : songs.IndexOf(currentSongPath);
			index = (index + direction + songs.Count) % songs.Count;
			PlayLocalSong(songs[index]);
		}
		catch { }
	}

	private Panel notificationBell;

	private Panel BuildNotificationBell()
	{
		notificationBell = new Panel();
		notificationBell.Size = new Size(36, 36);
		notificationBell.Top = 12;
		notificationBell.BackColor = Color.Transparent;
		notificationBell.Cursor = Cursors.Hand;
		notificationBell.AccessibleName = "Notifications";
		notificationBell.Paint += delegate(object sender, PaintEventArgs e)
		{
			e.Graphics.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
			using (System.Drawing.Drawing2D.GraphicsPath path = Theme.Round(new Rectangle(0, 0, 35, 35), 10))
			{
				using (SolidBrush fill = new SolidBrush(Theme.Panel2)) e.Graphics.FillPath(fill, path);
				using (Pen border = new Pen(Theme.Border, 1f)) e.Graphics.DrawPath(border, path);
			}
			using (Pen pen = new Pen(Theme.Text, 1.8f))
			{
				pen.StartCap = System.Drawing.Drawing2D.LineCap.Round;
				pen.EndCap = System.Drawing.Drawing2D.LineCap.Round;
				e.Graphics.DrawArc(pen, 11, 8, 14, 14, 180, 180);
				e.Graphics.DrawLine(pen, 11, 15, 10, 23);
				e.Graphics.DrawLine(pen, 25, 15, 26, 23);
				e.Graphics.DrawLine(pen, 9, 23, 27, 23);
			}
			using (SolidBrush dot = new SolidBrush(Theme.Text))
			{
				e.Graphics.FillEllipse(dot, 16, 25, 4, 4);
			}
			if (Updater.UpdateAvailable)
			{
				using (SolidBrush brush = new SolidBrush(Theme.Accent))
					e.Graphics.FillEllipse(brush, 24, 3, 10, 10);
				using (Pen pen = new Pen(Theme.Bg, 1.5f))
					e.Graphics.DrawEllipse(pen, 24, 3, 10, 10);
			}
		};
		notificationBell.Click += delegate { ShowNotifications(); };
		Updater.OnUpdateAvailable = delegate
		{
			if (notificationBell != null) notificationBell.Invalidate();
			ShowToast("UPDATE AVAILABLE — TAP THE BELL");
		};
		return notificationBell;
	}

	private void ShowNotifications()
	{
		Form dialog = new Form();
		dialog.Text = "Notifications";
		dialog.Size = new Size(440, 300);
		dialog.StartPosition = FormStartPosition.CenterParent;
		dialog.BackColor = Theme.Bg;
		dialog.FormBorderStyle = FormBorderStyle.FixedDialog;
		dialog.MaximizeBox = false;
		dialog.MinimizeBox = false;
		Label title = new Label();
		title.Text = "🔔 Notifications";
		title.Font = Theme.Display(16f);
		title.ForeColor = Theme.Text;
		title.Location = new Point(24, 20);
		title.Size = new Size(380, 30);
		dialog.Controls.Add(title);
		Label body = new Label();
		body.Font = Theme.Body(11f);
		body.ForeColor = Theme.Muted;
		body.Location = new Point(24, 64);
		body.Size = new Size(390, 90);
		if (Updater.UpdateAvailable)
			body.Text = "🔴 Update available!\n\nYou're on SOWA v" + Updater.CurrentVersion.ToString(3) + ".\nSOWA v" + Updater.LatestVersion.ToString(3) + " is ready to install.";
		else if (Updater.LatestVersion != null)
			body.Text = "✅ You're up to date.\n\nYou're on SOWA v" + Updater.CurrentVersion.ToString(3) + " — that's the newest version.";
		else
			body.Text = "You're on SOWA v" + Updater.CurrentVersion.ToString(3) + ".\n\nTap Check to see if a newer update is out.";
		dialog.Controls.Add(body);
		GlowButton actionBtn = new GlowButton();
		actionBtn.Text = Updater.UpdateAvailable ? "⬇ UPDATE NOW" : "CHECK FOR UPDATES";
		actionBtn.AccentColor = Theme.Pink;
		actionBtn.Filled = true;
		actionBtn.Size = new Size(200, 40);
		actionBtn.Location = new Point(24, 190);
		actionBtn.Click += delegate
		{
			if (Updater.UpdateAvailable && Updater.LatestDownloadUrl != null)
			{
				dialog.Close();
				Updater.DownloadAndInstall(this, Updater.LatestDownloadUrl);
			}
			else
			{
				dialog.Close();
				Updater.CheckInBackground(this, true);
			}
		};
		dialog.Controls.Add(actionBtn);
		GlowButton closeBtn = new GlowButton();
		closeBtn.Text = "CLOSE";
		closeBtn.AccentColor = Theme.Pink;
		closeBtn.Filled = false;
		closeBtn.Size = new Size(110, 40);
		closeBtn.Location = new Point(240, 190);
		closeBtn.Click += delegate { dialog.Close(); };
		dialog.Controls.Add(closeBtn);
		dialog.ShowDialog(this);
	}

	private string LinkedAccountUser(string account)
	{
		try
		{
			string file = Path.Combine(DataDir, "linked-accounts.txt");
			if (!File.Exists(file)) return null;
			foreach (string line in File.ReadAllLines(file))
			{
				string[] parts = line.Split('|');
				if (parts.Length == 2 && parts[0] == account && parts[1].Trim().Length > 0) return parts[1].Trim();
			}
		}
		catch { }
		return null;
	}

	private void LinkAccount(string account, string url, GlowButton linkBtn, Label desc)
	{
		Form dialog = new Form();
		dialog.Text = "Link " + account;
		dialog.Size = new Size(460, 320);
		dialog.StartPosition = FormStartPosition.CenterParent;
		dialog.BackColor = Theme.Bg;
		dialog.FormBorderStyle = FormBorderStyle.FixedDialog;
		dialog.MaximizeBox = false;
		dialog.MinimizeBox = false;
		Label title = new Label();
		title.Text = "Link your " + account + " account";
		title.Font = Theme.Display(15f);
		title.ForeColor = Theme.Text;
		title.Location = new Point(24, 20);
		title.Size = new Size(400, 28);
		dialog.Controls.Add(title);
		Label body = new Label();
		body.Text = "1. Tap Open sign-in and log in to " + account + ".\n2. Come back here, type your username, tap Save link.\n\nSOWA never sees your password — sign-in happens on " + account + "'s own page.";
		body.Font = Theme.Body(10f);
		body.ForeColor = Theme.Muted;
		body.Location = new Point(24, 58);
		body.Size = new Size(410, 76);
		dialog.Controls.Add(body);
		GlowButton openBtn = new GlowButton();
		openBtn.Text = "OPEN " + account.ToUpperInvariant() + " SIGN-IN";
		openBtn.AccentColor = Theme.Pink;
		openBtn.Filled = false;
		openBtn.Size = new Size(240, 38);
		openBtn.Location = new Point(24, 142);
		openBtn.Click += delegate { OpenUrl(url); };
		dialog.Controls.Add(openBtn);
		TextBox userBox = new TextBox();
		userBox.Location = new Point(24, 196);
		userBox.Size = new Size(260, 32);
		userBox.Font = Theme.Body(11f);
		userBox.BackColor = Theme.Panel;
		userBox.ForeColor = Theme.Text;
		userBox.BorderStyle = BorderStyle.FixedSingle;
		string existing = LinkedAccountUser(account);
		if (existing != null) userBox.Text = existing;
		dialog.Controls.Add(userBox);
		GlowButton saveBtn = new GlowButton();
		saveBtn.Text = "✓ SAVE LINK";
		saveBtn.AccentColor = Theme.Pink;
		saveBtn.Filled = true;
		saveBtn.Size = new Size(140, 38);
		saveBtn.Location = new Point(24, 240);
		saveBtn.Click += delegate
		{
			string username = userBox.Text.Trim();
			if (username.Length == 0) { MessageBox.Show(dialog, "Type your " + account + " username first.", "SOWA", MessageBoxButtons.OK, MessageBoxIcon.Information); return; }
			try
			{
				Directory.CreateDirectory(DataDir);
				string file = Path.Combine(DataDir, "linked-accounts.txt");
				List<string> lines = new List<string>();
				if (File.Exists(file))
				{
					foreach (string line in File.ReadAllLines(file))
						if (!line.StartsWith(account + "|")) lines.Add(line);
				}
				lines.Add(account + "|" + username);
				File.WriteAllLines(file, lines.ToArray());
			}
			catch { }
			linkBtn.Text = "✓ LINKED";
			desc.Text = "Linked as " + username;
			ShowToast(account.ToUpperInvariant() + " LINKED ✓");
			dialog.Close();
		};
		dialog.Controls.Add(saveBtn);
		GlowButton unlinkBtn = new GlowButton();
		unlinkBtn.Text = "UNLINK";
		unlinkBtn.AccentColor = Theme.Pink;
		unlinkBtn.Filled = false;
		unlinkBtn.Size = new Size(110, 38);
		unlinkBtn.Location = new Point(180, 240);
		unlinkBtn.Click += delegate
		{
			try
			{
				string file = Path.Combine(DataDir, "linked-accounts.txt");
				if (File.Exists(file))
				{
					List<string> lines = new List<string>();
					foreach (string line in File.ReadAllLines(file))
						if (!line.StartsWith(account + "|")) lines.Add(line);
					File.WriteAllLines(file, lines.ToArray());
				}
			}
			catch { }
			linkBtn.Text = "LINK";
			desc.Text = "Link your " + account + " account";
			dialog.Close();
		};
		dialog.Controls.Add(unlinkBtn);
		dialog.ShowDialog(this);
	}
}
