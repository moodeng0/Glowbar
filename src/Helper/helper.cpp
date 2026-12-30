// Glowbar's helper. Other programs can't reach the background Windows 11 paints on the taskbar, so this small file
// runs inside Windows Explorer. When Glowbar asks, it hides that background and puts a glass bar in its place.
// It does nothing else.
//
// It looks for the taskbar once, then stops watching, because staying connected can upset some Windows versions.
// If Glowbar closes for any reason, even a crash, the normal taskbar comes back by itself.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <ocidl.h>
#include <xamlom.h>
#undef GetCurrentTime

#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Foundation.Collections.h>
#include <winrt/Windows.UI.Core.h>
#include <winrt/Windows.UI.Xaml.h>
#include <winrt/Windows.UI.Xaml.Controls.h>
#include <winrt/Windows.UI.Xaml.Controls.Primitives.h>
#include <winrt/Windows.UI.Xaml.Media.h>
#include <winrt/Windows.UI.Xaml.Shapes.h>

#include <algorithm>
#include <atomic>
#include <cstdio>
#include <memory>
#include <mutex>
#include <string>
#include <string_view>
#include <thread>
#include <vector>

using namespace winrt::Windows::UI::Xaml;
using namespace std::chrono_literals;

// {5B0A3D52-6C0B-4B0E-9C57-0F6E2A7D41B8}. Taskbar/TaskbarHelper.cs has the same one.
static constexpr CLSID HelperId = { 0x5b0a3d52, 0x6c0b, 0x4b0e, { 0x9c, 0x57, 0x0f, 0x6e, 0x2a, 0x7d, 0x41, 0xb8 } };

// The notes Glowbar and this helper leave for each other. TaskbarHelper.cs has the same list in the same order.
// Explorer keeps an old helper until it restarts, so raise Version (here, in NOTE, and there) after any change.
// Each version has its own notes, so an old one just sleeps.
struct Notes
{
    LONG Version;      // helper: which version is running
    DWORD Explorer;    // helper: the Explorer it's running in
    LONG Found;        // helper: how many taskbars it drew on
    LONG Answered;     // helper: the last request it finished
    DWORD App;         // Glowbar: which program is asking
    LONG Look;         // Glowbar: goes up when the helper should look for the taskbars again
    LONG Asked;        // Glowbar: goes up with every request
    LONG KeepLog;      // Glowbar: 1 to write a log in the temp folder, for finding problems
    LONG Style;        // Glowbar: one of the styles below
    DWORD Color;       // Glowbar: how strong, red, green, blue
    LONG Gap;          // Glowbar: space around the bar. 0 fills the whole taskbar
    LONG Corner;       // Glowbar: how round the corners are
    LONG Edge;         // Glowbar: 1 for a thin light edge
};
enum { Normal, Clear, Blur, Solid };
static constexpr LONG Version = 5;

#define NOTE(what) L"Local\\Glowbar.5." what

static Notes* g_notes;
static HANDLE g_asked, g_answered;

static void Log(const char* format, ...)
{
    if (!g_notes || !g_notes->KeepLog) return;
    wchar_t path[MAX_PATH];
    if (!GetTempPathW(MAX_PATH, path) || wcscat_s(path, L"Glowbar helper.log")) return;
    if (FILE* file = _wfopen(path, L"a"))
    {
        SYSTEMTIME now;
        GetLocalTime(&now);
        fprintf(file, "%02d:%02d:%02d.%03d [%lu] ", now.wHour, now.wMinute, now.wSecond, now.wMilliseconds, GetCurrentThreadId());
        va_list values;
        va_start(values, format);
        vfprintf(file, format, values);
        va_end(values);
        fputc('\n', file);
        fclose(file);
    }
}

// ---- The taskbars ----

/// One taskbar. Windows' own background stays where it is, only invisible, and ours sits right next to it.
struct Bar
{
    winrt::weak_ref<Shapes::Rectangle> Fill, Stroke;     // Windows' background, and the thin line along its top
    winrt::weak_ref<Controls::Panel> Holder;             // what they're in
    winrt::weak_ref<FrameworkElement> Frame;             // the whole taskbar, icons included
    winrt::Windows::UI::Core::CoreDispatcher Dispatcher; // a taskbar may only be touched on its own thread
};
static std::mutex g_lock;
static std::vector<Bar> g_bars;

static FrameworkElement FrameOf(DependencyObject const& shape)
{
    for (auto up = Media::VisualTreeHelper::GetParent(shape); up; up = Media::VisualTreeHelper::GetParent(up))
    {
        auto element = up.try_as<FrameworkElement>();
        if (element && winrt::get_class_name(element) == L"Taskbar.TaskbarFrame") return element;
#ifdef GLOWBAR_TEST
        if (element && element.Name() == L"GlowbarTest") return element;
#endif
    }
    return nullptr;
}

