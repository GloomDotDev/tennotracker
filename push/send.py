"""Sends reset, Baro Ki'Teer and alert notices to saved devices. .github/workflows/push.yml runs it every
few minutes. Each PUSH_DEVICE_n secret holds a setup code made in the site's Settings.

The job's log is public, so nothing from a code is ever printed."""
import json
import os
import sys
import time
import urllib.request
from datetime import datetime, timedelta
from zoneinfo import ZoneInfo

from pywebpush import WebPushException, webpush

API = "https://api.warframestat.us/pc"
BACKUP = "https://raw.githubusercontent.com/{repo}/feed/feed.json"
HOUR = 3600
DAY = 24 * HOUR
# A reset noticed later than this is old news.
FRESH = 3 * HOUR
# The backup copy is no use once it is older than this.
BACKUP_MAX_AGE = 36 * HOUR
# Baro Ki'Teer's arrival on Friday 2026-12-25, as a day number since 1970-01-01 (as in src/reset.rs).
BARO_ANCHOR = 20812
# Far more alerts than this means a broken feed.
MOST = 50
DEVICES = 3


def fetch(url):
    """The JSON at `url`, or None."""
    try:
        request = urllib.request.Request(url, headers={"User-Agent": "tennotracker-push", "Accept": "application/json"})
        with urllib.request.urlopen(request, timeout=20) as answer:
            return json.loads(answer.read(2_000_000))
    except Exception:
        return None


def seconds(iso):
    try:
        return datetime.fromisoformat(iso).timestamp()
    except (TypeError, ValueError):
        return 0


def world(now, repo):
    """The live alerts and Baro's visit, from the live service or else the backup. Either may be None."""
    alerts = fetch(f"{API}/alerts?language=en")
    trader = fetch(f"{API}/voidTrader")
    if not isinstance(alerts, list) or not isinstance(trader, dict):
        copy = fetch(BACKUP.format(repo=repo))
        if isinstance(copy, dict) and now - seconds(copy.get("updated")) < BACKUP_MAX_AGE:
            alerts = alerts if isinstance(alerts, list) else copy.get("alerts")
            trader = trader if isinstance(trader, dict) else copy.get("voidTrader")
    return (alerts if isinstance(alerts, list) else None), (trader if isinstance(trader, dict) else None)


