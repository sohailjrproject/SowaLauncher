using System;
using System.Diagnostics;
using System.IO;
using System.Net;
using System.Reflection;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;

namespace PulseLauncher
{
	public static class Updater
	{
		public const string Repo = "sohailjrproject/sowalauncher";

		public static Version CurrentVersion
		{
			get { return Assembly.GetExecutingAssembly().GetName().Version; }
		}

		public static void CheckInBackground(Form owner, bool tellIfCurrent)
		{
			Thread thread = new Thread((ThreadStart)delegate
			{
				try
				{
					ServicePointManager.SecurityProtocol = SecurityProtocolType.Tls12;
					string json;
					using (WebClient client = new WebClient())
					{
						client.Headers[HttpRequestHeader.UserAgent] = "PULSE-Launcher";
						client.Headers[HttpRequestHeader.Accept] = "application/vnd.github+json";
						json = client.DownloadString("https://api.github.com/repos/" + Repo + "/releases/latest");
					}
					string tag = Regex.Match(json, "\"tag_name\"\\s*:\\s*\"v?([0-9.]+)\"").Groups[1].Value;
					string downloadUrl = null;
					foreach (Match m in Regex.Matches(json, "\"browser_download_url\"\\s*:\\s*\"([^\"]+)\""))
					{
						if (m.Groups[1].Value.EndsWith("PulseLauncher.exe", StringComparison.OrdinalIgnoreCase))
						{
							downloadUrl = m.Groups[1].Value;
							break;
						}
					}
					Version latest;
					if (tag.Length == 0 || downloadUrl == null || !Version.TryParse(tag, out latest))
					{
						if (tellIfCurrent) Notify(owner, "Couldn't check for updates right now.");
						return;
					}
					if (latest <= CurrentVersion)
					{
						if (tellIfCurrent) Notify(owner, "PULSE is up to date (v" + CurrentVersion.ToString(3) + ").");
						return;
					}
					owner.BeginInvoke((MethodInvoker)delegate
					{
						DialogResult result = MessageBox.Show(owner,
							"A new version of PULSE is available!\n\nYou have v" + CurrentVersion.ToString(3) + " — v" + latest.ToString(3) + " is ready.\n\nUpdate now? PULSE will restart by itself.",
							"PULSE Update", MessageBoxButtons.YesNo, MessageBoxIcon.Information);
						if (result == DialogResult.Yes)
						{
							DownloadAndInstall(owner, downloadUrl);
						}
					});
				}
				catch
				{
					if (tellIfCurrent) Notify(owner, "Couldn't check for updates right now.");
				}
			});
			thread.IsBackground = true;
			thread.Start();
		}

		private static void Notify(Form owner, string message)
		{
			try
			{
				owner.BeginInvoke((MethodInvoker)delegate
				{
					MessageBox.Show(owner, message, "PULSE Update", MessageBoxButtons.OK, MessageBoxIcon.Information);
				});
			}
			catch { }
		}

		private static void DownloadAndInstall(Form owner, string url)
		{
			Thread thread = new Thread((ThreadStart)delegate
			{
				try
				{
					string currentExe = Assembly.GetExecutingAssembly().Location;
					string folder = Path.GetDirectoryName(currentExe);
					string newExe = Path.Combine(folder, "PulseLauncher.new.exe");
					using (WebClient client = new WebClient())
					{
						client.Headers[HttpRequestHeader.UserAgent] = "PULSE-Launcher";
						client.DownloadFile(url, newExe);
					}
					if (!File.Exists(newExe) || new FileInfo(newExe).Length < 50000)
					{
						Notify(owner, "The update download didn't finish. Try again later.");
						return;
					}
					string script = Path.Combine(Path.GetTempPath(), "pulse-update.cmd");
					File.WriteAllText(script,
						"@echo off\r\n" +
						"timeout /t 1 /nobreak >nul\r\n" +
						"move /y \"" + newExe + "\" \"" + currentExe + "\" >nul\r\n" +
						"start \"\" \"" + currentExe + "\"\r\n" +
						"del \"%~f0\"\r\n");
					Process.Start(new ProcessStartInfo("cmd.exe", "/c \"" + script + "\"")
					{
						UseShellExecute = false,
						CreateNoWindow = true
					});
					owner.BeginInvoke((MethodInvoker)delegate { owner.Close(); });
				}
				catch
				{
					Notify(owner, "The update couldn't be installed. Try again later.");
				}
			});
			thread.IsBackground = true;
			thread.Start();
		}
	}
}
