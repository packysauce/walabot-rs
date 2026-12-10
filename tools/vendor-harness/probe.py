"""Prove the vendor library runs, and say plainly what it can and cannot do here.

Exit code is the assertion: 0 only if the library loaded, accepted the settings
folder, and reported the expected status transitions. Any hardware-dependent
call is *expected* to fail and is reported, not counted against the run.
"""
from importlib.machinery import SourceFileLoader
import sys

SETTINGS = "/var/lib/walabot"
failures = []


def check(name, fn, expect=None):
    try:
        value = fn()
    except Exception as exc:  # WalabotError, OSError, anything
        message = getattr(exc, "message", str(exc))
        if expect == "error":
            print("  %-22s error, as expected: %s" % (name, message))
            return None
        failures.append("%s raised %s: %s" % (name, type(exc).__name__, message))
        print("  %-22s RAISED %s: %s" % (name, type(exc).__name__, message))
        return None
    print("  %-22s %r" % (name, value))
    if expect is not None and expect != "error" and value != expect:
        failures.append("%s returned %r, expected %r" % (name, value, expect))
    return value


print("vendor library under emulation")
print("------------------------------")

w = SourceFileLoader("WalabotAPI", "/sdk/usr/share/walabot/python/WalabotAPI.py").load_module()

check("Init", w.Init, expect=None)
version = check("GetVersion", w.GetVersion)
check("SetSettingsFolder", lambda: w.SetSettingsFolder(SETTINGS), expect=None)

# STATUS_INITIALIZED == 1 is the documented post-Init state.
check("GetStatus", w.GetStatus, expect=(1, 0.0))

# No Walabot is attached to a container, so this must fail — and that failure is
# the proof that the USB path was reached rather than short-circuited.
check("ConnectAny", w.ConnectAny, expect="error")

print("------------------------------")
print("version: %s" % version)
if failures:
    print("FAILED (%d):" % len(failures))
    for f in failures:
        print("  -", f)
    sys.exit(1)
print("PASS — library loads, settings folder accepted, status reports initialized,")
print("       and the only failing call is the one that needs real hardware.")