def built_in_leaves(now):
    """When Baro leaves, by the calendar alone, if he is in a relay at `now`."""
    last = (int(now // DAY) - BARO_ANCHOR) // 14
    for visit in (last, last - 1):
        day = datetime(1970, 1, 1) + timedelta(days=BARO_ANCHOR + 14 * visit)
        arrives = day.replace(hour=9, tzinfo=ZoneInfo("America/New_York")).timestamp()
        if arrives <= now < arrives + 2 * DAY:
            return arrives + 2 * DAY
    return None


def baro_visit(now, trader):
    """The visit in progress as (number, relay, when he leaves), or None."""
    arrives = seconds((trader or {}).get("activation"))
    leaves = seconds((trader or {}).get("expiry"))
    if arrives and leaves > now:
        if now < arrives:
            return None
        relay = str(trader.get("location") or "")
    else:
        leaves, relay = built_in_leaves(now), ""
        if not leaves:
            return None
    return (int((now // DAY - BARO_ANCHOR + 7) // 14), relay, leaves)


def left(span):
    minutes = max(0, int(span)) // 60
    days, hours, minutes = minutes // 1440, minutes // 60 % 24, minutes % 60
    if days:
        return f"{days}d {hours}h"
    return f"{hours}h {minutes}m" if hours else f"{minutes}m"


def read_alerts(entries):
    """The same wording as src/alerts.rs, gifts first. An entry that cannot be read is left out."""
    out = []
    for raw in entries:
        try:
            mission = raw.get("mission") or {}
            reward = mission.get("reward") or {}
            parts = [str(item) for item in reward.get("items") or []]
            for counted in reward.get("countedItems") or []:
                count, name = int(counted.get("count") or 0), str(counted.get("type") or "")
                parts.append(f"{count}× {name}" if count > 1 else name)
            if reward.get("credits"):
                parts.append(f"{reward['credits']} credits")
            texts = [str(mission.get("description") or ""), str(raw.get("tag") or "")]
            out.append({
                "id": str(raw["id"]),
                "title": next((text for text in texts if text), "Alert"),
                "reward": ", ".join(parts),
                "ends": seconds(raw.get("expiry")),
                "gift": any("gift" in text.lower() and "lotus" in text.lower() for text in texts),
            })
        except Exception:
            continue
    out.sort(key=lambda alert: (not alert["gift"], alert["ends"]))
    return out[:MOST]


def due(state, now, baro, alerts):
    """What there is to announce, and the state to keep. Each notice is (kind, title, body, tag, seconds it
    stays worth delivering). The first run only takes note, so that setting up does not set off a burst."""
    day = int(now // DAY)
    week = (day - 4) // 7
    started = bool(state.get("started"))
    after = dict(state, started=True, day=day, week=week)
    notices = []
    if started and day > state.get("day", day) and now % DAY < FRESH:
        if week > state.get("week", week):
            title, body = "Weekly reset", "Your dailies and weeklies have reset."
        else:
            title, body = "Dailies have reset", "A new day of tasks is ready."
        notices.append(("reset", title, body, f"reset:{day}", 6 * HOUR))
    if baro:
        visit, relay, leaves = baro
        if started and state.get("baro") != visit:
            where = f"At {relay}. " if relay else ""
            notices.append(("baro", "Baro Ki'Teer has arrived", f"{where}Leaves in {left(leaves - now)}.", f"baro:{visit}", leaves - now))
        after["baro"] = visit
    if alerts is not None:
        known = state.get("alerts")
        if known is not None:
            new = [alert for alert in alerts if alert["id"] not in known and alert["ends"] > now]
            if len(new) > 3:
                rewards = ", ".join(alert["reward"] for alert in new if alert["reward"])[:160]
                keep = max(alert["ends"] for alert in new) - now
                notices.append(("alerts", f"{len(new)} new alerts", rewards, f"alerts:{new[0]['id']}", keep))
            else:
                for alert in new:
                    body = ". ".join(filter(None, [alert["reward"], f"Ends in {left(alert['ends'] - now)}."]))
                    notices.append(("alerts", alert["title"], body, f"alert:{alert['id']}", alert["ends"] - now))
        ids = [alert["id"] for alert in alerts]
        after["alerts"] = (ids + [old for old in known or [] if old not in ids])[:200]
    return notices, after


def devices():
    for number in range(1, DEVICES + 1):
        raw = os.environ.get(f"PUSH_DEVICE_{number}", "").strip()
        if not raw:
            continue
        try:
            code = json.loads(raw)
            endpoint = code["subscription"]["endpoint"]
            # Plain http is only ever this computer, for testing.
            assert endpoint.startswith(("https://", "http://127.0.0.1:"))
            device = (number, code["subscription"], str(code["key"]), set(code.get("kinds", [])))
        except Exception:
            print(f"::warning::PUSH_DEVICE_{number} does not hold a setup code. Make one again in Settings.")
            continue
        yield device


def contact(repo):
    """Who the push service can reach about these. The signing library takes an https address with no path."""
    return f"https://{repo.split('/')[0].lower()}.github.io"


def send(device, notice, repo):
    number, subscription, key, _ = device
    _, title, body, tag, keep = notice
    try:
        webpush(subscription, json.dumps({"title": title, "body": body, "tag": tag}), vapid_private_key=key,
                vapid_claims={"sub": contact(repo)}, ttl=max(60, int(keep)), timeout=20)
        return True
    except WebPushException as error:
        status = None if error.response is None else error.response.status_code
        if status in (404, 410):
            print(f"::warning::PUSH_DEVICE_{number} is no longer registered. Make a new code in Settings.")
        else:
            print(f"::warning::PUSH_DEVICE_{number}: the push service refused the notice (status {status}).")
    except Exception as error:
        print(f"::warning::PUSH_DEVICE_{number}: could not send ({type(error).__name__}).")
    return False


def main(path):
    repo = os.environ.get("GITHUB_REPOSITORY", "GloomDotDev/tennotracker")
    found = list(devices())
    if not found:
        print("No devices are set up.")
        return 0
    now = time.time()
    if os.environ.get("TEST") == "true":
        notice = ("test", "Tenno Tracker", "Notices from GitHub are working.", f"test:{int(now)}", 600)
        sent = sum(send(device, notice, repo) for device in found)
        print(f"Test notice sent to {sent} of {len(found)} devices.")
        return 0 if sent == len(found) else 1
    try:
        with open(path, encoding="utf-8") as file:
            state = json.load(file)
        assert isinstance(state, dict)
    except Exception:
        state = {}
    alerts, trader = world(now, repo)
    if alerts is None:
        print("::warning::No alert feed could be reached.")
    notices, after = due(state, now, baro_visit(now, trader), None if alerts is None else read_alerts(alerts))
    for device in found:
        for notice in notices:
            if notice[0] in device[3]:
                send(device, notice, repo)
    if after != state:
        os.makedirs(os.path.dirname(path) or ".", exist_ok=True)
        with open(path, "w", encoding="utf-8") as file:
            json.dump(after, file)
        if output := os.environ.get("GITHUB_OUTPUT"):
            with open(output, "a", encoding="utf-8") as file:
                file.write("changed=true\n")
    print(f"{len(notices)} new notice(s), {len(found)} device(s).")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
