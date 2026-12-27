package com.yavasilek.navylet;

import android.content.Context;
import android.content.pm.ApplicationInfo;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.content.pm.Signature;
import android.os.Build;
import android.os.StatFs;
import java.io.File;
import java.io.IOException;
import java.security.MessageDigest;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;
import org.json.JSONArray;
import org.json.JSONObject;

/** Reports package facts. The Rust updater applies the trust and compatibility policy. */
final class Packages {
    private static final int API = Build.VERSION.SDK_INT;
    private static final int FLAGS = API >= 28
            ? PackageManager.GET_SIGNING_CERTIFICATES : PackageManager.GET_SIGNATURES;

    static PackageInfo installed(Context context) throws PackageManager.NameNotFoundException {
        PackageManager manager = context.getPackageManager();
        return API >= 33
                ? manager.getPackageInfo(context.getPackageName(), PackageManager.PackageInfoFlags.of(FLAGS))
                : manager.getPackageInfo(context.getPackageName(), FLAGS);
    }

    static long code(PackageInfo info) {
        return API >= 28 ? info.getLongVersionCode() : info.versionCode;
    }

    static File privateApk(Context context, String path) throws IOException {
        File apk = new File(path).getCanonicalFile();
        File payloads = new File(context.getCacheDir(), "navylet-payload").getCanonicalFile();
        if (!payloads.equals(apk.getParentFile())
                || !apk.isFile() || !apk.getName().matches("payload-[0-9]+[.]apk")) {
            throw new IOException();
        }
        return apk;
    }

    static JSONObject inspect(Context context, String path) throws Exception {
        PackageManager manager = context.getPackageManager();
        String file = privateApk(context, path).getPath();
        PackageInfo info = API >= 33
                ? manager.getPackageArchiveInfo(file, PackageManager.PackageInfoFlags.of(FLAGS))
                : manager.getPackageArchiveInfo(file, FLAGS);
        return describe(info, file);
    }

    static JSONObject device(Context context) throws Exception {
        PackageInfo own = installed(context);
        return new JSONObject()
                .put("installed", describe(own, own.applicationInfo.sourceDir))
                .put("api", API)
                .put("abis", new JSONArray(Build.SUPPORTED_ABIS))
                .put("free_bytes", new StatFs(context.getCacheDir().getAbsolutePath()).getAvailableBytes())
                .put("files_dir", context.getFilesDir().getAbsolutePath())
                .put("cache_dir", context.getCacheDir().getAbsolutePath());
    }

    private static JSONObject describe(PackageInfo info, String file) throws Exception {
        if (info == null || info.applicationInfo == null || info.versionName == null) throw new IOException();
        Signature[] current = API >= 28
                ? (info.signingInfo == null ? null : info.signingInfo.getApkContentsSigners())
                : info.signatures;
        JSONArray hashes = new JSONArray();
        if (current != null) {
            MessageDigest digest = MessageDigest.getInstance("SHA-256");
            for (Signature cert : current) hashes.put(SessionGuard.hex(digest.digest(cert.toByteArray())));
        }
        boolean library;
        try (ZipFile zip = new ZipFile(file)) {
            ZipEntry lib = zip.getEntry("lib/arm64-v8a/libgame_android.so");
            library = lib != null && !lib.isDirectory() && lib.getSize() > 0;
        }
        return new JSONObject()
                .put("package", info.packageName)
                .put("version_name", info.versionName)
                .put("version_code", code(info))
                .put("min_sdk", info.applicationInfo.minSdkVersion)
                .put("debuggable", (info.applicationInfo.flags & ApplicationInfo.FLAG_DEBUGGABLE) != 0)
                .put("signers", hashes)
                .put("has_library", library);
    }
}