static void LogTree(DependencyObject const& from, int depth)
{
    if (auto e = from.try_as<FrameworkElement>())
    {
        auto at = e.TransformToVisual(nullptr).TransformPoint({ 0, 0 });
        Log("%*s%s #%s  at %.0f,%.0f size %.0fx%.0f opacity %.2f", depth * 2, "", winrt::to_string(winrt::get_class_name(e)).c_str(),
            winrt::to_string(e.Name()).c_str(), at.X, at.Y, e.ActualWidth(), e.ActualHeight(), e.Opacity());
    }
    if (depth > 9) return;
    for (int i = 0, n = Media::VisualTreeHelper::GetChildrenCount(from); i < n; i++)
        LogTree(Media::VisualTreeHelper::GetChild(from, i), depth + 1);
}

/// Runs on the taskbar's own thread.
static void Keep(Shapes::Rectangle const& shape, bool isFill)
{
    auto frame = FrameOf(shape);
    auto holder = Media::VisualTreeHelper::GetParent(shape).try_as<Controls::Panel>();
    if (!frame || !holder) return;
    if (isFill && g_notes->KeepLog) LogTree(frame, 0);

    std::scoped_lock hold(g_lock);
    std::erase_if(g_bars, [](Bar const& b) { return !b.Holder.get(); });
    auto bar = std::find_if(g_bars.begin(), g_bars.end(), [&](Bar const& b) { return b.Holder.get() == holder; });
    if (bar == g_bars.end())
        bar = g_bars.insert(bar, Bar{ {}, {}, winrt::make_weak(holder), winrt::make_weak(frame), shape.Dispatcher() });
    (isFill ? bar->Fill : bar->Stroke) = winrt::make_weak(shape);
    Log("found the %s of taskbar %zu", isFill ? "background" : "line", static_cast<size_t>(bar - g_bars.begin()));
}

// ---- Drawing ----

static constexpr std::wstring_view GlassName = L"GlowbarGlass";

static winrt::Windows::UI::Color ColorOf(DWORD argb, double alpha = 1)
{
    return { static_cast<uint8_t>((argb >> 24) * alpha), static_cast<uint8_t>(argb >> 16), static_cast<uint8_t>(argb >> 8), static_cast<uint8_t>(argb) };
}

/// Blurs what's behind it, without adding any color.
static Media::Brush MakeBlur()
{
    Media::AcrylicBrush blur;
    // "Backdrop" blurs what's behind the taskbar and, unlike "HostBackdrop", keeps working when another window is in front.
    blur.BackgroundSource(Media::AcrylicBackgroundSource::Backdrop);
    blur.TintColor(ColorOf(0xFF000000));
    blur.TintOpacity(0);
    blur.TintLuminosityOpacity(winrt::Windows::Foundation::IReference<double>(0.0));
    blur.FallbackColor(ColorOf(0xFF202020)); // used when transparency is switched off in Windows
    return blur;
}

/// A thin light edge, brighter at the top, like light on real glass.
static Media::Brush MakeEdge(double strength)
{
    Media::LinearGradientBrush edge;
    edge.StartPoint({ 0, 0 });
    edge.EndPoint({ 0, 1 });
    for (auto [offset, alpha] : { std::pair{ 0.0, 0.42 }, { 0.5, 0.12 }, { 1.0, 0.20 } })
    {
        Media::GradientStop stop;
        stop.Offset(offset);
        stop.Color(ColorOf(0xFFFFFFFF, alpha * strength));
        edge.GradientStops().Append(stop);
    }
    return edge;
}

