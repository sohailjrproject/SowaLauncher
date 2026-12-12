using System;
using System.Runtime.InteropServices;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace PulseLauncher;

public class HardwareInfo
{
	[StructLayout(LayoutKind.Sequential)]
	private class MEMORYSTATUSEX
	{
		public uint dwLength = (uint)Marshal.SizeOf(typeof(MEMORYSTATUSEX));

		public uint dwMemoryLoad;

		public ulong ullTotalPhys;

		public ulong ullAvailPhys;

		public ulong ullTotalPageFile;

		public ulong ullAvailPageFile;

		public ulong ullTotalVirtual;

		public ulong ullAvailVirtual;

		public ulong ullAvailExtendedVirtual;
	}

	private const string DisplayClass = "SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}";

	public string Gpu = "Unknown graphics card";

	public string Driver = "";

	public int VramMb;

	public int RamMb;

	public int Cores;

	public bool HasGpu
	{
		get
		{
			if (VramMb <= 0)
			{
				if (Gpu != null)
				{
					return Gpu != "Unknown graphics card";
				}
				return false;
			}
			return true;
		}
	}

	public bool WeakGpu
	{
		get
		{
			if (string.IsNullOrEmpty(Gpu))
			{
				return false;
			}
			return Regex.IsMatch(Gpu, "(?i)(RX\\s?4[0-9]{2}|RX\\s?5[0-9]{2}|GTX\\s?(6|7|8|9)[0-9]{2}|GTX\\s?10[0-9]{2}|GTX\\s?16[0-9]{2}|MX\\s?[0-9]{3}|R9\\s|R7\\s|HD\\s?[0-9]{4}|Vega\\s?[0-9]+|FirePro|UHD Graphics|HD Graphics|Iris|Radeon\\(TM\\) Graphics|Radeon Graphics)");
		}
	}

	public bool NoEnhancedBarriers
	{
		get
		{
			if (string.IsNullOrEmpty(Gpu))
			{
				return false;
			}
			return Regex.IsMatch(Gpu, "(?i)(RX\\s?4[0-9]{2}|RX\\s?5[0-9]{2}|R9\\s?(2|3|4|5|F)|R7\\s?[23][0-9]{2}|HD\\s?7[0-9]{3}|HD\\s?8[0-9]{3}|FirePro)");
		}
	}

	public string VramText
	{
		get
		{
			if (VramMb <= 0)
			{
				return "unknown";
			}
			return ((double)VramMb / 1024.0).ToString("0.#") + " GB";
		}
	}

	public string RamText
	{
		get
		{
			if (RamMb <= 0)
			{
				return "unknown";
			}
			return ((double)RamMb / 1024.0).ToString("0.#") + " GB";
		}
	}

	public bool UseSeriesS => VramMb > 0 && VramMb < 11264;

	public LowEndTier RecommendTier()
	{
		int vramMb = VramMb;
		int ramMb = RamMb;
		LowEndTier lowEndTier = (((vramMb <= 0 || vramMb > 4096) && (ramMb <= 0 || ramMb > 8192)) ? (((vramMb > 0 && vramMb <= 6144) || (ramMb > 0 && ramMb <= 12288)) ? LowEndTier.Low : LowEndTier.Balanced) : LowEndTier.Potato);
		if (lowEndTier == LowEndTier.Balanced && WeakGpu)
		{
			lowEndTier = LowEndTier.Low;
		}
		return lowEndTier;
	}

	public static HardwareInfo Detect()
	{
		HardwareInfo hardwareInfo = new HardwareInfo();
		hardwareInfo.RamMb = (int)(GetTotalRamBytes() / 1048576);
		hardwareInfo.Cores = Environment.ProcessorCount;
		string text = null;
		string driver = "";
		int num = 0;
		bool flag = true;
		try
		{
			using RegistryKey registryKey = Registry.LocalMachine.OpenSubKey("SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e968-e325-11ce-bfc1-08002be10318}");
			if (registryKey != null)
			{
				string[] subKeyNames = registryKey.GetSubKeyNames();
				foreach (string text2 in subKeyNames)
				{
					if (!Regex.IsMatch(text2, "^[0-9]{4}$"))
					{
						continue;
					}
					using RegistryKey registryKey2 = registryKey.OpenSubKey(text2);
					if (registryKey2 == null)
					{
						continue;
					}
					object value = registryKey2.GetValue("DriverDesc");
					if (value == null)
					{
						continue;
					}
					string text3 = Convert.ToString(value);
					if (!string.IsNullOrEmpty(text3) && !Regex.IsMatch(text3, "(?i)basic display|basic render|remote display|virtual|mirror driver"))
					{
						int num2 = ReadVramMb(registryKey2);
						bool flag2 = Regex.IsMatch(text3, "(?i)Intel\\(R\\) (UHD|HD|Iris)|Radeon\\(TM\\) Graphics|^AMD Radeon Graphics$|Radeon(\\(TM\\))? [0-9]+M|Vega [0-9]+ Graphics|APU");
						if (text == null || (flag && !flag2) || (flag == flag2 && num2 > num))
						{
							text = text3;
							num = num2;
							flag = flag2;
							object value2 = registryKey2.GetValue("DriverVersion");
							driver = ((value2 == null) ? "" : Convert.ToString(value2));
						}
					}
				}
			}
		}
		catch
		{
		}
		if (text != null)
		{
			hardwareInfo.Gpu = text;
			hardwareInfo.VramMb = num;
			hardwareInfo.Driver = driver;
		}
		return hardwareInfo;
	}

	private static int ReadVramMb(RegistryKey key)
	{
		object value = key.GetValue("HardwareInformation.qwMemorySize");
		if (value == null)
		{
			value = key.GetValue("HardwareInformation.MemorySize");
		}
		if (value == null)
		{
			return 0;
		}
		ulong num = 0uL;
		if (value is byte[] array)
		{
			if (array.Length >= 8)
			{
				num = BitConverter.ToUInt64(array, 0);
			}
			else if (array.Length >= 4)
			{
				num = BitConverter.ToUInt32(array, 0);
			}
		}
		else
		{
			try
			{
				num = Convert.ToUInt64(value);
			}
			catch
			{
				return 0;
			}
		}
		if (num == 0)
		{
			return 0;
		}
		long num2 = (long)(num / 1048576);
		if (num2 <= 262144)
		{
			return (int)num2;
		}
		return 0;
	}

	[DllImport("kernel32.dll", SetLastError = true)]
	private static extern bool GlobalMemoryStatusEx([In][Out] MEMORYSTATUSEX buffer);

	public static ulong GetTotalRamBytes()
	{
		try
		{
			MEMORYSTATUSEX mEMORYSTATUSEX = new MEMORYSTATUSEX();
			if (GlobalMemoryStatusEx(mEMORYSTATUSEX))
			{
				return mEMORYSTATUSEX.ullTotalPhys;
			}
		}
		catch
		{
		}
		return 0uL;
	}
}
