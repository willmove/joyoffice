"""Observe the first OS-presented frame containing a calibrated window region."""
from collections import deque
from contextlib import contextmanager
import platform
import subprocess
from threading import Condition, Thread

from probe_native_ime import run


# UST and CLOCK_MONOTONIC are sampled by different parts of the display stack.
# Keep this allowance well below one refresh interval. Never backdate a late crop.
MAX_LEAD_NS = 1_000_000
MAX_AGE_NS = 16_000_000


def present_time(ust, received, stats):
    """Return a bounded presentation timestamp, or None for an unusable crop."""
    lead = ust - received
    stats["events"] += 1
    if ust <= 0 or received <= 0 or lead > MAX_LEAD_NS:
        stats["invalid"] += 1
        return None
    if lead < -MAX_AGE_NS:
        stats["stale"] += 1
        return None
    if lead > 0:
        stats["clamped"] += 1
        stats["maxLeadNs"] = max(stats["maxLeadNs"], lead)
        return received
    return ust


def present_stats():
    return dict(events=0, invalid=0, stale=0, clamped=0, maxLeadNs=0)


@contextmanager
def display_stream(helper, pid, crop, directory):
    mac = platform.system() == "Darwin"
    target = str(pid) if mac else run("xdotool", "search", "--onlyvisible", "--pid", str(pid)).splitlines()[0]
    frames = deque(maxlen=1024)
    condition = Condition()
    stats = {} if mac else present_stats()
    errors = []
    with (directory / "display.log").open("w") as log:
        proc = subprocess.Popen([helper, target, *map(str, crop)], stdout=subprocess.PIPE, stderr=log, text=True)

        def read():
            try:
                for line in proc.stdout:
                    if line.strip() == "ready":
                        continue
                    fields = tuple(map(int, line.split()))
                    with condition:
                        if mac:
                            ns, fingerprint = fields
                        else:
                            if len(fields) != 3:
                                raise ValueError("rebuild the X11 observer from desktop_frames/xpresent.c")
                            ust, received, fingerprint = fields
                            ns = present_time(ust, received, stats)
                            if ns is None:
                                continue
                        frames.append((ns, fingerprint))
                        condition.notify_all()
            except (OSError, ValueError) as exc:
                with condition:
                    errors.append(str(exc))
            finally:
                with condition:
                    errors.append("display observer stream closed")
                    condition.notify_all()

        reader = Thread(target=read, daemon=True)
        reader.start()

        def match(after, wanted=None, timeout=5):
            with condition:
                def first():
                    if errors:
                        raise RuntimeError(errors[0])
                    return next(((ns, h) for ns, h in frames if ns >= after and (wanted is None or h == wanted)), None)

                result = condition.wait_for(first, timeout=timeout)
                if result is None:
                    raise TimeoutError(f"no matching displayed sample after {after}, expected {wanted}, "
                                       f"timing {stats}, last frames {list(frames)[-5:]}")
                return result
        try:
            yield frames, match, stats
        finally:
            proc.terminate()
            proc.wait(timeout=5)
            reader.join(2)
            proc.stdout.close()
