using System;
using System.Runtime.InteropServices;
using System.Windows.Forms;

namespace PulseLauncher;

internal static class Win32
{
	[DllImport("user32.dll")]
	public static extern bool ReleaseCapture();

	[DllImport("user32.dll", CharSet = CharSet.Auto)]
	public static extern IntPtr SendMessage(IntPtr hWnd, int msg, IntPtr wParam, IntPtr lParam);

	[DllImport("user32.dll", CharSet = CharSet.Unicode)]
	public static extern IntPtr SendMessage(IntPtr hWnd, int msg, IntPtr wParam, string lParam);

	public static void DragWindow(Form form)
	{
		ReleaseCapture();
		SendMessage(form.Handle, 161, (IntPtr)2, IntPtr.Zero);
	}

	public static void SetCue(TextBox box, string text)
	{
		SendMessage(box.Handle, 5377, (IntPtr)1, text);
	}
}
