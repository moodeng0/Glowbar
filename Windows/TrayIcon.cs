using System.Windows;
using Forms = System.Windows.Forms;

namespace Glowbar;

/// <summary>The small icon near the clock, with its right-click menu.</summary>
public sealed class TrayIcon : IDisposable
{
    private readonly Forms.NotifyIcon _icon;

    public TrayIcon(Action open, Action useNormalTaskbar, Action exit)
    {
        var menu = new Forms.ContextMenuStrip();
        menu.Items.Add("Open Glowbar", null, (_, _) => open());
        menu.Items.Add("Use the normal taskbar", null, (_, _) => useNormalTaskbar());
        menu.Items.Add(new Forms.ToolStripSeparator());
        menu.Items.Add("Exit", null, (_, _) => exit());

        using var file = Application.GetResourceStream(new Uri("pack://application:,,,/Assets/logo.ico")).Stream;
        _icon = new Forms.NotifyIcon
        {
            Icon = new System.Drawing.Icon(file, Forms.SystemInformation.SmallIconSize),
            Text = "Glowbar",
            ContextMenuStrip = menu,
            Visible = true,
        };
        _icon.MouseClick += (_, e) => { if (e.Button == Forms.MouseButtons.Left) open(); };
    }

    public void ShowTip(string title, string text) => _icon.ShowBalloonTip(5000, title, text, Forms.ToolTipIcon.None);

    public void Dispose()
    {
        _icon.Visible = false;
        _icon.Dispose();
    }
}
