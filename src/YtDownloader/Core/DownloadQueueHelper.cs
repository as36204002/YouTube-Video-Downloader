namespace YtDownloader.Core;

public readonly record struct EnqueueBatchResult(
    IReadOnlyList<DownloadJob> AddedJobs,
    int DuplicateCount)
{
    public int AddedCount => AddedJobs.Count;
    public bool HasAnyValidUrl => AddedCount > 0 || DuplicateCount > 0;
    public bool ShouldStartQueue => AddedCount > 0;
}

/// <summary>
/// 封裝佇列去重規劃與摘要文字格式化邏輯，讓排程決策與提示文字可獨立單元測試。
/// </summary>
public static class DownloadQueueHelper
{
    public static bool CanRetry(DownloadJob job)
    {
        ArgumentNullException.ThrowIfNull(job);
        return job.State is JobState.Failed or JobState.Stopped or JobState.Completed;
    }

    public static EnqueueBatchResult PlanEnqueue(
        IReadOnlyList<DownloadJob> existingJobs,
        IEnumerable<string> urls,
        MediaFormat format,
        Func<string, DownloadJob> jobFactory)
    {
        ArgumentNullException.ThrowIfNull(existingJobs);
        ArgumentNullException.ThrowIfNull(urls);
        ArgumentNullException.ThrowIfNull(jobFactory);

        var activeUrls = new HashSet<string>(StringComparer.Ordinal);
        foreach (DownloadJob existing in existingJobs)
        {
            if (existing.Format == format && existing.IsDuplicateCandidate)
            {
                activeUrls.Add(existing.Url);
            }
        }

        var added = new List<DownloadJob>();
        int duplicateCount = 0;

        foreach (string url in urls)
        {
            if (!activeUrls.Add(url))
            {
                duplicateCount++;
                continue;
            }

            added.Add(jobFactory(url));
        }

        return new EnqueueBatchResult(added, duplicateCount);
    }

    public static string FormatSummary(IReadOnlyCollection<DownloadJob> jobs, int skippedDuplicates = 0)
    {
        ArgumentNullException.ThrowIfNull(jobs);

        int doneCount = 0;
        int failedCount = 0;
        foreach (DownloadJob job in jobs)
        {
            if (job.State == JobState.Completed)
            {
                doneCount++;
            }
            else if (job.State == JobState.Failed)
            {
                failedCount++;
            }
        }

        string summary = jobs.Count == 0
            ? "佇列是空的"
            : $"共 {jobs.Count} 項　完成 {doneCount}" + (failedCount > 0 ? $"　失敗 {failedCount}" : string.Empty);

        if (skippedDuplicates > 0)
        {
            summary += $"　已在佇列中，略過 {skippedDuplicates} 項";
        }

        return summary;
    }
}
