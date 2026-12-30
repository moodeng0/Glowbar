using System.Diagnostics;
using System.IO;
using System.IO.MemoryMappedFiles;
using System.Runtime.InteropServices;

namespace Glowbar;

/// <summary>
/// Talks to the small helper that runs inside Windows Explorer (see Helper\helper.cpp). The helper hides the
/// background Windows 11 paints on the taskbar and draws a glass bar in its place.
/// </summary>
public sealed class TaskbarHelper : IDisposable
{
    // helper.cpp has the same id, names, and list of notes.
    private static readonly Guid HelperId = new("5B0A3D52-6C0B-4B0E-9C57-0F6E2A7D41B8");
    private const int Version = 5;

    private enum Note { Version, Explorer, Found, Answered, App, LookAgain, Asked, KeepLog, Style, Color, Gap, Corner, Edge, Count }

    private readonly MemoryMappedFile _file = MemoryMappedFile.CreateOrOpen(@"Local\Glowbar.5.Notes", (int)Note.Count * sizeof(int));
    private readonly MemoryMappedViewAccessor _notes;
    private readonly EventWaitHandle _asked = new(false, EventResetMode.AutoReset, @"Local\Glowbar.5.Asked");
    private readonly EventWaitHandle _answered = new(false, EventResetMode.AutoReset, @"Local\Glowbar.5.Answered");
    private readonly SemaphoreSlim _oneAtATime = new(1);

    public TaskbarHelper() => _notes = _file.CreateViewAccessor();

    /// <summary>Set to true to have the helper write "Glowbar helper.log" in the temp folder.</summary>
    public bool KeepLog { set => Write(Note.KeepLog, value ? 1 : 0); }

    /// <summary>Draws a look on every taskbar. Returns how many it reached, which is 0 if Windows didn't let us in.</summary>
    /// <param name="explorer">The process that owns the taskbar.</param>
    /// <param name="helperPath">Where helper.dll is.</param>
    /// <param name="lookAgain">True after screens change, because Windows makes new taskbars then.</param>
    public async Task<int> DrawAsync(TaskbarLook look, int explorer, string helperPath, bool lookAgain = false)
    {
        await _oneAtATime.WaitAsync();
        try
        {
            bool isThere = Read(Note.Explorer) == explorer && Read(Note.Version) == Version;
            bool isNormal = look.Style == TaskbarStyle.Windows;
            if (!isThere && isNormal) return 0; // nothing was ever changed

            Write(Note.App, Environment.ProcessId);
            Write(Note.Style, (int)look.Style);
            Write(Note.Color, ColorMath.ToByte(look.Strength) << 24 | look.Color.R << 16 | look.Color.G << 8 | look.Color.B);
            Write(Note.Gap, look.IsFloating ? (int)Math.Round(look.Gap) : 0);
            Write(Note.Corner, look.IsFloating ? (int)Math.Round(look.Corner) : 0);
            Write(Note.Edge, look.IsFloating ? 1 : 0);
            if (lookAgain && isThere) Write(Note.LookAgain, Read(Note.LookAgain) + 1);
            int request = Read(Note.Asked) + 1;
            Write(Note.Asked, request);

            if (isThere) _asked.Set();
            else if (!await Task.Run(() => Start(explorer, helperPath))) return 0;

            return await Task.Run(() => WaitForAnswer(request)) ? Read(Note.Found) : 0;
        }
        finally
        {
            _oneAtATime.Release();
        }
    }

    private bool WaitForAnswer(int request)
    {
        var clock = Stopwatch.StartNew();
        while (Read(Note.Answered) < request)
        {
            if (clock.ElapsedMilliseconds > 9000) return false;
            _answered.WaitOne(250);
        }
        return true;
    }

    /// <summary>Asks Windows to load the helper into Explorer. This is the way Microsoft made for looking inside a window's layout.</summary>
    private static bool Start(int explorer, string helperPath)
    {
        if (!File.Exists(helperPath)) return false;
        // Every program that connects needs its own number, and Windows allows one try per thread.
        for (int number = 1; number <= 8; number++)
        {
            int result = -1;
            string name = $"VisualDiagConnection{number}";
            var attempt = new Thread(() => result = InitializeXamlDiagnosticsEx(name, explorer, null, helperPath, HelperId, null));
            attempt.Start();
            attempt.Join();
            if (result >= 0) return true;
            Debug.WriteLine($"{name}: {result:X8}");
        }
        return false;
    }

    private int Read(Note note)
    {
        Thread.MemoryBarrier();
        return _notes.ReadInt32((int)note * sizeof(int));
    }

    private void Write(Note note, int value)
    {
        _notes.Write((int)note * sizeof(int), value);
        Thread.MemoryBarrier();
    }

    public void Dispose()
    {
        _notes.Dispose();
        _file.Dispose();
        _asked.Dispose();
        _answered.Dispose();
    }

    [DllImport("Windows.UI.Xaml.dll", CharSet = CharSet.Unicode)]
    [DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
    private static extern int InitializeXamlDiagnosticsEx(string endPoint, int process, string? diagnosticsPath, string helperPath, Guid helperId, string? data);
}
