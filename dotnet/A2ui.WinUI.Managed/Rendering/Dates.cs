using System.Globalization;

namespace A2ui.WinUI;

/// <summary>ISO 8601 strings in the data model ↔ picker values (port of <c>dates.rs</c>).</summary>
internal static class Dates
{
    public readonly record struct Date(long Year, int Month, int Day);
    public readonly record struct Time(int Hour, int Minute, int Second);

    static long? ParseLong(string? s) => s is not null && long.TryParse(s, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var v) ? v : null;
    static int? ParseUInt(string? s) => s is not null && uint.TryParse(s, NumberStyles.AllowLeadingSign, CultureInfo.InvariantCulture, out var v) && v <= int.MaxValue ? (int)v : null;
    static string? Prefix2(string s) => s.Length >= 2 && s.Take(2).All(c => c < 0x80) ? s[..2] : null;

    /// <summary>Splits <c>YYYY-MM-DD</c>, <c>HH:MM[:SS]</c> or <c>YYYY-MM-DDTHH:MM[:SS]</c>.</summary>
    public static (Date? Date, Time? Time) Split(string value)
    {
        value = value.Trim();
        string? datePart, timePart;
        var sep = value.IndexOfAny(['T', ' ']);
        if (sep >= 0)
        {
            datePart = value[..sep];
            timePart = value[(sep + 1)..];
        }
        else if (value.Contains(':'))
        {
            datePart = null;
            timePart = value;
        }
        else
        {
            datePart = value;
            timePart = null;
        }
        Date? date = null;
        if (datePart is not null)
        {
            var it = datePart.Split('-', 3);
            if (it.Length == 3 && ParseLong(it[0]) is { } y && ParseUInt(it[1]) is { } m && Prefix2(it[2]) is { } dd && ParseUInt(dd) is { } d
                && m is >= 1 and <= 12 && d is >= 1 and <= 31)
                date = new Date(y, m, d);
        }
        Time? time = null;
        if (timePart is not null)
        {
            var it = timePart.Split(':', 3);
            if (it.Length >= 2 && ParseUInt(it[0]) is { } h && Prefix2(it[1]) is { } mm && ParseUInt(mm) is { } mi)
            {
                var s = it.Length == 3 && Prefix2(it[2]) is { } ss && ParseUInt(ss) is { } sv ? sv : 0;
                if (h < 24 && mi < 60 && s < 61)
                    time = new Time(h, mi, s);
            }
        }
        return (date, time);
    }

    static string Pad4(long y) => y >= 0 ? y.ToString("0000", CultureInfo.InvariantCulture) : "-" + (-y).ToString("000", CultureInfo.InvariantCulture);

    public static string Format(Date? date, Time? time) => (date, time) switch
    {
        ({ } d, { } t) => $"{Pad4(d.Year)}-{d.Month:00}-{d.Day:00}T{t.Hour:00}:{t.Minute:00}:{t.Second:00}",
        ({ } d, null) => $"{Pad4(d.Year)}-{d.Month:00}-{d.Day:00}",
        (null, { } t) => $"{t.Hour:00}:{t.Minute:00}:{t.Second:00}",
        _ => "",
    };

    /// <summary>The date at 12:00 UTC, so every time zone within ±11 h shows the same calendar day.</summary>
    /// <remarks>Computed from the day number, as dates.rs does, so a day past the month's end rolls
    /// over (February 31st is March 3rd). Dates outside 0001..9999 (which DateTimeOffset cannot hold)
    /// are clamped to its range.</remarks>
    public static DateTimeOffset ToDateTime(Date date)
    {
        var y = date.Month <= 2 ? date.Year - 1 : date.Year;
        var era = (long)Math.Floor(y / 400.0);
        var yoe = y - era * 400;
        long mp = (date.Month + 9) % 12;
        var doy = (153 * mp + 2) / 5 + date.Day - 1;
        var doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        var days = era * 146_097 + doe - 719_468;
        var min = (DateTimeOffset.MinValue - DateTimeOffset.UnixEpoch).TotalDays;
        var max = (DateTimeOffset.MaxValue - DateTimeOffset.UnixEpoch).TotalDays - 1;
        return DateTimeOffset.UnixEpoch.AddDays(Math.Clamp(days, Math.Ceiling(min), Math.Floor(max))).AddHours(12);
    }

    /// <summary>Calendar day of a picker value (rounded to the nearest day, matching <see cref="ToDateTime"/>).</summary>
    public static Date FromDateTime(DateTimeOffset value)
    {
        var utc = value.UtcDateTime.AddHours(12);
        return new Date(utc.Year, utc.Month, utc.Day);
    }

    public static TimeSpan ToTimeSpan(Time time) => new(time.Hour, time.Minute, time.Second);

    public static Time FromTimeSpan(TimeSpan value)
    {
        var secs = (long)Math.Floor(value.TotalSeconds) % 86_400;
        if (secs < 0)
            secs += 86_400;
        return new Time((int)(secs / 3600), (int)(secs % 3600 / 60), (int)(secs % 60));
    }
}
