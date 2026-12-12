using System;
using System.Collections.Generic;
using System.Drawing;

namespace PulseLauncher;

public class LowEndProfile
{
	public LowEndTier Tier;

	public string Resolution = "1280x720";

	public int FrameRate = 30;

	public string UpscalerMode = "ultra performance";

	public string Sharpening = "0.4";

	public string TextureDetail = "2 levels down";

	public string StreamBudget = "1600";

	public string PipelineWait = "8";

	public string CompileThreads = "default";

	public string AudioReverb = "off";

	public bool WideScreen;

	public string Summary => Resolution + "  ·  FSR " + UpscalerMode + "  ·  " + FrameRate + " fps cap  ·  textures " + TextureDetail + "  ·  no frame generation";

	public Dictionary<string, string> OptionsValues()
	{
		Dictionary<string, string> dictionary = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
		dictionary["frame_rate"] = "default";
		dictionary["stream_budget"] = StreamBudget;
		dictionary["pipeline_wait"] = PipelineWait;
		dictionary["pipeline_hold"] = "drawn";
		dictionary["compile_threads"] = CompileThreads;
		dictionary["gpu_debug"] = "on";
		dictionary["audio_reverb"] = AudioReverb;
		dictionary["antilag2"] = "on";
		dictionary["game_taa"] = "auto";
		dictionary["xess_fg"] = "off";
		dictionary["fg_proxy"] = "off";
		dictionary["heap_first_lane"] = "default";
		dictionary["wave_lanes"] = "default";
		dictionary["no_live_quads"] = "default";
		dictionary["amd_leave_out"] = "default";
		dictionary["defer_discards"] = "off";
		dictionary["leave_out"] = "none";
		return dictionary;
	}

	public Dictionary<string, string> SettingsValues()
	{
		Dictionary<string, string> dictionary = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
		dictionary["resolution"] = Resolution;
		dictionary["borderless"] = "on";
		dictionary["frame_rate"] = FrameRate.ToString();
		dictionary["upscaler"] = "fsr";
		dictionary["upscaler_mode"] = UpscalerMode;
		dictionary["upscaler_sharpening"] = Sharpening;
		dictionary["frame_generation"] = "off";
		dictionary["frame_generator"] = "fsr";
		dictionary["texture_detail"] = TextureDetail;
		dictionary["motion_blur"] = "off";
		dictionary["antilag2"] = "on";
		dictionary["reflex"] = "off";
		return dictionary;
	}

	public static LowEndProfile Build(LowEndTier tier, HardwareInfo hw, Size screen)
	{
		LowEndProfile lowEndProfile = new LowEndProfile();
		lowEndProfile.Tier = tier;
		bool wideScreen = screen.Width > 0 && screen.Height > 0 && (double)screen.Width / (double)screen.Height >= 2.3;
		lowEndProfile.Resolution = "1920x1080";
		switch (tier)
		{
		case LowEndTier.Potato:
			lowEndProfile.FrameRate = 30;
			lowEndProfile.UpscalerMode = "ultra performance";
			lowEndProfile.Sharpening = "0.4";
			lowEndProfile.TextureDetail = "2 levels down";
			lowEndProfile.PipelineWait = "8";
			lowEndProfile.AudioReverb = "off";
			break;
		case LowEndTier.Low:
			lowEndProfile.FrameRate = 30;
			lowEndProfile.UpscalerMode = "performance";
			lowEndProfile.Sharpening = "0.2";
			lowEndProfile.TextureDetail = "1 level down";
			lowEndProfile.PipelineWait = "8";
			lowEndProfile.AudioReverb = "off";
			break;
		default:
			lowEndProfile.FrameRate = 60;
			lowEndProfile.UpscalerMode = "balanced";
			lowEndProfile.Sharpening = "off";
			lowEndProfile.TextureDetail = "1 level down";
			lowEndProfile.PipelineWait = "full";
			lowEndProfile.AudioReverb = "on";
			break;
		}
		lowEndProfile.WideScreen = wideScreen;
		lowEndProfile.StreamBudget = StreamBudgetFor(hw, tier);
		lowEndProfile.CompileThreads = ((hw.RamMb > 0 && hw.RamMb <= 12288) ? "default" : "max");
		return lowEndProfile;
	}

	private static string StreamBudgetFor(HardwareInfo hw, LowEndTier tier)
	{
		int num;
		if (hw.VramMb <= 0)
		{
			num = tier switch
			{
				LowEndTier.Low => 2048, 
				LowEndTier.Potato => 1536, 
				_ => 3072, 
			};
		}
		else
		{
			double num2 = ((tier == LowEndTier.Potato) ? 0.4 : 0.5);
			num = (int)Math.Round((double)hw.VramMb * num2);
			if (num > 3840)
			{
				num = 3840;
			}
			if (num < 1024)
			{
				num = 1024;
			}
			num = num / 64 * 64;
		}
		return num.ToString();
	}
}
