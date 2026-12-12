using System;
using System.IO;
using System.Windows.Forms;

namespace PulseLauncher;

internal static class Program
{
	[STAThread]
	private static void Main(string[] args)
	{
		try
		{
			Application.EnableVisualStyles();
			Application.SetCompatibleTextRenderingDefault(false);
			Application.ThreadException += delegate(object sender, System.Threading.ThreadExceptionEventArgs e)
			{
				ReportCrash(e.Exception);
			};
			AppDomain.CurrentDomain.UnhandledException += delegate(object sender, UnhandledExceptionEventArgs e)
			{
				ReportCrash(e.ExceptionObject as Exception);
			};
			foreach (string a in args)
			{
				if (string.Equals(a, "/launch", StringComparison.OrdinalIgnoreCase) || string.Equals(a, "-launch", StringComparison.OrdinalIgnoreCase) || string.Equals(a, "--launch", StringComparison.OrdinalIgnoreCase))
				{
					LauncherForm.AutoLaunch = true;
					LauncherForm.OpenLowEnd = true;
					break;
				}
				if (string.Equals(a, "/lowend", StringComparison.OrdinalIgnoreCase) || string.Equals(a, "--lowend", StringComparison.OrdinalIgnoreCase))
				{
					LauncherForm.OpenLowEnd = true;
				}
			}
			Application.Run(new LauncherForm());
		}
		catch (Exception ex)
		{
			ReportCrash(ex);
		}
	}

	private static void ReportCrash(Exception ex)
	{
		string message = ex == null ? "Unknown error" : ex.ToString();
		string logPath = "";
		try
		{
			string dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "PulseLauncher");
			Directory.CreateDirectory(dir);
			logPath = Path.Combine(dir, "crash.log");
			File.WriteAllText(logPath, DateTime.Now.ToString("yyyy-MM-dd HH:mm:ss") + "\r\n" + message);
		}
		catch
		{
		}
		try
		{
			MessageBox.Show("PULSE could not start.\n\n" + (ex == null ? "Unknown error" : ex.Message) + (logPath.Length > 0 ? "\n\nCrash log:\n" + logPath : ""), "PULSE", MessageBoxButtons.OK, MessageBoxIcon.Error);
		}
		catch
		{
		}
	}
}
