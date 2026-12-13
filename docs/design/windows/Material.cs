// Standalone visual probe. No engine, network or display configuration access.
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;
using Microsoft.Win32;

class Material {
    [DllImport("dwmapi.dll")]
    static extern int DwmSetWindowAttribute(IntPtr hwnd, int key, ref int value, int size);
    [DllImport("dwmapi.dll")]
    static extern int DwmGetWindowAttribute(IntPtr hwnd, int key, out int value, int size);
    [DllImport("dwmapi.dll")]
    static extern int DwmExtendFrameIntoClientArea(IntPtr hwnd, ref ThicknessPx margins);
    [DllImport("user32.dll")]
    static extern bool SetProcessDpiAwarenessContext(IntPtr value);

    [StructLayout(LayoutKind.Sequential)]
    struct ThicknessPx { public int left, right, top, bottom; }

    static bool Apply(Window window, bool request) {
        var hwnd = new WindowInteropHelper(window).Handle;
        int dark = 1, actual;
        var transparency = Registry.GetValue(
            @"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "EnableTransparency", 1);
        bool allowed = request && !SystemParameters.HighContrast && (int)transparency == 1;
        int material = allowed ? 2 : 1; // DWMSBT_MAINWINDOW or DWMSBT_NONE
        DwmSetWindowAttribute(hwnd, 20, ref dark, 4);
        bool active = DwmSetWindowAttribute(hwnd, 38, ref material, 4) == 0 && allowed &&
            DwmGetWindowAttribute(hwnd, 38, out actual, 4) == 0 && actual == 2;
        var margins = new ThicknessPx { left = active ? -1 : 0 };
        if (DwmExtendFrameIntoClientArea(hwnd, ref margins) != 0) active = false;
        var source = HwndSource.FromHwnd(hwnd);
        source.CompositionTarget.BackgroundColor = active ? Colors.Transparent : Color.FromRgb(16,18,24);
        window.Background = active ? Brushes.Transparent : Paint("#101218");
        return active;
    }

    static Brush Paint(string hex) {
        return (Brush)new BrushConverter().ConvertFromString(hex);
    }

    static TextBlock Label(string text, double size, string color) {
        return new TextBlock { Text = text, FontSize = size, Foreground = Paint(color),
            TextWrapping = TextWrapping.Wrap, VerticalAlignment = VerticalAlignment.Center };
    }

    static Border Card(UIElement child, int radius) {
        return new Border { Child = child, CornerRadius = new CornerRadius(radius),
            Margin = new Thickness(0,8,0,8), Padding = new Thickness(22,16,22,16),
            BorderBrush = Paint("#557FCBE8"), BorderThickness = new Thickness(1),
            Background = new LinearGradientBrush(Color.FromArgb(64,107,185,224),
                Color.FromArgb(22,132,117,255), 25) };
    }

    [STAThread]
    static void Main(string[] args) {
        SetProcessDpiAwarenessContext(new IntPtr(-4));
        bool request = Array.IndexOf(args, "mica") >= 0;
        bool benchmark = Array.IndexOf(args, "measure") >= 0;
        var window = new Window { Width = 760, Height = 540, MinWidth = 430, MinHeight = 300,
            Title = "Old Tablet Display   /   Material review", FontFamily = new FontFamily("Segoe UI"),
            WindowStartupLocation = WindowStartupLocation.CenterScreen };
        var panel = new StackPanel { Margin = new Thickness(30,18,30,18) };
        window.Content = new ScrollViewer { Content = panel, VerticalScrollBarVisibility = ScrollBarVisibility.Auto };
        panel.Children.Add(Label("Display", 28, "#F3F6FF"));
        var device = new StackPanel();
        device.Children.Add(Label("USB DEVICE    /    SAMPLE", 12, "#86EEFF"));
        device.Children.Add(Label("Samsung SM-T515", 22, "#F3F6FF"));
        device.Children.Add(Label("1920 × 1200    ·    Landscape", 15, "#D6DEEE"));
        panel.Children.Add(Card(device,22));
        var finish = Label("",18,"#83FFCD");
        panel.Children.Add(Card(finish,16));
        panel.Children.Add(Label("Compare the panel edges and text against your desktop. This preview does not start a stream.",15,"#D6DEEE"));
        var toggle = new Button { Padding = new Thickness(18,10,18,10), FontSize = 16,
            Background = Paint("#86EEFF"), Foreground = Paint("#08151C"),
            Margin = new Thickness(0,18,0,0), HorizontalAlignment = HorizontalAlignment.Right };
        panel.Children.Add(toggle);
        Action refresh = delegate {
            bool active = Apply(window,request);
            finish.Text = active ? "Mica" : request ? "Opaque   ·   Mica unavailable" : "Opaque";
            toggle.Content = request ? "Use opaque" : "Try Mica";
        };
        toggle.Click += delegate { request = !request; refresh(); };
        window.SourceInitialized += delegate { refresh(); };
        if (Array.IndexOf(args, "scales") >= 0) {
            // Exercise WPF scaling without modifying the user's display settings.
            window.ContentRendered += delegate {
                foreach (int dpi in new int[] {96, 120, 144, 192}) {
                    double scale = dpi / 96.0;
                    panel.UpdateLayout();
                    if (panel.ActualHeight > 470 || toggle.ActualWidth > panel.ActualWidth)
                        throw new InvalidOperationException("Content does not fit");
                    var content = (ScrollViewer)window.Content;
                    var bounds = new Rect(0,0,content.ActualWidth,content.ActualHeight);
                    var bitmap = new RenderTargetBitmap((int)Math.Ceiling(bounds.Width * scale),
                        (int)Math.Ceiling(bounds.Height * scale), dpi, dpi, PixelFormats.Pbgra32);
                    var visual = new DrawingVisual();
                    using (var context = visual.RenderOpen()) {
                        context.DrawRectangle(Paint("#101218"), null, bounds);
                        var surface = new VisualBrush(content) {
                            ViewboxUnits = BrushMappingMode.Absolute, Viewbox = bounds
                        };
                        context.DrawRectangle(surface, null, bounds);
                    }
                    bitmap.Render(visual);
                    var encoder = new PngBitmapEncoder();
                    encoder.Frames.Add(BitmapFrame.Create(bitmap));
                    string file = System.IO.Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "layout-" + dpi + ".png");
                    using (var stream = System.IO.File.Create(file)) encoder.Save(stream);
                    Console.WriteLine("{0} dpi: {1} x {2}", dpi, bitmap.PixelWidth, bitmap.PixelHeight);
                }
                window.Close();
            };
        }
        var timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(3) };
        var process = Process.GetCurrentProcess();
        var clock = new Stopwatch();
        TimeSpan cpu = TimeSpan.Zero;
        timer.Tick += delegate {
            process.Refresh();
            if (!clock.IsRunning) {
                cpu = process.TotalProcessorTime;
                clock.Start();
                timer.Interval = TimeSpan.FromSeconds(12);
            } else {
                timer.Stop();
                Console.WriteLine("{0} | DPI {1} | idle CPU {2:F3}% | working set {3:F1} MiB | private {4:F1} MiB",
                    finish.Text, VisualTreeHelper.GetDpi(window).PixelsPerInchX,
                    (process.TotalProcessorTime-cpu).TotalSeconds*100/clock.Elapsed.TotalSeconds/Environment.ProcessorCount,
                    process.WorkingSet64/1048576.0,process.PrivateMemorySize64/1048576.0);
                window.Close();
            }
        };
        if (benchmark) { toggle.IsEnabled = false; timer.Start(); }
        window.ShowDialog();
    }
}
