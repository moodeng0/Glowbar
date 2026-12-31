//! Writes the Rust version of the few Windows interfaces the helper uses.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=GLOWBAR_DEV");

    windows_bindgen::builder()
        .filters([
            // How Windows lets a program look inside a window's layout
            "Windows.Win32.IXamlDiagnostics",
            "Windows.Win32.IVisualTreeService",
            "Windows.Win32.IVisualTreeServiceCallback",
            "Windows.Win32.IVisualTreeServiceCallback2",
            "Windows.Win32.IObjectWithSite",
            "Windows.Win32.IClassFactory",
            // The notes Glowbar and the helper share
            "CreateFileMappingW",
            "MapViewOfFile",
            "CreateEventW",
            "SetEvent",
            "CloseHandle",
            "WaitForMultipleObjects",
            "ReleaseMutex",
            "CreateMutexW",
            "GetCurrentProcessId",
            "GetLocalTime",
            "GetTimeFormatEx",
            "GetDateFormatEx",
            // The pieces a taskbar is made of
            "Windows.UI.Core.CoreDispatcher::{RunAsync, HasThreadAccess}",
            "Windows.UI.Xaml.DependencyObject::{GetValue, SetValue, ClearValue, ReadLocalValue, Dispatcher, RegisterPropertyChangedCallback, UnregisterPropertyChangedCallback}",
            "Windows.UI.Xaml.DependencyProperty::{UnsetValue}",
            "Windows.UI.Xaml.DispatcherTimer::{CreateInstance, Interval, Tick, Start, Stop}",
            "Windows.UI.Xaml.UIElement::{Opacity, OpacityProperty, Visibility, VisibilityProperty, RenderTransform, RenderTransformProperty, IsHitTestVisible, TransformToVisual}",
            "Windows.UI.Xaml.FrameworkElement::{Name, Margin, ActualWidth, ActualHeight, Width, Height, HorizontalAlignment, VerticalAlignment, LayoutUpdated, ActualTheme, IsLoaded}",
            "Windows.UI.Xaml.Controls.Grid::{CreateInstance, SetRowSpan, SetColumnSpan, BorderBrushProperty, CornerRadius, CornerRadiusProperty}",
            "Windows.UI.Xaml.Controls.Border::{Child, BackgroundProperty, BorderBrushProperty, CornerRadius, CornerRadiusProperty}",
            "Windows.UI.Xaml.Controls.Panel::{Children, BackgroundProperty, Background}",
            "Windows.UI.Xaml.Controls.StackPanel::{CreateInstance, Orientation, Spacing}",
            "Windows.UI.Xaml.Controls.TextBlock::{CreateInstance, Text, TextProperty, FontSize, FontWeight, Foreground, TextAlignment}",
            "Windows.UI.Xaml.Shapes.Shape::{Fill, Stroke, StrokeThickness}",
            "Windows.UI.Xaml.Shapes.Rectangle::{CreateInstance, RadiusX, RadiusY}",
            "Windows.UI.Xaml.Media.VisualTreeHelper::{GetParent, GetChild, GetChildrenCount}",
            "Windows.UI.Xaml.Media.CompositionTarget::{Rendering}",
            "Windows.UI.Xaml.Media.GeneralTransform::{TransformPoint}",
            "Windows.UI.Xaml.Media.TranslateTransform::{CreateInstance, X, Y}",
            "Windows.UI.Xaml.Media.SolidColorBrush::{CreateInstanceWithColor}",
            "Windows.UI.Xaml.Media.LinearGradientBrush::{CreateInstance, StartPoint, EndPoint}",
            "Windows.UI.Xaml.Media.GradientBrush::{GradientStops}",
            "Windows.UI.Xaml.Media.GradientStop::{CreateInstance, Color, Offset}",
            "Windows.UI.Xaml.Media.XamlCompositionBrushBase::{FallbackColor}",
            "Windows.UI.Xaml.Media.AcrylicBrush::{CreateInstance, BackgroundSource, TintColor, TintOpacity, TintLuminosityOpacity}",
        ])
        .implements([
            "Windows.Win32.IVisualTreeServiceCallback",
            "Windows.Win32.IVisualTreeServiceCallback2",
            "Windows.Win32.IObjectWithSite",
            "Windows.Win32.IClassFactory",
        ])
        .write();
}
