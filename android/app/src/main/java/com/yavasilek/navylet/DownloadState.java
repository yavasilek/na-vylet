package com.yavasilek.navylet;

/** One Rust transfer per process. JNI calls and Android callbacks may run on different threads. */
final class DownloadState {
    enum Action { START, REFRESH, NONE }

    private long newest;
    private long active;
    private long length;
    private long lastUpdate;
    private int percent;
    private int shown;

    synchronized Action progress(long id, long done, long total, boolean visible, long now) {
        if (id == 0 || total <= 0 || done < 0 || done > total) return Action.NONE;
        if (id != active) {
            // Only a new explicit download can start a service. A retry can
            // report zero again, even after Android has timed out the service.
            if (done != 0 || Long.compareUnsigned(id, newest) <= 0) return Action.NONE;
            newest = id;
            if (!visible) return Action.NONE;
            active = id;
            length = total;
            lastUpdate = now;
            percent = shown = 0;
            return Action.START;
        }
        if (total != length) return Action.NONE;
        percent = done == total ? 100 : Math.min(99, (int) (100.0 * done / total));
        if (percent == shown || (percent != 100 && now - lastUpdate < 500)) return Action.NONE;
        lastUpdate = now;
        shown = percent;
        return Action.REFRESH;
    }

    synchronized boolean finish(long id) {
        if (Long.compareUnsigned(id, newest) > 0) newest = id;
        if (id == 0 || id != active) return false;
        active = 0;
        return true;
    }

    synchronized long active() { return active; }

    synchronized int percent(long id) {
        return id != 0 && active == id ? percent : -1;
    }
}
