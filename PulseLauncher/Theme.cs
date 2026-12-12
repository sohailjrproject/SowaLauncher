using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Collections.Generic;
using System.IO;

namespace PulseLauncher;

public static class Theme
{
	public static readonly Color Bg = Color.FromArgb(16, 17, 21);

	public static readonly Color Sidebar = Color.FromArgb(20, 21, 27);

	public static readonly Color Panel = Color.FromArgb(28, 30, 38);

	public static readonly Color Panel2 = Color.FromArgb(38, 41, 52);

	public static readonly Color Card = Color.FromArgb(26, 28, 36);

	public static readonly Color CardHover = Color.FromArgb(33, 36, 46);

	public static readonly Color Border = Color.FromArgb(52, 55, 68);

	public static readonly Color BorderStrong = Color.FromArgb(82, 86, 104);

	public static readonly Color Text = Color.FromArgb(245, 246, 250);

	public static readonly Color Muted = Color.FromArgb(154, 158, 170);

	public static readonly Color Pink = Color.FromArgb(124, 92, 255);

	public static readonly Color Violet = Color.FromArgb(88, 64, 200);

	public static readonly Color Cyan = Color.FromArgb(96, 200, 250);

	public static readonly Color Gold = Color.FromArgb(255, 201, 71);

	public static readonly Color Green = Color.FromArgb(52, 199, 123);

	public static readonly Color Red = Color.FromArgb(255, 84, 104);

	public static readonly Color FocusRing = Color.FromArgb(124, 92, 255);

	public static readonly Color Ink = Color.FromArgb(6, 8, 15);

	private static FontFamily orbitronFamily;

	private static PrivateFontCollection orbitronCollection;

	private static bool orbitronTried;

	private static readonly Dictionary<string, Font> FontCache = new Dictionary<string, Font>();

	public static Font Body(float size)
	{
		return Body(size, FontStyle.Regular);
	}

	public static Font Body(float size, FontStyle style)
	{
		return CachedFont("body|" + size + "|" + (int)style, delegate { return new Font("Segoe UI", size, style, GraphicsUnit.Point); });
	}

	private static Font CachedFont(string key, Func<Font> create)
	{
		Font font;
		if (!FontCache.TryGetValue(key, out font))
		{
			font = create();
			FontCache[key] = font;
		}
		return font;
	}

