using System;
using System.IO;
using System.Text;
using System.Text.RegularExpressions;

namespace PulseLauncher;

public class LowEndDiagnosis
{
	public bool Ran;

	public bool DeviceMade;

	public bool EnhancedBarriersMissing;

	public bool ProxyLoaded;

	public bool Fatal;

	public bool FsrMismatch;

	public string FatalReason = "";

	public DateTime When;

	public string Headline
	{
		get
		{
			if (!Ran)
			{
				return "No run recorded yet — launch once and PULSE reads logs\\play.log.";
			}
			string text = ((When == DateTime.MinValue) ? "" : (When.ToString("HH:mm") + "  ·  "));
			if (EnhancedBarriersMissing && !ProxyLoaded)
			{
				return text + "BLOCKED — the driver reports no D3D12 Enhanced Barriers.\r\nTurn on the RX 500 PROXY below, then launch again.";
			}
			if (Fatal)
			{
				return text + "BLOCKED — " + FatalReason + ".\r\n" + (ProxyLoaded ? "The proxy loaded; read the tail of logs\\play.log for the next cause." : "On an RX 470/480/570/580/590, turn on the RX 500 PROXY below.");
			}
			if (DeviceMade)
			{
				return text + "D3D12 device made — the GPU was accepted" + (ProxyLoaded ? " (RX 500 proxy loaded)." : ".") + "\r\nFirst start compiles shaders: leave it alone for 15+ minutes.";
			}
			if (FsrMismatch)
			{
				return text + "FSR rejected the output resolution; the profile writes 1920x1080 to fix it.";
			}
			return text + "larp started; no GPU result in the log yet.";
		}
	}

	public bool Blocked
	{
		get
		{
			if (!Fatal)
			{
				if (EnhancedBarriersMissing)
				{
					return !ProxyLoaded;
				}
				return false;
			}
			return true;
		}
	}

	public static LowEndDiagnosis Read(string package)
	{
		LowEndDiagnosis lowEndDiagnosis = new LowEndDiagnosis();
		string path = Path.Combine(package, "logs");
		string path2 = Path.Combine(path, "play.log");
		string text = ReadShared(path2) + "\n" + ReadShared(Path.Combine(path, "play.log.err")) + "\n" + ReadShared(Path.Combine(path, "system.log"));
		try
		{
			if (File.Exists(path2))
			{
				lowEndDiagnosis.When = File.GetLastWriteTime(path2);
			}
		}
		catch
		{
		}
		lowEndDiagnosis.Ran = text.Trim().Length > 0;
		string text2 = StripAnsi(text);
		lowEndDiagnosis.DeviceMade = text2.IndexOf("host device: D3D12 device made", StringComparison.OrdinalIgnoreCase) >= 0;
		lowEndDiagnosis.EnhancedBarriersMissing = text2.IndexOf("skipping adapter without enhanced barriers", StringComparison.OrdinalIgnoreCase) >= 0 || text2.IndexOf("EnhancedBarriersSupported = false", StringComparison.OrdinalIgnoreCase) >= 0;
		lowEndDiagnosis.FsrMismatch = text2.IndexOf("maxUpscaleSize must be", StringComparison.OrdinalIgnoreCase) >= 0;
		if (text2.IndexOf("no D3D12 device", StringComparison.OrdinalIgnoreCase) >= 0)
		{
			lowEndDiagnosis.Fatal = true;
			lowEndDiagnosis.FatalReason = "larp could not create a D3D12 device";
		}
		if (text2.IndexOf("no host copy of the texture", StringComparison.OrdinalIgnoreCase) >= 0)
		{
			lowEndDiagnosis.Fatal = true;
			lowEndDiagnosis.FatalReason = "the renderer stopped on a texture it could not copy (WaterTarget)";
		}
		if (text2.IndexOf("host device: unsupported GPU", StringComparison.OrdinalIgnoreCase) >= 0)
		{
			lowEndDiagnosis.Fatal = true;
			lowEndDiagnosis.FatalReason = "the card lacks a feature this layer requires (ray tracing)";
		}
		lowEndDiagnosis.ProxyLoaded = ProxySaid(lowEndDiagnosis.When);
		return lowEndDiagnosis;
	}

	private static bool ProxySaid(DateTime runTime)
	{
		try
		{
			string path = Path.Combine(Path.GetTempPath(), "fz6-proxy.log");
			if (!File.Exists(path))
			{
				return false;
			}
			DateTime lastWriteTime = File.GetLastWriteTime(path);
			if (runTime != DateTime.MinValue && lastWriteTime < runTime.AddMinutes(-3.0))
			{
				return false;
			}
			string text = ReadShared(path);
			return text.IndexOf("EB: emulation installed", StringComparison.OrdinalIgnoreCase) >= 0 || text.IndexOf("proxy loaded", StringComparison.OrdinalIgnoreCase) >= 0;
		}
		catch
		{
			return false;
		}
	}

	private static string ReadShared(string path)
	{
		try
		{
			if (!File.Exists(path))
			{
				return "";
			}
			using FileStream stream = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete);
			const long maxBytes = 512 * 1024;
			if (stream.Length > maxBytes)
			{
				stream.Seek(-maxBytes, SeekOrigin.End);
			}
			using StreamReader streamReader = new StreamReader(stream, Encoding.UTF8, detectEncodingFromByteOrderMarks: true);
			return streamReader.ReadToEnd();
		}
		catch
		{
			return "";
		}
	}

	private static string StripAnsi(string text)
	{
		try
		{
			return Regex.Replace(text, "\\x1B\\[[0-9;?]*[A-Za-z]", "");
		}
		catch
		{
			return text;
		}
	}
}
