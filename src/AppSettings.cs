using System.IO;
using System.Text.Json;
using System.Text.Json.Serialization;
using System.Windows.Media;
using Microsoft.Win32;

namespace Glowbar;

/// <summary>Your choices, saved in %AppData%\Glowbar\settings.json. Nothing leaves this PC.</summary>
public sealed class AppSettings
{
    public bool StartHidden { get; set; } = true;
    public bool KeepRunningWhenClosed { get; set; } = true;

    public bool UseGlass { get; set; } = true;
    public double Transparency { get; set; } = 50;
    public bool AmbientGlow { get; set; } = true;

    public bool HasShownTrayTip { get; set; }

    // The look you applied last, as plain text for the file.
    public string Style { get; set; } = TaskbarLook.Normal.Style.ToString();
    public string Color { get; set; } = TaskbarLook.Normal.Color.ToString();
    public double Tint { get; set; } = TaskbarLook.Normal.Tint;
    public bool IsFloating { get; set; } = TaskbarLook.Normal.IsFloating;
    public double Gap { get; set; } = TaskbarLook.Normal.Gap;
    public double Corner { get; set; } = TaskbarLook.Normal.Corner;

    [JsonIgnore]
    public TaskbarLook Look
    {
        get
        {
            try
            {
                return Enum.TryParse<TaskbarStyle>(Style, out var style) && Enum.IsDefined(style)
                    ? new TaskbarLook(style, (Color)ColorConverter.ConvertFromString(Color), Math.Clamp(Tint, 0, 1),
                        IsFloating, Math.Clamp(Gap, TaskbarLook.LeastGap, TaskbarLook.MostGap), Math.Clamp(Corner, 0, TaskbarLook.MostCorner))
                    : TaskbarLook.Normal;
            }
            catch (Exception ex) when (ex is FormatException or NullReferenceException)
            {
                return TaskbarLook.Normal; // the file was edited into something that isn't a look
            }
        }
        set => (Style, Color, Tint, IsFloating, Gap, Corner) =
            (value.Style.ToString(), value.Color.ToString(), value.Tint, value.IsFloating, value.Gap, value.Corner);
    }

    // ---- Saving and loading ----

    private static readonly string FilePath = Path.Combine(
#if DEBUG
        Environment.GetEnvironmentVariable("GLOWBAR_TEST_FOLDER") ??
#endif
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Glowbar", "settings.json");
    private static readonly JsonSerializerOptions Readable = new() { WriteIndented = true };

    public static AppSettings Load()
    {
        try
        {
            return JsonSerializer.Deserialize<AppSettings>(File.ReadAllText(FilePath)) ?? new AppSettings();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException)
        {
            return new AppSettings(); // first run, or the file was damaged
        }
    }

    public void Save()
    {
        try
        {
            Directory.CreateDirectory(Path.GetDirectoryName(FilePath)!);
            File.WriteAllText(FilePath, JsonSerializer.Serialize(this, Readable));
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            // Not being able to save shouldn't stop the taskbar from working.
        }
    }

    /// <summary>Forgets everything. Only used when Glowbar is being removed.</summary>
    public static void DeleteAll()
    {
        string folder = Path.GetDirectoryName(FilePath)!;
        if (!Directory.Exists(folder)) return;
        File.Delete(FilePath); // the only file Glowbar keeps there
        if (!Directory.EnumerateFileSystemEntries(folder).Any()) Directory.Delete(folder);
    }

    // ---- Start with Windows. Windows keeps this list, so we ask it instead of saving our own copy. ----

    private const string StartupList = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string AppName = "Glowbar";

    /// <summary>Passed by Windows at sign-in, so we know we weren't opened by hand.</summary>
    public const string StartedByWindows = "--startup";

    public static bool StartWithWindows
    {
        get
        {
            using var list = Registry.CurrentUser.OpenSubKey(StartupList);
            return list?.GetValue(AppName) is string;
        }
        set => SetStartWithWindows(value, Environment.ProcessPath!);
    }

    public static void SetStartWithWindows(bool on, string appPath)
    {
        using var list = Registry.CurrentUser.CreateSubKey(StartupList);
        if (on) list.SetValue(AppName, $"\"{appPath}\" {StartedByWindows}");
        else list.DeleteValue(AppName, throwOnMissingValue: false);
    }
}