	private static FontFamily GetOrbitronFamily()
	{
		if (orbitronTried)
		{
			return orbitronFamily;
		}
		orbitronTried = true;
		try
		{
			string text = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "PulseLauncher", "fonts");
			string text2 = Path.Combine(text, "Orbitron-Bold.ttf");
			using (Stream stream = typeof(Theme).Assembly.GetManifestResourceStream("Orbitron-Bold.ttf"))
			{
				if (stream == null)
				{
					return null;
				}
				if (!File.Exists(text2) || new FileInfo(text2).Length != stream.Length)
				{
					Directory.CreateDirectory(text);
					string text3 = text2 + ".new";
					using (FileStream fileStream = File.Create(text3))
					{
						byte[] array = new byte[65536];
						int count;
						while ((count = stream.Read(array, 0, array.Length)) > 0)
						{
							fileStream.Write(array, 0, count);
						}
					}
					if (File.Exists(text2))
					{
						File.Delete(text2);
					}
					File.Move(text3, text2);
				}
			}
			orbitronCollection = new PrivateFontCollection();
			orbitronCollection.AddFontFile(text2);
			if (orbitronCollection.Families.Length > 0)
			{
				orbitronFamily = orbitronCollection.Families[0];
			}
		}
		catch
		{
			orbitronFamily = null;
		}
		return orbitronFamily;
	}

	public static Font Display(float size)
	{
		return CachedFont("display|" + size, delegate { return new Font("Segoe UI Semibold", size, FontStyle.Bold, GraphicsUnit.Point); });
	}

	private static double Luminance(Color c)
	{
		double[] array = new double[3]
		{
			(double)(int)c.R / 255.0,
			(double)(int)c.G / 255.0,
			(double)(int)c.B / 255.0
		};
		for (int i = 0; i < array.Length; i++)
		{
			array[i] = ((array[i] <= 0.03928) ? (array[i] / 12.92) : Math.Pow((array[i] + 0.055) / 1.055, 2.4));
		}
		return 0.2126 * array[0] + 0.7152 * array[1] + 0.0722 * array[2];
	}

	public static double ContrastRatio(Color a, Color b)
	{
		double val = Luminance(a);
		double val2 = Luminance(b);
		double num = Math.Max(val, val2);
		double num2 = Math.Min(val, val2);
		return (num + 0.05) / (num2 + 0.05);
	}

	public static Color ScaleColor(Color c, double factor)
	{
		return Color.FromArgb(Clamp((int)Math.Round((double)(int)c.R * factor)), Clamp((int)Math.Round((double)(int)c.G * factor)), Clamp((int)Math.Round((double)(int)c.B * factor)));
	}

	public static Color MixColor(Color a, Color b, double t)
	{
		return Color.FromArgb(Clamp((int)Math.Round((double)(int)a.R + (double)(b.R - a.R) * t)), Clamp((int)Math.Round((double)(int)a.G + (double)(b.G - a.G) * t)), Clamp((int)Math.Round((double)(int)a.B + (double)(b.B - a.B) * t)));
	}

	private static int Clamp(int v)
	{
		if (v >= 0)
		{
			if (v <= 255)
			{
				return v;
			}
			return 255;
		}
		return 0;
	}

	public static void FilledColors(Color accent, bool hover, bool down, out Color top, out Color bottom, out Color textColor)
	{
		Color color = accent;
		for (int i = 0; i < 6; i++)
		{
			if (!(ContrastRatio(Color.White, color) < 4.7))
			{
				break;
			}
			color = ScaleColor(color, 0.93);
		}
		if (ContrastRatio(Color.White, color) >= 4.7)
		{
			textColor = Color.White;
			top = color;
			bottom = ScaleColor(color, 0.84);
			if (hover && !down)
			{
				double[] array = new double[3] { 0.05, 0.1, 0.15 };
				double[] array2 = array;
				foreach (double t in array2)
				{
					Color color2 = MixColor(color, Color.White, t);
					if (!(ContrastRatio(Color.White, color2) >= 4.55))
					{
						break;
					}
					top = color2;
				}
			}
		}
		else
		{
			textColor = Ink;
			top = MixColor(accent, Color.White, (hover && !down) ? 0.22 : 0.1);
			bottom = ScaleColor(accent, (hover && !down) ? 0.96 : 0.88);
			for (int k = 0; k < 6; k++)
			{
				if (!(ContrastRatio(textColor, bottom) < 4.55))
				{
					break;
				}
				bottom = MixColor(bottom, Color.White, 0.06);
			}
		}
		if (down)
		{
			top = ScaleColor(top, 0.9);
			bottom = ScaleColor(bottom, 0.9);
		}
	}

	public static Color EnsureOnDark(Color c, Color bg, double minRatio)
	{
		Color color = c;
		for (int i = 0; i < 10; i++)
		{
			if (!(ContrastRatio(color, bg) < minRatio))
			{
				break;
			}
			color = MixColor(color, Color.White, 0.12);
		}
		if (!(ContrastRatio(color, bg) >= minRatio))
		{
			return Text;
		}
		return color;
	}

	public static GraphicsPath Round(Rectangle r, int radius)
	{
		GraphicsPath graphicsPath = new GraphicsPath();
		int num = radius * 2;
		if (num <= 0)
		{
			graphicsPath.AddRectangle(r);
			return graphicsPath;
		}
		if (num > r.Width)
		{
			num = r.Width;
		}
		if (num > r.Height)
		{
			num = r.Height;
		}
		graphicsPath.AddArc(r.X, r.Y, num, num, 180f, 90f);
		graphicsPath.AddArc(r.Right - num, r.Y, num, num, 270f, 90f);
		graphicsPath.AddArc(r.Right - num, r.Bottom - num, num, num, 0f, 90f);
		graphicsPath.AddArc(r.X, r.Bottom - num, num, num, 90f, 90f);
		graphicsPath.CloseFigure();
		return graphicsPath;
	}

	public static Color Alpha(Color c, int alpha)
	{
		return Color.FromArgb(Math.Max(0, Math.Min(255, alpha)), c.R, c.G, c.B);
	}
}
