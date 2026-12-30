using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Media.Animation;

namespace Glowbar;

/// <summary>The installer window. It installs, updates and removes Glowbar.</summary>
public partial class SetupWindow : Window
{
    private enum Step { Ready, Working, Finished }

    private readonly bool _isRemoving;
    private Step _step;
    private CancellationTokenSource? _cancel; // null while there's nothing that can be cancelled
    private double _done;

    public SetupWindow(bool isRemoving)
    {
        _isRemoving = isRemoving;
        InitializeComponent();
        if (isRemoving)
        {
            Title = "Remove Glowbar";
            MainButton.IsDefault = false; // pressing Enter by accident shouldn't remove anything
        }
        StartBox.IsChecked = Installer.IsInstalled && AppSettings.StartWithWindows;
        DesktopBox.IsChecked = Installer.HasDesktopShortcut;
        ShowReady();

        SourceInitialized += (_, _) =>
        {
            var look = new AppSettings();
            Glass.Apply(this, look);
            Root.Background = Glass.TintFor(look);
        };
        Loaded += (_, _) => StartDrifting();
    }

    // ---- What the window shows at each step ----

    private void ShowReady(string? problem = null)
    {
        _step = Step.Ready;
        Options.Visibility = _isRemoving ? Visibility.Collapsed : Visibility.Visible;
        SettingsBox.Visibility = _isRemoving ? Visibility.Visible : Visibility.Collapsed;
        ProgressLine.Visibility = Visibility.Hidden;
        CancelButton.Visibility = Visibility.Collapsed;
        MainButton.IsEnabled = true;

        NoteText.Text = problem ?? "";
        if (_isRemoving)
        {
            SizeText.Text = "";
            BigText.Text = "Remove Glowbar?";
            MainButton.Content = problem is null ? "Remove" : "Try Again";
            return;
        }

        BigText.Text = "Clear, Blurred or Solid\nFloating Bar\nRound Corners\nAny Color";
        SizeText.Text = $"{Installer.AppSize / 1e6:0} MB";
        MainButton.Content = problem is not null ? "Try Again"
            : !Installer.IsInstalled ? "Install"
            : Installer.InstalledVersion == Installer.Version ? "Reinstall" : "Update";
    }

    private void ShowWorking()
    {
        _step = Step.Working;
        Options.Visibility = SettingsBox.Visibility = Visibility.Collapsed;
        ProgressLine.Visibility = _isRemoving ? Visibility.Hidden : Visibility.Visible;
        NoteText.Text = _isRemoving ? "Putting the normal taskbar back…" : "Copying Glowbar…";
        ShowProgress(0);
        CancelButton.Visibility = _isRemoving ? Visibility.Collapsed : Visibility.Visible;
        CancelButton.IsEnabled = true;
        MainButton.Content = _isRemoving ? "Removing…" : "Installing…";
        MainButton.IsEnabled = false;
    }

    private void ShowProgress(double done)
    {
        _done = done;
        ProgressFill.Width = ProgressLine.ActualWidth * _done;
    }

    private void ShowFinished()
    {
        _step = Step.Finished;
        ProgressLine.Visibility = Visibility.Hidden;
        CancelButton.Visibility = Visibility.Collapsed;
        SizeText.Text = "";
        BigText.Text = _isRemoving ? "Glowbar is gone" : "You're all set";
        NoteText.Text = _isRemoving ? "The normal taskbar is back."
            : "Pick a look, then click Apply. If you use another taskbar app, close it first.";
        MainButton.Content = _isRemoving ? "Close" : "Open Glowbar";
        MainButton.IsEnabled = true;
    }

    // ---- Doing the work ----

    private async void Main_Click(object sender, RoutedEventArgs e)
    {
        if (_step == Step.Ready)
        {
            await WorkAsync();
        }
        else if (_step == Step.Finished)
        {
            if (!_isRemoving) Installer.OpenApp();
            Close();
        }
    }

    private void Cancel_Click(object sender, RoutedEventArgs e)
    {
        CancelButton.IsEnabled = false;
        _cancel?.Cancel();
    }

    private async Task WorkAsync()
    {
        ShowWorking();
        try
        {
            if (_isRemoving) await Installer.RemoveAsync(SettingsBox.IsChecked == true);
            else await InstallAsync();
            ShowFinished();
        }
        catch (OperationCanceledException)
        {
            ShowReady();
        }
        catch (SetupException ex)
        {
            ShowReady(ex.Message);
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or COMException or Win32Exception)
        {
            ShowReady($"That didn't work: {ex.Message}");
        }
    }

    private async Task InstallAsync()
    {
        using var cancel = _cancel = new CancellationTokenSource();
        try
        {
            await Installer.InstallAsync(StartBox.IsChecked == true, DesktopBox.IsChecked == true, new Progress<double>(ShowProgress), cancel.Token);
        }
        finally
        {
            _cancel = null;
        }
    }

    // ---- Window ----

    private void ProgressLine_SizeChanged(object sender, SizeChangedEventArgs e) =>
        ProgressFill.Width = ProgressLine.ActualWidth * _done;

    // The big logo floats around slowly, unless Windows is set to show fewer animations.
    private void StartDrifting()
    {
        if (!SystemParameters.ClientAreaAnimation) return;
        DoubleAnimation Sway(double distance, double seconds) => new(-distance, distance, TimeSpan.FromSeconds(seconds))
        {
            AutoReverse = true, RepeatBehavior = RepeatBehavior.Forever, EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut },
        };
        Drift.BeginAnimation(System.Windows.Media.TranslateTransform.XProperty, Sway(22, 9));
        Drift.BeginAnimation(System.Windows.Media.TranslateTransform.YProperty, Sway(12, 7));
    }

    private void Minimize_Click(object sender, RoutedEventArgs e) => WindowState = WindowState.Minimized;

    private void Close_Click(object sender, RoutedEventArgs e) => Close();

    protected override void OnClosing(CancelEventArgs e)
    {
        base.OnClosing(e);
        if (_step == Step.Working)
        {
            e.Cancel = true; // stop the work first, so nothing is left half done
            _cancel?.Cancel();
        }
        else if (_isRemoving && _step == Step.Finished)
        {
            Installer.DeleteAppAfterClosing();
        }
    }
}
