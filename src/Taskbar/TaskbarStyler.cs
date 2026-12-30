using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Windows.Interop;
using System.Windows.Threading;

namespace Glowbar;

public enum TaskbarState { Normal, Working, On, Failed, StoppedToBeSafe }

/// <summary>
/// Changes the real taskbar, on every screen, and puts the look back when Windows makes a new one.
/// Use it from the window's thread.
/// </summary>
public sealed class TaskbarStyler : IDisposable
{
    /// <summary>Older versions have a different taskbar, which the helper doesn't know.</summary>
    public static readonly bool IsSupported = OperatingSystem.IsWindowsVersionAtLeast(10, 0, 22621);

    private const int MostTries = 5;
    private const int MostRestarts = 3;
    private static readonly TimeSpan RestartWindow = TimeSpan.FromMinutes(5);

    private readonly TaskbarHelper _helper = new();
    private readonly HwndSource _listener;
    private readonly DispatcherTimer _check;
    private readonly uint _taskbarCreated = RegisterWindowMessage("TaskbarCreated");
    private readonly List<DateTime> _restarts = [];

    private TaskbarLook _look = TaskbarLook.Normal;
    private IntPtr[] _bars = [];
    private int _explorer, _tries;
    private bool _isDrawn, _isChanged, _lookAgain, _isWorking, _workAgain;