static void Draw(Bar const& bar, Notes const& look)
{
    auto holder = bar.Holder.get();
    auto frame = bar.Frame.get();
    auto fill = bar.Fill.get();
    if (!holder || !frame || !fill) throw winrt::hresult_error(E_NOT_VALID_STATE);

    auto children = holder.Children();
    Controls::Grid glass{ nullptr };
    for (auto const& child : children)
        if (auto grid = child.try_as<Controls::Grid>(); grid && grid.Name() == GlassName) glass = grid;

    bool isOn = look.Style != Normal;
    if (!isOn)
    {
        fill.ClearValue(UIElement::OpacityProperty());
        if (auto stroke = bar.Stroke.get()) stroke.ClearValue(UIElement::OpacityProperty());
        frame.ClearValue(UIElement::RenderTransformProperty());
        uint32_t index = 0;
        if (glass && children.IndexOf(glass, index)) children.RemoveAt(index);
        return;
    }

    if (!glass)
    {
        glass = Controls::Grid();
        glass.Name(GlassName);
        glass.IsHitTestVisible(false);
        children.InsertAt(0, glass);
    }
    // The bar needs 40 of the taskbar's 48 pixels for the icons. A bigger gap than that allows lifts everything up.
    double gap = look.Gap, inside = std::min(gap, 4.0);
    glass.Margin({ gap, inside, gap, inside });

    // The color is a separate layer. The blur's own tint keeps the brightness of what's behind it,
    // so on a dark desktop you'd hardly see it.
    auto layers = glass.Children();
    layers.Clear();
    auto addLayer = [&](Media::Brush const& brush, Media::Brush const& edge)
    {
        Shapes::Rectangle layer;
        layer.RadiusX(look.Corner);
        layer.RadiusY(look.Corner);
        layer.Fill(brush);
        if (edge)
        {
            layer.Stroke(edge);
            layer.StrokeThickness(1);
        }
        layers.Append(layer);
    };
    if (look.Style == Blur) addLayer(MakeBlur(), nullptr);
    addLayer(Media::SolidColorBrush(ColorOf(look.Color)), look.Edge ? MakeEdge(1) : nullptr);

    if (gap > inside)
    {
        Media::TranslateTransform lift;
        lift.Y(inside - gap);
        frame.RenderTransform(lift);
    }
    else
    {
        frame.ClearValue(UIElement::RenderTransformProperty());
    }
    fill.Opacity(0);
    if (auto stroke = bar.Stroke.get()) stroke.Opacity(0);
}

static void DrawAll(Notes look)
{
    std::vector<Bar> bars;
    {
        std::scoped_lock hold(g_lock);
        bars = g_bars;
    }
    LONG reached = 0;
    for (auto const& bar : bars)
    {
        try
        {
            auto done = std::make_shared<std::atomic<bool>>(false);
            auto work = bar.Dispatcher.RunAsync(winrt::Windows::UI::Core::CoreDispatcherPriority::High, [bar, look, done]
            {
                try
                {
                    Draw(bar, look);
                    *done = true;
                }
                catch (...) { Log("couldn't draw a taskbar: %08lX", static_cast<unsigned long>(winrt::to_hresult())); }
            });
            work.wait_for(2s);
            if (*done) reached++;
        }
        catch (...) { Log("couldn't reach a taskbar: %08lX", static_cast<unsigned long>(winrt::to_hresult())); }
    }
    g_notes->Found = reached;
    Log("style %ld, color %08lX, gap %ld, corner %ld on %ld of %zu taskbars", look.Style, look.Color, look.Gap, look.Corner, reached, bars.size());
}

// ---- Finding them ----

/// Explorer reads its whole window out to this once, piece by piece.
struct Finder : winrt::implements<Finder, IVisualTreeServiceCallback2, winrt::non_agile>
{
    explicit Finder(winrt::com_ptr<IXamlDiagnostics> diagnostics) : m_diagnostics(std::move(diagnostics)) {}

    HRESULT STDMETHODCALLTYPE OnVisualTreeChange(ParentChildRelation, VisualElement element, VisualMutationType change) noexcept override
    try
    {
        Seen++;
        if (change != Add || !element.Name || !element.Type) return S_OK;
        std::wstring_view name(element.Name), type(element.Type);
        if (type != L"Windows.UI.Xaml.Shapes.Rectangle" || (name != L"BackgroundFill" && name != L"BackgroundStroke")) return S_OK;

        winrt::Windows::Foundation::IInspectable found{ nullptr };
        winrt::check_hresult(m_diagnostics->GetIInspectableFromHandle(element.Handle,
            reinterpret_cast<::IInspectable**>(winrt::put_abi(found))));
        auto shape = found.try_as<Shapes::Rectangle>();
        if (shape) Keep(shape, name == L"BackgroundFill");
        return S_OK;
    }
    catch (...)
    {
        Log("problem while looking: %08lX", static_cast<unsigned long>(winrt::to_hresult()));
        return S_OK; // never let a problem of ours reach Explorer
    }

    HRESULT STDMETHODCALLTYPE OnElementStateChanged(InstanceHandle, VisualElementState, LPCWSTR) noexcept override { return S_OK; }

    // Explorer asks for the older version of this by name. The newer one can do everything it does.
    int32_t query_interface_tearoff(winrt::guid const& id, void** result) const noexcept override
    {
        if (id != winrt::guid_of<IVisualTreeServiceCallback>()) return E_NOINTERFACE;
        auto self = const_cast<Finder*>(this);
        self->AddRef();
        *result = static_cast<IVisualTreeServiceCallback*>(self);
        return S_OK;
    }

    std::atomic<int> Seen = 0;

private:
    winrt::com_ptr<IXamlDiagnostics> m_diagnostics;
};

