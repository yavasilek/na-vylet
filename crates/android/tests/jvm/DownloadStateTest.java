package com.yavasilek.navylet;

import static com.yavasilek.navylet.DownloadState.Action.*;

/** Exercise the production state machine without a device or a real transfer. */
final class DownloadStateTest {
    private static void check(boolean condition) {
        if (!condition) throw new AssertionError();
    }

    private static void lifecycle() {
        DownloadState state = new DownloadState();
        check(state.progress(0, 0, 100, true, 0) == NONE);
        check(state.progress(10, 50, 100, true, 0) == NONE);
        check(state.progress(10, 0, 0, true, 0) == NONE);
        check(state.progress(10, 0, 100, false, 0) == NONE);
        check(state.progress(10, 0, 100, true, 1) == NONE);
        check(state.active() == 0);

        check(state.progress(11, 0, 1000, true, 10) == START);
        check(state.progress(11, 0, 1000, true, 11) == NONE);
        check(state.progress(11, 333, 1000, false, 250) == NONE);
        // Even a slow onStartCommand reads the worker's latest progress.
        check(state.percent(11) == 33);
        check(state.progress(11, 390, 1000, false, 509) == NONE);
        check(state.progress(11, 411, 1000, false, 510) == REFRESH);
        check(state.progress(11, 419, 1000, false, 1200) == NONE);
        check(state.progress(11, 500, 900, false, 1250) == NONE);
        check(state.progress(11, -1, 1000, false, 1260) == NONE);
        check(state.progress(11, 1001, 1000, false, 1270) == NONE);
        check(state.percent(11) == 41);
        // A second zero is retry progress, never another service launch.
        check(state.progress(11, 0, 1000, false, 1300) == REFRESH);
        check(state.percent(11) == 0);
        check(state.progress(11, 1000, 1000, false, 1340) == REFRESH);
        check(state.percent(11) == 100 && state.active() == 11);
        check(state.finish(11));
        check(!state.finish(11) && state.active() == 0);
        check(state.percent(11) == -1);
        check(state.progress(11, 0, 1000, true, 2050) == NONE);
    }

    private static void staleCallbacks() {
        DownloadState state = new DownloadState();
        // Finish arrives before the queued Android start.
        check(state.progress(20, 0, 100, true, 0) == START);
        check(state.finish(20));
        check(state.active() == 0 && state.percent(20) == -1);
        check(!state.finish(21));
        check(state.progress(21, 0, 100, true, 1) == NONE);
        check(state.progress(22, 0, 100, true, 2) == START);
        check(state.progress(23, 0, 100, true, 3) == START);
        check(!state.finish(22));
        check(state.progress(22, 0, 100, true, 800) == NONE);
        check(state.progress(22, 80, 100, true, 900) == NONE);
        check(state.active() == 23 && state.percent(23) == 0);
        check(state.percent(22) == -1);
        // Android timeout and an ordinary finish retire the same ID.
        check(state.finish(23));
        check(state.progress(23, 0, 100, true, 910) == NONE);
        check(state.progress(23, 87, 100, false, 920) == NONE);
        check(state.active() == 0);
    }

    private static void unsignedIdentifiers() {
        DownloadState state = new DownloadState();
        check(state.progress(Long.MAX_VALUE, 0, 100, true, 1) == START);
        check(state.progress(Long.MIN_VALUE, 0, 100, true, 2) == START);
        long last = Long.parseUnsignedLong("18446744073709551615");
        check(state.progress(last, 0, 100, true, 3) == START);
        check(!state.finish(Long.MIN_VALUE));
        check(state.progress(Long.MAX_VALUE, 0, 100, true, 4) == NONE);
        check(state.active() == last && state.finish(last));
    }

    public static void main(String[] args) {
        lifecycle();
        staleCallbacks();
        unsignedIdentifiers();
        System.out.println("Download service OK: visibility, rate limit, retries, finish races, unsigned IDs");
    }
}