    public TaskbarStyler()
    {
        // A window nobody sees. Windows tells every window when there's a new taskbar or the screens change.
        _listener = new HwndSource(new HwndSourceParameters("Glowbar listener") { WindowStyle = unchecked((int)0x80000000), Width = 0, Height = 0 });
        _listener.AddHook(OnMessage);
        _check = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2) };
        _check.Tick += (_, _) => Check();
    }

    public event Action<TaskbarState>? StateChanged;

    public TaskbarState State { get; private set; } = TaskbarState.Normal;

    /// <summary>Changes the taskbar.</summary>
    public void Apply(TaskbarLook look)
    {
        _look = look;
        _tries = 0;
        _isDrawn = false;
        if (State == TaskbarState.StoppedToBeSafe) _restarts.Clear(); // you asked for it, so try again
        _check.IsEnabled = look.Style != TaskbarStyle.Windows && IsSupported;
        _ = WorkAsync();
    }

    /// <summary>Puts the normal Windows taskbar back.</summary>
    public async Task RestoreAsync()
    {
        _look = _look with { Style = TaskbarStyle.Windows };
        _check.Stop();
        while (_isWorking) await Task.Delay(20);
        await WorkAsync();
    }

    // ---- Doing it ----

    private async Task WorkAsync()
    {
        if (_isWorking)
        {
            _workAgain = true;
            return;
        }
        _isWorking = true;
        try
        {
            do
            {
                _workAgain = false;
                if (_look.Style == TaskbarStyle.Windows) await PutBackAsync();
                else await DrawAsync();
            }
            while (_workAgain);
        }
        finally
        {
            _isWorking = false;
        }
    }

    private async Task PutBackAsync()
    {
        if (_isChanged) await _helper.DrawAsync(_look, _explorer, HelperPath());
        _isDrawn = _isChanged = false;
        Report(TaskbarState.Normal);
    }

    private async Task DrawAsync()
    {
        if (!IsSupported)
        {
            Report(TaskbarState.Failed);
            return;
        }
        _bars = FindBars();
        if (_bars.Length == 0) return; // Explorer is restarting. Check() tries again.
        GetWindowThreadProcessId(_bars[0], out _explorer);

        if (!_isDrawn) Report(TaskbarState.Working);
        bool lookAgain = _lookAgain;
        _lookAgain = false;
        _tries++;
        int reached = 0;
        try
        {
            _isChanged = true;
            reached = await _helper.DrawAsync(_look, _explorer, HelperPath(), lookAgain);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            // Couldn't put the helper on the disk. It counts as a failed try.
        }

        bool isLastTry = _tries >= MostTries;
        if (reached >= _bars.Length || (reached > 0 && isLastTry))
        {
            _isDrawn = true;
            _tries = 0;
            Report(TaskbarState.On);
            return;
        }
        // The helper can be too early: after a restart, Explorer may not have drawn the taskbar yet. Check() tries again.
        _lookAgain = true;
        if (!isLastTry) return;
        _check.Stop();
        Report(TaskbarState.Failed);
    }

    // Looks every two seconds whether Windows made a new taskbar without telling us.
    private void Check()
    {
        if (_look.Style == TaskbarStyle.Windows || _isWorking) return;
        var bars = FindBars();
        if (bars.Length == 0) return;
        GetWindowThreadProcessId(bars[0], out int explorer);
        if (_explorer != 0 && explorer != _explorer)
        {
            OnExplorerRestarted();
            if (State == TaskbarState.StoppedToBeSafe) return;
        }
        else if (_isDrawn && bars.SequenceEqual(_bars))
        {
            return;
        }
        _ = WorkAsync();
    }

    private void OnExplorerRestarted()
    {
        _explorer = 0;
        _bars = [];
        _isDrawn = _isChanged = _lookAgain = false;
        _tries = 0;

        // If Explorer keeps closing, we might be the reason. Leave the taskbar alone until someone clicks Apply again.
        var now = DateTime.UtcNow;
        _restarts.RemoveAll(t => now - t > RestartWindow);
        _restarts.Add(now);
        if (_restarts.Count < MostRestarts) return;
        _check.Stop();
        Report(TaskbarState.StoppedToBeSafe);
    }

    private void Report(TaskbarState state)
    {
        if (State == state) return;
        State = state;
        StateChanged?.Invoke(state);
    }

    // ---- Finding things ----

    /// <summary>The main taskbar first, then the ones on your other screens.</summary>
    private static IntPtr[] FindBars()
    {
        var main = FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null);
        if (main == IntPtr.Zero) return [];
        var bars = new List<IntPtr> { main };
        for (var next = IntPtr.Zero; (next = FindWindowEx(IntPtr.Zero, next, "Shell_SecondaryTrayWnd", null)) != IntPtr.Zero;)
            bars.Add(next);
        return [.. bars];
    }

    public static readonly string HelperFolder =
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Glowbar");
    private static string? _helperPath;

    /// <summary>Explorer needs the helper as a real file, so save it once. The name changes with its contents.</summary>
    private static string HelperPath()
    {
        if (_helperPath is not null) return _helperPath;
        using var stream = typeof(TaskbarStyler).Assembly.GetManifestResourceStream("helper.dll")!;
        var bytes = new byte[stream.Length];
        stream.ReadExactly(bytes);

        string folder = HelperFolder;
        string path = Path.Combine(folder, $"helper-{Convert.ToHexString(SHA256.HashData(bytes))[..8].ToLowerInvariant()}.dll");
        Directory.CreateDirectory(folder);
        if (!File.Exists(path) || !File.ReadAllBytes(path).AsSpan().SequenceEqual(bytes)) File.WriteAllBytes(path, bytes);

        foreach (string old in Directory.EnumerateFiles(folder, "helper-*.dll").Where(f => f != path))
        {
            try { File.Delete(old); }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { } // Explorer still has it open
        }
        return _helperPath = path;
    }

    // ---- Listening to Windows ----

    private IntPtr OnMessage(IntPtr window, int message, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
        if (message == DisplayChanged) _isDrawn = false; // draw it again at the next check
        else if (message == _taskbarCreated) Check();
        return IntPtr.Zero;
    }

    public void Dispose()
    {
        _check.Stop();
        _listener.Dispose();
        _helper.Dispose();
    }

    private const int DisplayChanged = 0x7E;

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string kind, string? title);
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr window, out int process);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern uint RegisterWindowMessage(string name);
}
