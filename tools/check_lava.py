#!/usr/bin/env python3
"""Dependency-free level design checks, not a game engine or an Android test."""
from pathlib import Path
import json
import math
import sys

DEFAULT = Path(__file__).resolve().parents[1] / "assets/levels/lava_rise_01.json"

def check(condition, msg):
    if not condition:
        raise ValueError(msg)

def smooth(u):
    u = max(0., min(1., u))
    return u * u * (3. - 2. * u)

def centerline(track, s):
    u = max(0., s - track["start_flat_m"])
    step = track["ramp_m"] + track["landing_m"]
    xs = track["center_x_m"]
    i = min(int(u / step), len(xs) - 2)
    v = min(1., (u - step * i) / track["ramp_m"])
    return xs[i] + (xs[i+1] - xs[i]) * smooth(v), (i + v) * track["rise_per_ramp_m"]

def lava_y(cfg, mode, t):
    return cfg["lava"]["initial_y_m"] + max(0., t-mode["lava_starts_s"]) * mode["lava_mps"]

def example_input(track, s, auto):
    """Lateral target in metres. 'pro' describes one possible human input trace."""
    d = 0.
    for barrier in track["barriers"]:
        gap = abs(s - barrier["s_m"])
        if auto:
            a, b = track["assist_approach_m"], track["assist_plateau_half_m"]
            weight = smooth((a - gap) / (a - b))
        else:
            weight = max(0., min(1., (6.-gap) / 4.))
        d += weight * barrier["safe_d_m"]
    return d

def route(cfg, key, idle=False):
    mode, tr, runner = cfg["presets"][key], cfg["track"], cfg["runner"]
    hz, radius = cfg["tick_hz"], runner["radius_m"]
    speed = mode["assisted_forward_mps"] or runner["max_forward_mps"]
    s, d, wet, max_side, lowest_clearance = 0., 0., 0, 0., math.inf
    for tick in range(1, mode["round_seconds"] * hz + 1):
        t = tick / hz
        if not idle:
            s = min(tr["finish_s_m"], s + speed * min(1., t / runner["start_ramp_s"]) / hz)
        old, d = d, example_input(tr, s, mode["auto_route"])
        max_side = max(max_side, abs(d - old) * hz)
        check(max_side <= runner["max_lateral_mps"] + 1e-7, f"{key}: excessive side speed")
        check(abs(d) + radius <= tr["width_m"] / 2, f"{key}: off edge at {s}")
        for barrier in tr["barriers"]:
            if abs(s - barrier["s_m"]) <= barrier["thickness_m"] / 2 + radius:
                left, right = barrier["blocked_d_m"]
                clearance = max(left-d, d-right) - radius
                lowest_clearance = min(lowest_clearance, clearance)
                check(clearance > 0, f"{key}: barrier collision at {s}")
        if s >= tr["finish_s_m"]:
            return "finish", tick, t, max_side, lowest_clearance
        _, height = centerline(tr, s)
        wet = wet + 1 if height <= lava_y(cfg, mode, t) else 0
        if wet >= cfg["lava"]["contact_ticks"]:
            return "lava", tick, t, max_side, lowest_clearance
    return "timeout", tick, t, max_side, lowest_clearance

def main(path):
    cfg = json.loads(path.read_text(encoding="utf-8"))
    tr = cfg["track"]
    check(cfg["schema"] == 1 and cfg["tick_hz"] == 60, "unsupported level version or tick rate")
    step = tr["ramp_m"] + tr["landing_m"]
    check(tr["finish_s_m"] == tr["start_flat_m"] + (len(tr["center_x_m"])-1) * step, "bad length")
    check(math.isclose(centerline(tr, tr["finish_s_m"])[1], 12.), "bad final height")
    check(len(tr["barriers"]) == 3, "expected three barriers")
    check(0 < tr["assist_plateau_half_m"] < tr["assist_approach_m"], "bad assistance range")
    for b in tr["barriers"]:
        left, right = b["blocked_d_m"]
        check(-tr["width_m"]/2 <= left < right <= tr["width_m"]/2, "bad barrier extent")
        check(max(left+tr["width_m"]/2, tr["width_m"]/2-right) >= 2.0, "gap < 2 m")
    for s in tr["checkpoints_s_m"]:
        check(s == 0 or (s-tr["start_flat_m"]) % step >= tr["ramp_m"], "checkpoint on slope")
        check(all(abs(s-b["s_m"]) > 1.5 for b in tr["barriers"]), "unsafe checkpoint")
    for key in ("rookie", "pro"):
        result, tick, sec, side, clearance = route(cfg, key)
        check(result == "finish" and math.isfinite(clearance), f"{key}: no viable path")
        loss, lost_tick, lost_sec, _, _ = route(cfg, key, idle=True)
        check(loss == "lava", f"{key}: idle must lose to lava")
        print(f"{key}: finish {tick} ticks / {sec:.2f} s, max lateral {side:.2f} m/s, "
              f"barrier clearance {clearance:.2f} m, idle contact limit {lost_tick} ticks / {lost_sec:.2f} s")
    print("PASS: geometric baseline only. No competitors, rescue, 3D renderer or APK tested.")

if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else DEFAULT)