static void Look(winrt::com_ptr<IUnknown> const& site)
{
    auto finder = winrt::make_self<Finder>(site.as<IXamlDiagnostics>());
    auto service = site.as<IVisualTreeService>();
    HRESULT result = service->AdviseVisualTreeChange(finder.get());
    // The other threads in Explorer read out their parts too. Stop soon after the last piece comes in.
    for (int waited = 0, before = -1; waited < 1500; waited += 60)
    {
        int now = finder->Seen;
        if (now == before && g_bars.size() > 0) break;
        before = now;
        Sleep(60);
    }
    HRESULT stopped = service->UnadviseVisualTreeChange(finder.get());
    Log("looked at %d pieces, start %08lX, stop %08lX", finder->Seen.load(), static_cast<unsigned long>(result), static_cast<unsigned long>(stopped));
}

// ---- Listening to Glowbar ----

static void Listen(winrt::com_ptr<IUnknown> site)
try
{
    winrt::init_apartment();
    Look(site);
    LONG looked = g_notes->Look;
    DWORD appId = 0;
    HANDLE app = nullptr;
    g_notes->Version = Version;
    g_notes->Explorer = GetCurrentProcessId();

    for (;;)
    {
        LONG request = g_notes->Asked;
        if (g_notes->App != appId)
        {
            if (app) CloseHandle(app);
            appId = g_notes->App;
            app = appId ? OpenProcess(SYNCHRONIZE, FALSE, appId) : nullptr;
        }
        if (g_notes->Look != looked)
        {
            looked = g_notes->Look;
            Look(site);
        }
        DrawAll(*g_notes);
        g_notes->Answered = request;
        SetEvent(g_answered);

        HANDLE waits[] = { g_asked, app };
        if (WaitForMultipleObjects(app ? 2 : 1, waits, FALSE, INFINITE) != WAIT_OBJECT_0 && app)
        {
            Log("Glowbar has closed");
            g_notes->Style = Normal;
            g_notes->App = 0;
        }
    }
}
catch (...)
{
    Log("helper stopped: %08lX", static_cast<unsigned long>(winrt::to_hresult()));
}

static bool OpenNotes()
{
    if (g_notes) return false; // already running
    HANDLE memory = CreateFileMappingW(INVALID_HANDLE_VALUE, nullptr, PAGE_READWRITE, 0, sizeof(Notes), NOTE(L"Notes"));
    if (!memory) return false;
    g_asked = CreateEventW(nullptr, FALSE, FALSE, NOTE(L"Asked"));
    g_answered = CreateEventW(nullptr, FALSE, FALSE, NOTE(L"Answered"));
    auto notes = static_cast<Notes*>(MapViewOfFile(memory, FILE_MAP_ALL_ACCESS, 0, 0, sizeof(Notes)));
    if (!notes || !g_asked || !g_answered) return false;
    g_notes = notes;
    return true;
}

// ---- How Windows starts the helper ----

struct Entry : winrt::implements<Entry, IObjectWithSite, winrt::non_agile>
{
    HRESULT STDMETHODCALLTYPE SetSite(IUnknown* site) noexcept override
    try
    {
        m_site.copy_from(site);
        // Looking has to happen on another thread, because Explorer waits here until we return.
        if (site && OpenNotes()) std::thread(Listen, m_site).detach();
        return S_OK;
    }
    catch (...) { return winrt::to_hresult(); }

    HRESULT STDMETHODCALLTYPE GetSite(REFIID id, void** result) noexcept override
    {
        return m_site ? m_site->QueryInterface(id, result) : E_FAIL;
    }

private:
    winrt::com_ptr<IUnknown> m_site;
};

struct Factory : winrt::implements<Factory, IClassFactory, winrt::non_agile>
{
    HRESULT STDMETHODCALLTYPE CreateInstance(IUnknown* outer, REFIID id, void** result) noexcept override
    try
    {
        *result = nullptr;
        if (outer) return CLASS_E_NOAGGREGATION;
        return winrt::make<Entry>().as(id, result);
    }
    catch (...) { return winrt::to_hresult(); }

    HRESULT STDMETHODCALLTYPE LockServer(BOOL) noexcept override { return S_OK; }
};

STDAPI DllGetClassObject(REFCLSID wanted, REFIID id, void** result)
try
{
    *result = nullptr;
    if (wanted != HelperId) return CLASS_E_CLASSNOTAVAILABLE;
    return winrt::make<Factory>().as(id, result);
}
catch (...) { return winrt::to_hresult(); }

STDAPI DllCanUnloadNow() { return S_FALSE; } // our thread is always listening

BOOL WINAPI DllMain(HINSTANCE module, DWORD reason, void*)
{
    if (reason == DLL_PROCESS_ATTACH) DisableThreadLibraryCalls(module);
    return TRUE;
}
