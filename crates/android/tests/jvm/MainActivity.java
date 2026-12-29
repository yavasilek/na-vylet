package com.yavasilek.navylet;

/** A JDK test double for the Android SDK, linked to the production Rust bridge. */
public final class MainActivity {
    private static native void nativeBind();
    private static native void nativeBack();
    private static native void nativeInsets(int left, int top, int right, int bottom);
    private static native int nativeProbe();
    private static boolean initial = true;
    private static int vibrationCount;
    private static int status;
    private static int downloadCalls;
    private static int notificationSettings;
    private static boolean invalidDownload;
    private static final String PACKAGE = """
            {"package":"com.yavasilek.navylet","version_name":"0.1.0","version_code":1,
            "min_sdk":26,"debuggable":false,"signers":[],"has_library":true}
            """;

    static String bridge(String request) {
        if (initial) {
            initial = false;
            throw new IllegalStateException("Deliberate JNI recovery test");
        }
        if (request.contains("\"cmd\":\"files\"")) return "/тест/слоты";
        if (request.contains("\"cmd\":\"device\"")) {
            return "{\"installed\":" + PACKAGE + ",\"api\":36,\"abis\":[\"arm64-v8a\"],"
                + "\"free_bytes\":9000000000,\"files_dir\":\"/тест/слоты\",\"cache_dir\":\"/тест/кэш\"}";
        }
        if (request.contains("\"cmd\":\"inspect\"") && request.contains("/тест/кэш/payload-17.apk")) {
            return PACKAGE.replace("\"version_code\":1", "\"version_code\":2");
        }
        if (request.contains("\"cmd\":\"permission\"")) return "false";
        if (request.contains("\"cmd\":\"settings\"")) return "!Доступ запрещён";
        if (request.contains("\"cmd\":\"notification_settings\"")) {
            if (downloadCalls != 2) invalidDownload = true;
            notificationSettings++;
            return "!Настройки недоступны";
        }
        if (request.contains("\"cmd\":\"download_")) {
            int step = downloadCalls++;
            boolean end = step == 3 || step == 5;
            String op = step == 3 ? "18446744073709551614" : "18446744073709551615";
            long done = step == 1 ? 25165824 : step == 4 ? 50331648 : 0;
            String command = end ? "download_finished" : "download_progress";
            if (!request.contains("\"cmd\":\"" + command + "\"")
                    || !request.contains("\"op\":\"" + op + "\"")
                    || (!end && (!request.contains("\"done\":" + done)
                    || !request.contains("\"total\":50331648")))) {
                invalidDownload = true;
            }
            // A platform notification failure must not poison JNI or the worker.
            if (step == 1) throw new IllegalStateException("Notification unavailable");
            return "ok";
        }
        if (request.contains("\"cmd\":\"install\"") && request.contains("\"op\":\"18446744073709551615\"")
                && request.contains("\"size\":50331648") && request.contains("\"code\":2")
                && request.contains("\"sha\":\"" + "a".repeat(64) + "\"")) {
            return "ok";
        }
        if (request.contains("\"cmd\":\"status\"")) {
            return new String[] {"none", "pending", "Установка отменена", "installed"}[status++];
        }
        if (request.contains("\"cmd\":\"vibrate\"")) {
            vibrationCount++;
            return "ok";
        }
        throw new AssertionError("Unexpected bridge query");
    }

    public static void main(String[] args) throws Exception {
        System.load(args[0]);
        nativeBind();
        nativeInsets(4, 79, -1, 27);
        nativeBack();
        if (nativeProbe() != 1 || vibrationCount != 2048 || status != 4
                || invalidDownload || downloadCalls != 6 || notificationSettings != 1) throw new AssertionError();
        System.out.println("JNI OK: worker attachment, exception recovery, UTF-8, gestures, download lifecycle, update protocol, 2048 frames");
    }
}
