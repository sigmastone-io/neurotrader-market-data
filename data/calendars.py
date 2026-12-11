# SPDX-FileCopyrightText: 2026 Sigmastone OÜ
# SPDX-License-Identifier: MPL-2.0
"""Writes data/v3/calendars.json: the trading sessions of the markets that close.

A crypto venue trades around the clock and has no calendar. A stock venue opens
and closes, and the engine needs to know when: a live run sleeps through the
night instead of reporting lag, and a Day order expires at the close.

No broker or data provider publishes a calendar every one of them can read, so
the sessions are written out here as data, one [open, close] pair of Unix
seconds per trading day. The rules below produce them; the published lists
checked at the end are what the rules are held to. A year beyond `LAST_YEAR`
is not covered, and the engine refuses rather than guesses there.

Run from the repository root: python data/calendars.py
"""

import datetime as dt
import json
import pathlib
from zoneinfo import ZoneInfo

FIRST_YEAR = 2018
LAST_YEAR = 2028

NEW_YORK = ZoneInfo("America/New_York")
OPEN = dt.time(9, 30)
CLOSE = dt.time(16, 0)
EARLY_CLOSE = dt.time(13, 0)

# Closures the rules cannot produce: national days of mourning.
SPECIAL_CLOSURES = {
    dt.date(2018, 12, 5): "George H. W. Bush",
    dt.date(2025, 1, 9): "Jimmy Carter",
}


def easter(year: int) -> dt.date:
    """Gregorian Easter Sunday (the anonymous Gregorian algorithm)."""
    a = year % 19
    b, c = divmod(year, 100)
    d, e = divmod(b, 4)
    f = (b + 8) // 25
    g = (b - f + 1) // 3
    h = (19 * a + b - d - g + 15) % 30
    i, k = divmod(c, 4)
    l = (32 + 2 * e + 2 * i - h - k) % 7
    m = (a + 11 * h + 22 * l) // 451
    month, day = divmod(h + l - 7 * m + 114, 31)
    return dt.date(year, month, day + 1)


def nth_weekday(year: int, month: int, weekday: int, n: int) -> dt.date:
    """The n-th `weekday` (Monday 0) of the month; n = -1 is the last."""
    if n > 0:
        first = dt.date(year, month, 1)
        return first + dt.timedelta(days=(weekday - first.weekday()) % 7 + 7 * (n - 1))
    following = dt.date(year + (month == 12), month % 12 + 1, 1)
    last = following - dt.timedelta(days=1)
    return last - dt.timedelta(days=(last.weekday() - weekday) % 7)


def observed(day: dt.date) -> dt.date:
    """NYSE Rule 7.2: a Saturday holiday is taken on the Friday, a Sunday one on the Monday."""
    if day.weekday() == 5:
        return day - dt.timedelta(days=1)
    if day.weekday() == 6:
        return day + dt.timedelta(days=1)
    return day


def holidays(year: int) -> set[dt.date]:
    days = {
        nth_weekday(year, 1, 0, 3),  # Martin Luther King, Jr. Day
        nth_weekday(year, 2, 0, 3),  # Washington's Birthday
        easter(year) - dt.timedelta(days=2),  # Good Friday
        nth_weekday(year, 5, 0, -1),  # Memorial Day
        observed(dt.date(year, 7, 4)),  # Independence Day
        nth_weekday(year, 9, 0, 1),  # Labor Day
        nth_weekday(year, 11, 3, 4),  # Thanksgiving Day
        observed(dt.date(year, 12, 25)),  # Christmas Day
    }
    # New Year's Day on a Saturday is not taken on the Friday before, which
    # would fall in the old year (NYSE 2022, 2028).
    new_year = dt.date(year, 1, 1)
    if new_year.weekday() != 5:
        days.add(observed(new_year))
    if year >= 2022:
        days.add(observed(dt.date(year, 6, 19)))  # Juneteenth
    days |= {day for day in SPECIAL_CLOSURES if day.year == year}
    return days


def early_closes(year: int) -> set[dt.date]:
    days = {nth_weekday(year, 11, 3, 4) + dt.timedelta(days=1)}  # the day after Thanksgiving
    # 3 July and 24 December close early when they are a weekday and not
    # themselves the observed holiday, that is Monday to Thursday.
    for day in (dt.date(year, 7, 3), dt.date(year, 12, 24)):
        if day.weekday() <= 3:
            days.add(day)
    return days


def unix(day: dt.date, time: dt.time) -> int:
    return int(dt.datetime.combine(day, time, NEW_YORK).timestamp())


def us_equity() -> dict:
    sessions = []
    first, last = dt.date(FIRST_YEAR, 1, 1), dt.date(LAST_YEAR, 12, 31)
    closed = set().union(*(holidays(year) for year in range(FIRST_YEAR, LAST_YEAR + 1)))
    early = set().union(*(early_closes(year) for year in range(FIRST_YEAR, LAST_YEAR + 1)))
    assert not closed & early
    day = first
    while day <= last:
        if day.weekday() < 5 and day not in closed:
            sessions.append([unix(day, OPEN), unix(day, EARLY_CLOSE if day in early else CLOSE)])
        day += dt.timedelta(days=1)
    return {
        "code": "us-equity",
        "name": "US equities, regular hours",
        "zone": "America/New_York",
        "venues": ["XNYS", "ARCX", "XASE", "XNAS", "BATS", "us"],
        "first_day": first.isoformat(),
        "last_day": last.isoformat(),
        "from": unix(first, dt.time(0)),
        "until": unix(last + dt.timedelta(days=1), dt.time(0)),
        "sessions": sessions,
    }


# What NYSE publishes (nyse.com/markets/hours-calendars, read 2026-12-11) for
# the years it lists. The rules must produce exactly these.
PUBLISHED_HOLIDAYS = {
    2026: ["01-01", "01-19", "02-16", "04-03", "05-25", "06-19", "07-03", "09-07", "11-26", "12-25"],
    2027: ["01-01", "01-18", "02-15", "03-26", "05-31", "06-18", "07-05", "09-06", "11-25", "12-24"],
    2028: ["01-17", "02-21", "04-14", "05-29", "06-19", "07-04", "09-04", "11-23", "12-25"],
}
PUBLISHED_EARLY_CLOSES = {
    2026: ["11-27", "12-24"],
    2027: ["11-26"],
    2028: ["07-03", "11-24"],
}


def check() -> None:
    for year, published in PUBLISHED_HOLIDAYS.items():
        expected = {dt.date.fromisoformat(f"{year}-{day}") for day in published}
        assert holidays(year) == expected, (year, sorted(holidays(year) ^ expected))
    for year, published in PUBLISHED_EARLY_CLOSES.items():
        expected = {dt.date.fromisoformat(f"{year}-{day}") for day in published}
        assert early_closes(year) == expected, (year, sorted(early_closes(year) ^ expected))


if __name__ == "__main__":
    check()
    path = pathlib.Path(__file__).parent / "v3" / "calendars.json"
    calendars = [us_equity()]
    with path.open("w", encoding="utf-8", newline="\n") as file:
        json.dump(calendars, file, separators=(",", ":"))
        file.write("\n")
    print(f"{path}: {sum(len(c['sessions']) for c in calendars)} sessions")
