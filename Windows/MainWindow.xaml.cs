using System.ComponentModel;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Animation;

namespace Glowbar;

/// <summary>The main window. Everything you pick only changes the pictures, until you click Apply.</summary>
public partial class MainWindow : Window
{
    private readonly App _app;
    private readonly AppSettings _settings;
    private readonly TaskbarStyler _styler;
    private readonly List<(RadioButton Button, TaskbarStyle Style, BarPicture Picture)> _styles = [];
    private readonly List<(RadioButton Button, ReadyLook Ready, BarPicture Picture)> _looks = [];

    private TaskbarLook _look, _applied; // what the window shows, and what the real taskbar has
    private bool _isShowingLook; // true while we move the buttons and sliders ourselves

    public MainWindow(App app, AppSettings settings, TaskbarStyler styler)
    {
        _app = app;
        _settings = settings;
        _styler = styler;
        _look = _applied = settings.Look;
        _isShowingLook = true; // setting up the sliders moves them
        InitializeComponent();
        CornerSlider.Maximum = TaskbarLook.MostCorner;
        (GapSlider.Maximum, GapSlider.Minimum) = (TaskbarLook.MostGap, TaskbarLook.LeastGap);
        Wallpaper.Refresh();
        AddButtons();
        ShowLook();

        Picker.ColorPicked += color => Change(WithColor(color));
        _styler.StateChanged += _ => ShowStatus();
        SourceInitialized += (_, _) => ApplyAppearance();
        StateChanged += (_, _) => OnWindowStateChanged();
        Activated += (_, _) => RefreshPictures(); // you may have changed your wallpaper
    }

    private void AddButtons()
    {
        foreach (var (style, name) in new[]
                 {
                     (TaskbarStyle.Windows, "Normal"), (TaskbarStyle.Clear, "Clear"),
                     (TaskbarStyle.Blur, "Blur"), (TaskbarStyle.Solid, "Solid"),
                 })
        {
            var (button, picture) = MakeButton(name, "Style");
            button.Checked += (_, _) => { if (!_isShowingLook) Change(_look with { Style = style }); };
            _styles.Add((button, style, picture));
            StyleButtons.Children.Add(button);
        }
        foreach (var ready in ReadyLook.All)
        {
            var (button, picture) = MakeButton(ready.Name, "Look");
            picture.Look = ready.Look;
            button.Checked += (_, _) => { if (!_isShowingLook) Change(ready.Look); };
            _looks.Add((button, ready, picture));
            LookButtons.Children.Add(button);
        }
    }

    private (RadioButton, BarPicture) MakeButton(string name, string group)
    {
        var picture = new BarPicture();
        var label = new TextBlock
        {
            Text = name, FontSize = 12, FontWeight = FontWeights.SemiBold, Margin = new Thickness(7, 0, 5, 4),
            VerticalAlignment = VerticalAlignment.Bottom, IsHitTestVisible = false,
        };
        var button = new RadioButton
        {
            Style = (Style)FindResource("PictureButton"), Height = 64, GroupName = group,
            Content = new Grid { Children = { picture, label } },
        };
        AutomationProperties.SetName(button, name);
        return (button, picture);
    }

    // ---- Changing the look ----

    private void Change(TaskbarLook look)
    {
        _look = look;
        ShowLook();
    }

    // Picking a color or shape should always do something you can see.
    private TaskbarLook WithColor(Color color) => WithStyle(_look) with
    {
        Color = color,
        Tint = _look.Style != TaskbarStyle.Solid && _look.Tint < .05 ? .3 : _look.Tint,
    };

    private static TaskbarLook WithStyle(TaskbarLook look) =>
        look.Style == TaskbarStyle.Windows ? look with { Style = TaskbarStyle.Blur } : look;

    private void Shape_Checked(object sender, RoutedEventArgs e)
    {
        if (!_isShowingLook) Change(WithStyle(_look) with { IsFloating = sender == FloatingChoice });
    }

    private void Corner_ValueChanged(object sender, RoutedPropertyChangedEventArgs<double> e)
    {
        if (!_isShowingLook) Change(_look with { Corner = Math.Round(e.NewValue) });
    }

    private void Gap_ValueChanged(object sender, RoutedPropertyChangedEventArgs<double> e)
    {
        if (!_isShowingLook) Change(_look with { Gap = Math.Round(e.NewValue) });
    }

    private void Tint_ValueChanged(object sender, RoutedPropertyChangedEventArgs<double> e)
    {
        if (!_isShowingLook) Change(_look with { Tint = e.NewValue });
    }

    /// <summary>Puts the look on the real taskbar and remembers it.</summary>
    private void Apply()
    {
        _settings.Look = _applied = _look;
        _settings.Save();
        _styler.Apply(_look);
        ShowStatus();
    }

    /// <summary>For the tray icon.</summary>
    public void UseNormalTaskbar()
    {
        Change(_look with { Style = TaskbarStyle.Windows });
        Apply();
    }

    private void Apply_Click(object sender, RoutedEventArgs e) => Apply();

    private void Undo_Click(object sender, RoutedEventArgs e) => Change(_applied);

    // ---- Showing the look ----

