using System.Windows;

namespace Glowbar;

/// <summary>Starts everything up, and shuts it all down again.</summary>
public partial class App : Application
{
    private readonly List<(EventWaitHandle Signal, RegisteredWaitHandle Wait)> _signals = [];
    private AppSettings _settings = new();
    private TaskbarStyler? _styler;
    private TrayIcon? _tray;
    private Window? _window;

    /// <summary>True once we're really closing, not just hiding in the tray.</summary>
    public bool IsExiting { get; private set; }

    protected override void OnStartup(StartupEventArgs e)
    {
        base.OnStartup(e);
        bool isRemoving = e.Args.Contains(Installer.RemoveArgument);
        bool isSetup = isRemoving || Installer.IsSetupCopy;
        if (!Listen(isSetup ? Installer.SetupSignal : Installer.OpenSignal, OpenWindow))
        {
            IsExiting = true;
            Shutdown();
            return;
        }

        if (isSetup)
        {
            _window = new SetupWindow(isRemoving);
            _window.Closed += (_, _) => Shutdown();
            OpenWindow();
            return;
        }

        Listen(Installer.CloseSignal, Quit);
        _settings = AppSettings.Load();
        _styler = new TaskbarStyler();
        var window = new MainWindow(this, _settings, _styler);
        _window = window;
        _tray = new TrayIcon(OpenWindow, window.UseNormalTaskbar, Quit);
        _styler.Apply(_settings.Look);
#if DEBUG
        if (e.Args.Contains("--quiet")) // for tests: a window that stays out of the way
        {
            (_window.Left, _window.Top, _window.WindowStartupLocation) = (-5000, 0, WindowStartupLocation.Manual);
            (_window.ShowActivated, _window.ShowInTaskbar) = (false, false);
            _window.Show();
            return;
        }
#endif
        if (!e.Args.Contains(AppSettings.StartedByWindows) || !_settings.StartHidden) OpenWindow();
    }

    /// <summary>
    /// Waits for a signal from another copy of Glowbar. If another copy is already waiting for the same one,
    /// this sends it the signal instead (so it shows its window) and returns false.
    /// </summary>
    private bool Listen(string name, Action action)
    {
        EventWaitHandle signal;
        bool isFirst;
        try
        {
            signal = new EventWaitHandle(false, EventResetMode.AutoReset, name, out isFirst);
        }
        catch (UnauthorizedAccessException)
        {
            MessageBox.Show("Glowbar is already open, but it was started as administrator. Look for its icon near the clock.", "Glowbar");
            return false;
        }
        if (!isFirst)
        {
            signal.Set();
            signal.Dispose();
            return false;
        }
        var wait = ThreadPool.RegisterWaitForSingleObject(signal,
            (_, _) => Dispatcher.BeginInvoke(action), null, Timeout.Infinite, executeOnlyOnce: false);
        _signals.Add((signal, wait));
        return true;
    }

    public void OpenWindow()
    {
        if (_window is null || IsExiting) return;
        _window.Show();
        if (_window.WindowState == WindowState.Minimized) _window.WindowState = WindowState.Normal;
        _window.Activate();
    }

    public void HideToTray()
    {
        _window?.Hide();
        if (_settings.HasShownTrayTip) return;
        _settings.HasShownTrayTip = true;
        _settings.Save();
        _tray?.ShowTip("Glowbar is still running", "It keeps your taskbar's look. Right-click this icon to exit.");
    }

    public async void Quit()
    {
        if (IsExiting) return;
        IsExiting = true;
        _window?.Hide();
        if (_styler is not null) await _styler.RestoreAsync();
        Shutdown();
    }

    // Windows is shutting down or signing out, so don't hide in the tray.
    protected override void OnSessionEnding(SessionEndingCancelEventArgs e)
    {
        IsExiting = true;
        base.OnSessionEnding(e);
    }

    protected override void OnExit(ExitEventArgs e)
    {
        foreach (var (signal, wait) in _signals)
        {
            wait.Unregister(null);
            signal.Dispose();
        }
        _tray?.Dispose();
        _styler?.Dispose();
        base.OnExit(e);
    }
}
