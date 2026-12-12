using System;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Windows.Forms;
using Microsoft.Win32;

namespace SowaSetup
{
	static class Program
	{
		static string InstallDir
		{
			get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Programs", "SOWA Launcher"); }
		}

		[STAThread]
		static void Main(string[] args)
		{
			Application.EnableVisualStyles();
			Application.SetCompatibleTextRenderingDefault(false);
			if (args.Length > 0 && args[0] == "/uninstall")
			{
				Uninstall();
				return;
			}
			Application.Run(new SetupForm());
		}

		public static void Install(bool desktopShortcut, bool launchAfter)
		{
			Directory.CreateDirectory(InstallDir);
			string exePath = Path.Combine(InstallDir, "SowaLauncher.exe");
			using (Stream stream = Assembly.GetExecutingAssembly().GetManifestResourceStream("SowaLauncher.exe"))
			using (FileStream file = File.Create(exePath))
			{
				stream.CopyTo(file);
			}
			string uninstaller = Path.Combine(InstallDir, "Uninstall.exe");
			try { File.Copy(Assembly.GetExecutingAssembly().Location, uninstaller, true); } catch { }
			string startMenu = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.StartMenu), "Programs", "SOWA Launcher.lnk");
			CreateShortcut(startMenu, exePath, InstallDir);
			if (desktopShortcut)
			{
				string desktop = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "SOWA Launcher.lnk");
				CreateShortcut(desktop, exePath, InstallDir);
			}
			using (RegistryKey key = Registry.CurrentUser.CreateSubKey(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\SowaLauncher"))
			{
				key.SetValue("DisplayName", "SOWA Launcher");
				key.SetValue("DisplayVersion", "13.1.0");
				key.SetValue("Publisher", "SOWA");
				key.SetValue("InstallLocation", InstallDir);
				key.SetValue("DisplayIcon", exePath);
				key.SetValue("UninstallString", "\"" + uninstaller + "\" /uninstall");
				key.SetValue("NoModify", 1);
				key.SetValue("NoRepair", 1);
			}
			if (launchAfter) Process.Start(exePath);
		}

		static void CreateShortcut(string path, string target, string workDir)
		{
			try
			{
				Type shellType = Type.GetTypeFromProgID("WScript.Shell");
				object shell = Activator.CreateInstance(shellType);
				object shortcut = shellType.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, shell, new object[] { path });
				Type t = shortcut.GetType();
				t.InvokeMember("TargetPath", BindingFlags.SetProperty, null, shortcut, new object[] { target });
				t.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, shortcut, new object[] { workDir });
				t.InvokeMember("Description", BindingFlags.SetProperty, null, shortcut, new object[] { "SOWA Launcher" });
				t.InvokeMember("Save", BindingFlags.InvokeMethod, null, shortcut, null);
			}
			catch { }
		}

		static void Uninstall()
		{
			if (MessageBox.Show("Uninstall SOWA Launcher?\n\nYour games, music and profile data will stay saved.", "SOWA Launcher", MessageBoxButtons.YesNo, MessageBoxIcon.Question) != DialogResult.Yes) return;
			try { File.Delete(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.StartMenu), "Programs", "SOWA Launcher.lnk")); } catch { }
			try { File.Delete(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "SOWA Launcher.lnk")); } catch { }
			try { Registry.CurrentUser.DeleteSubKeyTree(@"Software\Microsoft\Windows\CurrentVersion\Uninstall\SowaLauncher"); } catch { }
			try { File.Delete(Path.Combine(InstallDir, "SowaLauncher.exe")); } catch { }
			MessageBox.Show("SOWA Launcher was uninstalled.", "SOWA Launcher", MessageBoxButtons.OK, MessageBoxIcon.Information);
			try
			{
				Process.Start(new ProcessStartInfo("cmd.exe", "/c timeout /t 1 /nobreak >nul & rmdir /s /q \"" + InstallDir + "\"")
				{ UseShellExecute = false, CreateNoWindow = true });
			}
			catch { }
		}
	}

	class SetupForm : Form
	{
		public SetupForm()
		{
			Text = "SOWA Launcher Setup";
			Size = new Size(520, 380);
			StartPosition = FormStartPosition.CenterScreen;
			BackColor = Color.FromArgb(12, 12, 12);
			FormBorderStyle = FormBorderStyle.FixedDialog;
			MaximizeBox = false;
			Label title = new Label();
			title.Text = "Install SOWA Launcher";
			title.Font = new Font("Segoe UI", 20f, FontStyle.Bold);
			title.ForeColor = Color.White;
			title.Location = new Point(32, 28);
			title.Size = new Size(440, 38);
			Controls.Add(title);
			Label body = new Label();
			body.Text = "Your games, store, music and profile — everything in one place.\n\nSOWA will install for your user account (no admin needed) and add a Start Menu shortcut. It updates itself after that.";
			body.Font = new Font("Segoe UI", 11f);
			body.ForeColor = Color.FromArgb(170, 170, 170);
			body.Location = new Point(32, 84);
			body.Size = new Size(440, 84);
			Controls.Add(body);
			CheckBox desktop = new CheckBox();
			desktop.Text = "Create a desktop shortcut";
			desktop.Checked = true;
			desktop.Font = new Font("Segoe UI", 11f);
			desktop.ForeColor = Color.White;
			desktop.Location = new Point(32, 184);
			desktop.Size = new Size(320, 28);
			Controls.Add(desktop);
			CheckBox launch = new CheckBox();
			launch.Text = "Launch SOWA when setup finishes";
			launch.Checked = true;
			launch.Font = new Font("Segoe UI", 11f);
			launch.ForeColor = Color.White;
			launch.Location = new Point(32, 216);
			launch.Size = new Size(360, 28);
			Controls.Add(launch);
			Button install = new Button();
			install.Text = "Install";
			install.Font = new Font("Segoe UI", 12f, FontStyle.Bold);
			install.BackColor = Color.FromArgb(230, 120, 94);
			install.ForeColor = Color.White;
			install.FlatStyle = FlatStyle.Flat;
			install.FlatAppearance.BorderSize = 0;
			install.Size = new Size(160, 46);
			install.Location = new Point(32, 272);
			install.Click += delegate
			{
				install.Enabled = false;
				install.Text = "Installing…";
				try
				{
					Program.Install(desktop.Checked, launch.Checked);
					MessageBox.Show(this, "SOWA Launcher is installed! 🎉\n\nFind it in your Start Menu or on your desktop.", "SOWA Launcher Setup", MessageBoxButtons.OK, MessageBoxIcon.Information);
					Close();
				}
				catch (Exception ex)
				{
					MessageBox.Show(this, "Install failed: " + ex.Message, "SOWA Launcher Setup", MessageBoxButtons.OK, MessageBoxIcon.Hand);
					install.Enabled = true;
					install.Text = "Install";
				}
			};
			Controls.Add(install);
			Button cancel = new Button();
			cancel.Text = "Cancel";
			cancel.Font = new Font("Segoe UI", 12f);
			cancel.BackColor = Color.FromArgb(38, 38, 38);
			cancel.ForeColor = Color.White;
			cancel.FlatStyle = FlatStyle.Flat;
			cancel.FlatAppearance.BorderSize = 0;
			cancel.Size = new Size(120, 46);
			cancel.Location = new Point(208, 272);
			cancel.Click += delegate { Close(); };
			Controls.Add(cancel);
		}
	}
}