    /// <summary>Moves the buttons, sliders and pictures to match the look, without changing the taskbar.</summary>
    private void ShowLook()
    {
        _isShowingLook = true;
        Preview.Look = _look;
        foreach (var (button, style, picture) in _styles)
        {
            button.IsChecked = style == _look.Style;
            picture.Look = _look with { Style = style };
        }
        foreach (var (button, ready, _) in _looks) button.IsChecked = ready.Look.LooksLike(_look);

        bool isNormal = _look.Style == TaskbarStyle.Windows, isFloating = _look.IsFloating && !isNormal;
        FullChoice.IsChecked = !isFloating;
        FloatingChoice.IsChecked = isFloating;
        CornerSlider.IsEnabled = GapSlider.IsEnabled = isFloating;
        CornerSlider.Value = _look.Corner;
        GapSlider.Value = _look.Gap;
        CornerText.Text = isFloating ? $"{_look.Corner:0}" : "";
        GapText.Text = isFloating ? $"{_look.Gap:0}" : "";

        bool usesTint = _look.Style is TaskbarStyle.Clear or TaskbarStyle.Blur;
        TintSlider.Value = _look.Tint;
        TintSlider.IsEnabled = usesTint;
        TintText.Text = usesTint ? $"{_look.Tint * 100:0}%" : "";
        if (Picker.Color != _look.Color) Picker.SetColor(_look.Color);
        ColorHint.Text = usesTint && _look.Tint < .005 ? "Move Tint to see it" : "";
        ShowGlow();
        ShowStatus();
        _isShowingLook = false;
    }

    private void ShowStatus()
    {
        var state = _styler.State;
        bool isChanged = !_look.LooksLike(_applied);
        bool hasFailed = !isChanged && state is TaskbarState.Failed or TaskbarState.StoppedToBeSafe;

        var (text, dot) = isChanged ? ("Not applied yet", Waiting) : state switch
        {
            TaskbarState.Working => ("Changing your taskbar…", Waiting),
            TaskbarState.On => ("Your look is on", Good),
            TaskbarState.Failed when !TaskbarStyler.IsSupported => ("Glowbar needs Windows 11, version 22H2 or newer", Bad),
            TaskbarState.Failed => ("Windows didn't let Glowbar change the taskbar", Bad),
            TaskbarState.StoppedToBeSafe => ("Windows Explorer kept restarting, so Glowbar stopped", Bad),
            _ => ("Normal taskbar", Quiet),
        };
        StatusText.Text = text;
        StatusDot.Fill = dot;
        ApplyButton.IsEnabled = isChanged || hasFailed;
        ApplyButton.Content = hasFailed ? "Try again" : "Apply";
        UndoButton.Visibility = isChanged ? Visibility.Visible : Visibility.Collapsed;
    }

    private static readonly Brush Good = Dot(0x1F, 0xD4, 0x9A), Waiting = Dot(0xF5, 0xC8, 0x42), Bad = Dot(0xFF, 0x6B, 0x5E), Quiet = Dot(0x8A, 0x83, 0x89);

    private static SolidColorBrush Dot(byte red, byte green, byte blue)
    {
        var brush = new SolidColorBrush(Color.FromRgb(red, green, blue));
        brush.Freeze();
        return brush;
    }

    private void RefreshPictures()
    {
        if (!Wallpaper.Refresh()) return;
        Preview.NewWallpaper();
        foreach (var (_, _, picture) in _styles) picture.NewWallpaper();
        foreach (var (_, _, picture) in _looks) picture.NewWallpaper();
    }

    // ---- Window ----

    private void ShowGlow()
    {
        // The logo's colors, unless you've mixed in one of your own.
        bool hasOwn = _look.Style == TaskbarStyle.Solid || (_look.Style != TaskbarStyle.Windows && _look.Tint >= .05);
        var top = hasOwn ? _look.Color : Color.FromRgb(0x1F, 0xD4, 0x9A);
        var bottom = hasOwn ? _look.Color : Color.FromRgb(0x0B, 0x8F, 0xEA);
        if (top == _glowTop && bottom == _glowBottom) return;
        (_glowTop, _glowBottom) = (top, bottom);
        FadeTo(GlowTop, 0x48, top);
        FadeTo(GlowTopEdge, 0, top);
        FadeTo(GlowBottom, 0x38, bottom);
        FadeTo(GlowBottomEdge, 0, bottom);
    }

    private Color _glowTop, _glowBottom;

    private void FadeTo(GradientStop light, byte strength, Color color)
    {
        color.A = strength;
        var time = TimeSpan.FromMilliseconds(IsVisible && SystemParameters.ClientAreaAnimation ? 250 : 0);
        light.BeginAnimation(GradientStop.ColorProperty, new ColorAnimation(color, time));
    }

    /// <summary>Applies everything under Look in the settings.</summary>
    public void ApplyAppearance()
    {
        Glass.Apply(this, _settings);
        ShowTransparency();
        Glow.Visibility = _settings.AmbientGlow ? Visibility.Visible : Visibility.Collapsed;
    }

    public void ShowTransparency() => Root.Background = Glass.TintFor(_settings);

    private void Settings_Click(object sender, RoutedEventArgs e) =>
        new SettingsWindow(_app, _settings, this) { Owner = this }.ShowDialog();

    private void Minimize_Click(object sender, RoutedEventArgs e) => WindowState = WindowState.Minimized;

    private void Maximize_Click(object sender, RoutedEventArgs e) =>
        WindowState = WindowState == WindowState.Maximized ? WindowState.Normal : WindowState.Maximized;

    private void Close_Click(object sender, RoutedEventArgs e) => Close();

    protected override void OnClosing(CancelEventArgs e)
    {
        base.OnClosing(e);
        if (_app.IsExiting) return;
        e.Cancel = true;
        if (_settings.KeepRunningWhenClosed) _app.HideToTray();
        else _app.Quit();
    }

    private void OnWindowStateChanged()
    {
        bool isMaximized = WindowState == WindowState.Maximized;
        // Windows pushes a maximized window slightly past the screen edges, so pull it back in.
        Root.Margin = new Thickness(isMaximized ? 7 : 0);
        MaximizeButton.Content = isMaximized ? "\uE923" : "\uE922";
    }
}
