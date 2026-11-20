using System.Security.Cryptography;
using System.Text;
using YtDownloader.Core;
using YtDownloader.UI;

namespace YtDownloader;

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        ApplicationConfiguration.Initialize();

        var paths = new AppPaths();
        var logBuffer = new LogBuffer();

        // 以免安裝資料夾路徑作為 Mutex 識別，避免同資料夾多開導致 bin/ 與 settings.ini 互相衝突
        string mutexName = "Local\\YtDownloader_" + ComputeDirectoryHash(paths.AppDirectory);
        using var singleInstanceMutex = new Mutex(initiallyOwned: true, mutexName, out bool createdNew);
        if (!createdNew)
        {
            MessageBox.Show(
                "YT 下載器已在此資料夾執行中。",
                "YT 下載器",
                MessageBoxButtons.OK,
                MessageBoxIcon.Information);
            return;
        }

        Application.SetUnhandledExceptionMode(UnhandledExceptionMode.CatchException);
        Application.ThreadException += (_, e) => ReportFatalException(paths, logBuffer, e.Exception);
        AppDomain.CurrentDomain.UnhandledException += (_, e) =>
        {
            if (e.ExceptionObject is Exception ex)
            {
                ReportFatalException(paths, logBuffer, ex);
            }
        };
        TaskScheduler.UnobservedTaskException += (_, e) =>
        {
            logBuffer.Append($"[UnobservedTask] {e.Exception}");
            e.SetObserved();
        };

        Theme.Initialize();
        try
        {
            Application.Run(new MainForm(paths, logBuffer));
        }
        finally
        {
            Theme.Dispose();
        }
    }

    private static string ComputeDirectoryHash(string directory)
    {
        byte[] hash = SHA256.HashData(Encoding.UTF8.GetBytes(directory.ToUpperInvariant()));
        return Convert.ToHexString(hash)[..16];
    }

    private static void ReportFatalException(AppPaths paths, LogBuffer logBuffer, Exception ex)
    {
        logBuffer.Append($"[Unhandled] {ex}");

        try
        {
            string crashLog = Path.Combine(paths.AppDirectory, "error.log");
            File.AppendAllText(crashLog, $"[{DateTime.Now:yyyy-MM-dd HH:mm:ss}] {ex}{Environment.NewLine}{Environment.NewLine}", Encoding.UTF8);
        }
        catch (IOException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }

        try
        {
            MessageBox.Show(ex.Message, "YT 下載器", MessageBoxButtons.OK, MessageBoxIcon.Error);
        }
        catch (InvalidOperationException)
        {
        }
    }
}
